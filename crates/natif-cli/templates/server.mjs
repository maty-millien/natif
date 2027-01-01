import { readFileSync, readdirSync } from "node:fs";
import { createServer } from "node:http";
import { availableParallelism } from "node:os";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";
import { gzipSync } from "node:zlib";
import { parseHTML } from "linkedom";

const LOAD_TIME = 3000;
const PAGE_TIME = 4000;
const QUEUE_TIME = 1000;
const MAX_QUEUE = 100;
const MAX_ADDRESS = 2048;
const MAX_ANSWERS = 512 * 1024;
const MAX_BODY = 4 * 1024 * 1024;
const MAX_WASM_MEMORY = 256 * 1024 * 1024;
const MAX_MEMORY = 1024 * 1024 * 1024;
const ROWS = 50;
const NO_SITE = "http://natif.invalid";

const folder = fileURLToPath(new URL(".", import.meta.url));
const escape = (text) => text.replace(/[&<>"]/g, (letter) => "&#" + letter.charCodeAt(0) + ";");

const ALONE = new Set(["br", "hr", "img", "input", "link", "meta", "path", "circle", "rect", "line"]);
const write = (node) => {
  if (node.nodeType === 3) return escape(node.data);
  if (node.nodeType !== 1) return "";
  const name = node.localName;
  const attributes = [...node.attributes].map(({ name, value }) => " " + name + '="' + escape(value) + '"').join("");
  if (ALONE.has(name)) return "<" + name + attributes + "/>";
  const inside = name === "textarea" ? "\n" + escape(node.value) : [...node.childNodes].map(write).join("");
  return "<" + name + attributes + ">" + inside + "</" + name + ">";
};

const serve = () => {
  const site = join(folder, "site");
  const files = new Map();
  for (const entry of readdirSync(site, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const file = join(entry.parentPath, entry.name);
    const address = "/" + file.slice(site.length + 1).replaceAll("\\", "/");
    if (!/^\/(index\.html|_redirects|_headers)$/.test(address)) files.set(address, file);
  }
  const page = readFileSync(join(site, "index.html"), "utf8");
  const wasm = new WebAssembly.Module(readFileSync(files.get(WASM)));
  const size = Math.max(1, Math.min(64, Number(process.env.WORKERS) || Math.min(16, availableParallelism() * 2)));
  const free = [];
  const busy = new Map();
  const queue = [];

  const spawn = () => {
    const worker = new Worker(fileURLToPath(import.meta.url), {
      workerData: { wasm },
      resourceLimits: { maxOldGenerationSizeMb: 128, maxYoungGenerationSizeMb: 32, stackSizeMb: 4 },
    });
    let is_over = false;
    const end = (problem, parts) => {
      if (is_over) return;
      is_over = true;
      const job = busy.get(worker);
      busy.delete(worker);
      if (free.includes(worker)) free.splice(free.indexOf(worker), 1);
      clearTimeout(job?.timer);
      worker.terminate();
      if (problem) console.error("The page " + (job?.address ?? "") + " was not prepared: " + problem);
      job?.resolve(parts);
      setTimeout(spawn, job ? 0 : 1000);
    };
    worker.end = end;
    worker.on("message", (message) => {
      if (message.ready) {
        free.push(worker);
        next();
      } else {
        end(message.problem, message.parts);
      }
    });
    worker.on("error", (error) => end(error.message));
    worker.on("exit", () => end("it stopped"));
  };
  const next = () => {
    while (queue.length > 0 && free.length > 0) {
      const job = queue.shift();
      clearTimeout(job.timer);
      const worker = free.shift();
      job.timer = setTimeout(() => worker.end("it took too long"), PAGE_TIME);
      busy.set(worker, job);
      worker.postMessage(job.visitor);
    }
  };
  let refused = 0;
  const refuse_visitor = (resolve) => {
    if (refused++ === 0) {
      setTimeout(() => {
        console.error(refused + " pages were not prepared: too many visitors at once");
        refused = 0;
      }, 1000).unref();
    }
    resolve();
  };
  const prepare = (visitor) => new Promise((resolve) => {
    if (queue.length >= MAX_QUEUE) return refuse_visitor(resolve);
    const job = { address: visitor.address, visitor, resolve };
    job.timer = setTimeout(() => {
      queue.splice(queue.indexOf(job), 1);
      refuse_visitor(resolve);
    }, QUEUE_TIME);
    queue.push(job);
    next();
  });
  for (let count = 0; count < size; count++) spawn();
  setInterval(() => {
    const [worker] = busy.keys();
    if (worker && process.memoryUsage.rss() > MAX_MEMORY) worker.end("the server uses too much memory");
  }, 100).unref();

  const zipped = new Map();
  const send = (request, response, status, headers, body) => {
    const is_text = /text|json|javascript|svg|wasm|manifest/.test(headers["Content-Type"] ?? "");
    const accepts = /\bgzip\b/.test(request.headers["accept-encoding"] ?? "");
    headers["X-Content-Type-Options"] = "nosniff";
    headers["Referrer-Policy"] = "strict-origin-when-cross-origin";
    if (is_text) headers.Vary = [headers.Vary, "Accept-Encoding"].filter(Boolean).join(", ");
    if (is_text && accepts && body.length > 1000) {
      headers["Content-Encoding"] = "gzip";
      const { pathname } = new URL(request.url, NO_SITE);
      if (!zipped.has(pathname) && files.has(pathname)) zipped.set(pathname, gzipSync(body));
      body = zipped.get(pathname) ?? gzipSync(body, { level: 4 });
    }
    response.writeHead(status, { ...headers, "Content-Length": Buffer.byteLength(body) });
    response.end(request.method === "HEAD" ? undefined : body);
  };
  const answer = async (request, response) => {
    const refuse = (status) => send(request, response, status, { "Content-Type": "text/plain" }, "");
    if (!["GET", "HEAD"].includes(request.method)) return refuse(405);
    if (request.url.length > MAX_ADDRESS) return refuse(414);
    const { pathname, search } = new URL(request.url.replace(/^\/+/, "/"), NO_SITE);
    const file = files.get(pathname);
    if (file) {
      const cache = pathname.startsWith("/assets/") ? "public, max-age=31536000, immutable" : "no-cache";
      const type = pathname.startsWith("/.well-known/") ? "application/json" : TYPES[extname(file)];
      return send(request, response, 200, { "Content-Type": type ?? "application/octet-stream", "Cache-Control": cache }, readFileSync(file));
    }
    if (pathname.startsWith("/assets/") || !/text\/html|\*\/\*/.test(request.headers.accept ?? "*/*")) return refuse(404);
    const parts = await prepare({
      address: pathname + search,
      languages: request.headers["accept-language"] ?? "",
      agent: request.headers["user-agent"] ?? "",
    });
    const headers = { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-cache", Vary: "Accept-Language, User-Agent" };
    send(request, response, parts?.is_found === false ? 404 : 200, headers, parts ? compose(page, parts) : page);
  };
  const port = Number(process.env.PORT) || 8000;
  const server = createServer((request, response) => {
    answer(request, response).catch((error) => {
      console.error(error.message);
      if (!response.headersSent) response.writeHead(400);
      response.end();
    });
  });
  server.listen(port, () => console.log("Open http://localhost:" + port));
};

const TYPES = {
  ".css": "text/css", ".html": "text/html; charset=utf-8", ".ico": "image/x-icon", ".jpeg": "image/jpeg", ".jpg": "image/jpeg",
  ".js": "text/javascript", ".json": "application/json", ".otf": "font/otf", ".png": "image/png", ".svg": "image/svg+xml",
  ".ttf": "font/ttf", ".txt": "text/plain; charset=utf-8", ".wasm": "application/wasm", ".webmanifest": "application/manifest+json",
  ".webp": "image/webp", ".woff": "font/woff", ".woff2": "font/woff2",
};

const compose = (page, { root, title, head, body, data }) => {
  const json = JSON.stringify(data).replaceAll("<", "\\u003c");
  const put = (from, to) => { page = page.replace(from, () => to); };
  put(/<html[^>]*>/, root);
  put(/<title>[^<]*<\/title>/, "<title>" + escape(title) + "</title>");
  put("<!--natif-data-->", head + '<script id="natif-data" type="application/json">' + json + "</script>");
  put("<!--natif-page-->", '<div id="prepared">' + body + "</div>");
  return page;
};

const render = async ({ address, languages, agent }) => {
  const { document, window: dom } = parseHTML('<!doctype html><html lang="en"><head><title></title></head><body><nav></nav><div id="pages" class="pages"></div></body></html>');
  const define = (holder, name, descriptor) => Object.defineProperty(holder, name, { configurable: true, ...descriptor });
  const provide = (values) => {
    for (const [name, value] of Object.entries(values)) define(globalThis, name, { value, writable: true });
  };

  const wanted = languages.split(",")
    .map((part) => {
      const [tag, weight] = part.trim().split(/\s*;\s*q=/);
      return { tag, weight: weight === undefined ? 1 : Number(weight) };
    })
    .filter(({ tag, weight }) => {
      try { return weight > 0 && Intl.getCanonicalLocales(tag).length > 0; } catch { return false; }
    })
    .sort((one, other) => other.weight - one.weight)
    .slice(0, 10)
    .map(({ tag }) => tag);
  if (wanted.length === 0) wanted.push("en-US");

  const location = new URL(address, NO_SITE);
  const history = {
    state: null,
    replaceState(state, _, url) {
      history.state = state;
      if (url) location.href = new URL(url, location).href;
    },
    pushState: (...values) => history.replaceState(...values),
    go() {},
    back() {},
  };
  const keys = { plain: new Set(), secret: new Set() };
  const storage = (asked) => ({
    getItem(key) {
      if (!/^natif(:|-cop(y-|ies))/.test(key)) asked.add(key);
      return null;
    },
    setItem() {},
    removeItem() {},
  });
  const events = new EventTarget();
  const is_phone = /Mobi/.test(agent);
  const nothing = () => {};
  const never = () => new Promise(nothing);

  class Rows {
    constructor(build) { this.build = build; }
    observe(target) {
      if (target.localName !== "li") return;
      const index = Array.prototype.indexOf.call(target.parentElement.children, target);
      if (index < ROWS) queueMicrotask(() => this.build([{ isIntersecting: true, target }], this));
    }
    unobserve() {}
    disconnect() {}
  }
  const { prototype } = dom.Element;
  for (const name of ["matches", "querySelector", "closest"]) {
    const original = prototype[name];
    prototype[name] = function (selector) {
      return /:(popover-open|out-of-range|focus-visible)/.test(selector) ? (name === "matches" ? false : null) : original.call(this, selector);
    };
  }
  const values = new WeakMap();
  define(prototype, "value", {
    get() { return values.get(this) ?? this.getAttribute("value") ?? ""; },
    set(value) { values.set(this, String(value)); },
  });
  for (const name of ["focus", "blur", "animate", "showModal", "close", "scrollTo", "showPopover"]) prototype[name] = nothing;
  prototype.getBoundingClientRect = () => ({ left: 0, right: 0, top: 0, bottom: 0, width: 0, height: 0 });

  provide({
    window: globalThis, self: globalThis, document, location, history,
    navigator: { language: wanted[0], languages: wanted, userAgent: agent, maxTouchPoints: is_phone ? 5 : 0, onLine: true },
    localStorage: storage(keys.plain), sessionStorage: storage(keys.secret),
    innerWidth: is_phone ? 390 : 1280, innerHeight: is_phone ? 844 : 800, devicePixelRatio: is_phone ? 3 : 1,
    matchMedia: () => ({ matches: false, addEventListener: nothing }),
    visualViewport: { addEventListener: nothing },
    getComputedStyle: () => ({ paddingTop: "0", paddingInlineEnd: "0", paddingBottom: "0", paddingInlineStart: "0" }),
    requestAnimationFrame: nothing, IntersectionObserver: Rows,
    customElements: { get: () => true },
    Window: class { static [Symbol.hasInstance](value) { return value === globalThis; } },
    Element: dom.Element, HTMLElement: dom.HTMLElement,
    addEventListener: events.addEventListener.bind(events), dispatchEvent: events.dispatchEvent.bind(events),
  });

  let running = 0;
  const answers = {};
  const received = {};
  const real_fetch = fetch;
  const load = async (wanted) => {
    const { method, url, headers, files } = JSON.parse(wanted);
    if (method !== "GET" || files.length > 0) return never();
    running++;
    try {
      const answer = await real_fetch(new URL(url, DOMAIN ? "https://" + DOMAIN : undefined), { headers, signal: AbortSignal.timeout(LOAD_TIME) });
      const body = new Uint8Array(await answer.arrayBuffer());
      if (!answer.ok || body.length > MAX_BODY) return never();
      const exposed = (answer.headers.get("access-control-expose-headers") ?? "").toLowerCase().split(/\s*,\s*/);
      const safe = ["cache-control", "content-language", "content-length", "content-type", "expires", "last-modified", "pragma"];
      const kept = [...answer.headers].filter(([name]) =>
        !/cookie|authorization|token/.test(name) && (safe.includes(name) || exposed.includes(name) || exposed.includes("*")));
      if (!headers.some(([name]) => /authorization|cookie|token|key/i.test(name))) {
        const text = Buffer.from(body).toString();
        const is_text = Buffer.from(text).equals(Buffer.from(body));
        answers[wanted] = { status: answer.status, headers: kept, ...(is_text ? { text } : { base64: Buffer.from(body).toString("base64") }) };
        received[wanted] = Date.now();
      }
      return { status: answer.status, headers: JSON.stringify(kept), body };
    } catch (error) {
      console.error("The page " + address + " could not load " + url.split("?")[0] + ": " + error.message);
      return never();
    } finally {
      running--;
    }
  };

  const app = await import(new URL("site" + SCRIPT, import.meta.url));
  let natif;
  define(globalThis, "natif", {
    get: () => natif,
    set(value) {
      natif = Object.assign(value, {
        load: (_, wanted) => load(wanted),
        compute: async (_, input) => app.work(input),
        network: () => "Other",
        check: async () => "unasked",
        ...Object.fromEntries(["ask", "photo", "locate", "open_link", "disk", "choose", "share", "copy", "paste", "notify", "call"].map((name) => [name, never])),
        ...Object.fromEntries(["abort", "listen_native", "stop", "enter", "check_font", "scroll", "turn", "cancel_notification", "show_toast", "place_toast", "toggle_menu", "close_menu", "shape_panel", "set_plan", "show_file"].map((name) => [name, nothing])),
      });
    },
  });
  globalThis.fetch = async () => workerData.wasm;
  const { started } = await import(new URL("natif.mjs", import.meta.url));
  const { memory } = await started;

  const deadline = Date.now() + LOAD_TIME;
  for (let calm = 0; calm < 3 && Date.now() < deadline;) {
    await new Promise((resolve) => setTimeout(resolve, running > 0 ? 5 : 0));
    calm = running > 0 ? 0 : calm + 1;
    if (memory.buffer.byteLength > MAX_WASM_MEMORY) throw new Error("it uses too much memory");
  }

  const body = document.body;
  for (const node of body.querySelectorAll("[id]")) if (/^\d+$/.test(node.id)) node.removeAttribute("id");
  for (const node of body.querySelectorAll("input, textarea, select")) {
    if (node.localName === "input" && node.type !== "password") node.setAttribute("value", node.value);
    if (node.name) node.setAttribute("name", "prepared-" + node.name);
    for (const name of ["checked", "disabled", "hidden"]) if (typeof node[name] === "boolean") node.toggleAttribute(name, node[name]);
    if (node.localName === "select") node.children[node.selectedIndex ?? 0]?.setAttribute("selected", "");
  }
  body.querySelector("#pages").removeAttribute("id");
  const tags = [...document.head.querySelectorAll("meta, link")].filter((tag) => !/^http:\/\/natif\.invalid/.test(tag.getAttribute("content") ?? tag.getAttribute("href")));

  const sent = Date.now();
  let room = MAX_ANSWERS;
  const shipped = {};
  for (const [wanted, answer] of Object.entries(answers)) {
    room -= wanted.length + (answer.text ?? answer.base64).length;
    if (room > 0) shipped[wanted] = { ...answer, age: sent - received[wanted] };
  }
  const html = document.documentElement;
  const attributes = html.getAttributeNames().map((name) => " " + name + '="' + escape(html.getAttribute(name)) + '"');
  return {
    is_found: location.pathname === "/" || app.is_found(address),
    root: "<html" + attributes.join("") + ">",
    title: document.querySelector("title").textContent,
    head: tags.map(write).join(""),
    body: [...body.children].map(write).join(""),
    data: { answers: shipped, plain: [...keys.plain], secret: [...keys.secret] },
  };
};

if (isMainThread) {
  serve();
} else {
  parentPort.once("message", async (visitor) => {
    try {
      parentPort.postMessage({ parts: await render(visitor) });
    } catch (error) {
      parentPort.postMessage({ problem: error?.stack ?? String(error) });
    }
  });
  parentPort.postMessage({ ready: true });
}
