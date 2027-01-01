import load from "./sqlite3.mjs";

const SHOWN = 200;
const WAIT = 5000;
const LARGEST = 2n ** 53n;
const INFINITE = { inf: Infinity, "-inf": -Infinity };

globalThis.sqlite3ApiConfig = { disable: { vfs: { opfs: true, "opfs-wl": true } } };
const tabs = new BroadcastChannel("natif-database");
const decoder = new TextDecoder();
const known = new Map();
const bases = new Map();
let sqlite, pool, free, is_wanted;

const release = () => {
  is_wanted = false;
  bases.forEach((base) => base.db.close());
  bases.clear();
  pool?.pauseVfs();
  free?.();
  free = undefined;
};

const hold = async () => {
  if (free) return;
  tabs.postMessage("wanted");
  await new Promise((resolve, reject) => {
    const held = () => new Promise((done) => {
      free = done;
      resolve();
    });
    navigator.locks.request("natif-database", { signal: AbortSignal.timeout(WAIT) }, held)
      .catch(() => reject("the database is busy in another tab"));
  });
  try {
    sqlite ??= await load();
    await pool?.unpauseVfs();
    pool ??= await sqlite.installOpfsSAHPoolVfs({
      directory: "databases",
      preserveOnInitFailure: true,
      forceReinitIfPreviouslyFailed: true,
    });
  } catch (error) {
    release();
    throw "this browser cannot keep a database: " + error.message;
  }
};

const from_base64 = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));
const to_base64 = (bytes) => btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
const whole = (number) => number >= -LARGEST && number <= LARGEST ? Number(number) : { whole: String(number) };

class Base {
  transaction = 0;

  constructor(name) {
    const { capi } = sqlite;
    const { SQLITE_READ, SQLITE_INSERT, SQLITE_UPDATE, SQLITE_DELETE, SQLITE_TRANSACTION, SQLITE_ATTACH } = capi;
    this.db = new pool.OpfsSAHPoolDb("/" + name + ".db");
    const notice = (_, action, table) => {
      if (!this.seen) return capi.SQLITE_OK;
      if ([SQLITE_TRANSACTION, SQLITE_ATTACH].includes(action)) {
        this.seen.is_refused = true;
        return capi.SQLITE_DENY;
      }
      const is_write = [SQLITE_INSERT, SQLITE_UPDATE, SQLITE_DELETE].includes(action);
      if ((is_write || action === SQLITE_READ) && !table.startsWith("sqlite_")) {
        this.seen[is_write ? "writes" : "reads"].add(table);
      }
      return capi.SQLITE_OK;
    };
    capi.sqlite3_set_authorizer(this.db, notice, 0);
  }

  problem(sql, seen) {
    if (seen?.is_refused) return "BEGIN, COMMIT, ROLLBACK and ATTACH are not allowed: use transaction";
    const shown = [...sql.trim().split(/\s+/).join(" ")].slice(0, SHOWN).join("");
    return sqlite.capi.sqlite3_errmsg(this.db) + ", in: " + shown;
  }

  watch(work) {
    const seen = this.seen = { reads: new Set(), writes: new Set() };
    try {
      return [work(seen), seen];
    } finally {
      this.seen = undefined;
    }
  }

  execute(sql, seen) {
    if (sql.includes("\0")) throw "the SQL contains a zero";
    if (sqlite.capi.sqlite3_exec(this.db, sql, 0, 0, 0)) throw this.problem(sql, seen);
  }

  migrate(name, migrations) {
    const version = this.db.selectValue("PRAGMA user_version");
    if (version > migrations.length) {
      throw name + " is at version " + version + ", but this app only knows " + migrations.length + ". A newer app made it";
    }
    for (let index = version; index < migrations.length; index++) {
      this.execute("BEGIN IMMEDIATE");
      try {
        this.watch((seen) => this.execute(migrations[index], seen));
        this.execute("PRAGMA user_version = " + (index + 1) + "; COMMIT");
      } catch (problem) {
        if (!sqlite.capi.sqlite3_get_autocommit(this.db)) this.execute("ROLLBACK");
        throw "migration " + (index + 1) + " of " + name + " failed: " + problem;
      }
    }
    this.execute("PRAGMA foreign_keys = ON");
  }

  prepare(sql, seen) {
    const { capi, wasm } = sqlite;
    if (sql.includes("\0")) throw "the SQL contains a zero";
    const stack = wasm.pstack.pointer;
    const code = wasm.allocCString(sql);
    const [statement, rest] = wasm.pstack.allocPtr(2);
    const next = (code) => {
      const result = capi.sqlite3_prepare_v2(this.db, code, -1, statement, rest);
      return [result, wasm.peekPtr(statement)];
    };
    try {
      const [failed, first] = next(code);
      if (failed) throw this.problem(sql, seen);
      if (!first) throw "the SQL is empty";
      const [is_wrong, second] = next(wasm.peekPtr(rest));
      if (!is_wrong && !second) return first;
      [first, second].forEach((statement) => capi.sqlite3_finalize(statement));
      throw "write one SQL statement at a time";
    } finally {
      wasm.dealloc(code);
      wasm.pstack.restore(stack);
    }
  }

  bind(statement, place, value) {
    const { capi } = sqlite;
    if (value === null) return capi.sqlite3_bind_null(statement, place);
    if (typeof value === "number") return capi.sqlite3_bind_int64(statement, place, BigInt(value));
    if (typeof value === "string") return capi.sqlite3_bind_text(statement, place, value, -1, capi.SQLITE_TRANSIENT);
    const { whole, real, bytes } = value;
    if (whole !== undefined) return capi.sqlite3_bind_int64(statement, place, BigInt(whole));
    if (real !== undefined) return capi.sqlite3_bind_double(statement, place, INFINITE[real] ?? Number(real));
    const content = from_base64(bytes);
    return capi.sqlite3_bind_blob(statement, place, content, content.length, capi.SQLITE_TRANSIENT);
  }

  value(statement, column) {
    const { capi, wasm } = sqlite;
    const { exports } = wasm;
    const bytes = () => {
      const start = exports.sqlite3_column_blob(statement, column);
      return wasm.heap8u().slice(start, start + exports.sqlite3_column_bytes(statement, column));
    };
    switch (exports.sqlite3_column_type(statement, column)) {
      case capi.SQLITE_INTEGER: return whole(exports.sqlite3_column_int64(statement, column));
      case capi.SQLITE_FLOAT: return { real: String(exports.sqlite3_column_double(statement, column)) };
      case capi.SQLITE_TEXT: return decoder.decode(bytes());
      case capi.SQLITE_BLOB: return { bytes: to_base64(bytes()) };
      default: return null;
    }
  }

  run({ sql, params }) {
    const { capi } = sqlite;
    const before = capi.sqlite3_total_changes(this.db);
    const [statement, { reads, writes }] = this.watch((seen) => this.prepare(sql, seen));
    try {
      const wanted = capi.sqlite3_bind_parameter_count(statement);
      if (wanted !== params.length) {
        throw "the SQL needs " + wanted + " values, but " + params.length + " were given, in: " + sql;
      }
      params.forEach((value, index) => {
        if (this.bind(statement, index + 1, value)) throw this.problem(sql);
      });
      const places = [...Array(capi.sqlite3_column_count(statement)).keys()];
      const columns = places.map((column) => capi.sqlite3_column_name(statement, column));
      const rows = [];
      let step;
      while ((step = capi.sqlite3_step(statement)) === capi.SQLITE_ROW) {
        rows.push(places.map((column) => this.value(statement, column)));
      }
      if (step !== capi.SQLITE_DONE) throw this.problem(sql);
      const has_changed = capi.sqlite3_total_changes(this.db) !== before;
      return {
        columns,
        rows,
        reads: [...reads],
        writes: has_changed ? [...writes] : [],
        changed: has_changed ? capi.sqlite3_changes(this.db) : 0,
        last_id: whole(capi.sqlite3_last_insert_rowid(this.db)),
      };
    } finally {
      capi.sqlite3_finalize(statement);
    }
  }
}

const open = async (name) => {
  await pool.reserveMinimumCapacity(known.size * 2 + 4);
  const base = new Base(name);
  try {
    base.migrate(name, known.get(name));
  } catch (problem) {
    base.db.close();
    throw problem;
  }
  bases.set(name, base);
  return base;
};

const nothing = { columns: [], rows: [], reads: [], writes: [], changed: 0, last_id: 0 };

const perform = async ({ database, transaction, task }) => {
  if (task.Open) known.set(database, task.Open);
  await hold();
  const base = bases.get(database) ?? await open(database);
  if (base.transaction && base.transaction !== transaction) {
    base.transaction = 0;
    base.execute("ROLLBACK");
  }
  if (task.Open) return nothing;
  if (task === "Begin") {
    base.execute("BEGIN IMMEDIATE");
    base.transaction = transaction;
    return nothing;
  }
  if (base.transaction !== transaction) throw "this transaction has ended";
  if (task.Run) return base.run(task.Run);
  base.transaction = 0;
  try {
    base.execute(task.End.commit ? "COMMIT" : "ROLLBACK");
  } catch (problem) {
    if (!sqlite.capi.sqlite3_get_autocommit(base.db)) base.execute("ROLLBACK");
    if (task.End.commit) throw problem;
  }
  return nothing;
};

const rest = () => {
  const is_busy = [...bases.values()].some((base) => base.transaction);
  if (is_wanted && !is_busy) release();
};

let work = Promise.resolve();
onmessage = ({ data }) => {
  work = work
    .then(() => perform(data))
    .then((answer) => postMessage({ answer }), (error) => postMessage({ problem: error?.message ?? error }))
    .then(rest);
};
tabs.onmessage = () => {
  is_wanted = true;
  work = work.then(rest);
};
