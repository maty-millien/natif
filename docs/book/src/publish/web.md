# Publish on the web

To send the site with `cargo run publish web`, write the command of your host in `publish_web`. It runs in the folder of the app, and `$NATIF_SITE` is the folder to send.

```toml
publish_web = "npx netlify deploy --prod --dir $NATIF_SITE"
```

Or run `cargo run build web`, then put the `web` folder at the root of a domain, over HTTPS. Three rules are needed.

| Address | Rule |
|---|---|
| An address with no file | Answer with `index.html` and status 200 |
| `/assets/*` | Keep for one year. The names change with the content |
| Everything else | Check for a new version on each visit |

Hosts that read `_redirects` and `_headers`, such as Netlify, need nothing else. For nginx:

```nginx
location / {
    add_header Cache-Control "no-cache";
    try_files $uri /index.html;
}
location /assets/ {
    add_header Cache-Control "public, max-age=31536000, immutable";
}
location /.well-known/ {
    default_type application/json;
}
```

Your server must allow requests from the site's domain (CORS). Browsers add two rules for a server on another domain:

- Before files or raw data are sent, the browser first sends an `OPTIONS` request. The server must answer it.
- The app only sees most headers of an answer if the server lists them in `Access-Control-Expose-Headers`.

## Pages prepared by a server

Without a server, a browser first shows an empty page while the app loads, and search engines may read the site poorly. With this setting, the first page arrives with its content, title, description and data, in the language of the browser. Then the app takes over.

```toml
[package.metadata.natif.web]
server = true
```

Building it needs Node. `cargo run build web` then makes the folder `web-server` instead of `web`. Copy it to a machine with Node 22 or newer, put it behind HTTPS, and start it.

```sh
node server.mjs
```

| Variable | Use |
|---|---|
| `PORT` | Port of the server, 8000 by default |
| `WORKERS` | Number of pages prepared at once. By default, twice the number of processors, and 16 at most. Another visitor waits up to 1 second, then gets the page without its content |

- The server never has the login or the saved values of the visitor, so it prepares the page of a new visitor. If the browser has such a value, it shows the launch screen instead, then the right page.
- Only `get` requests run on the server, for 3 seconds at most. The browser loads what is slower or has failed, and reads the [database](../guides/database.md).
- Native components stay empty until the app starts. Images with a header, a placeholder or a preview load in the browser.
- The addresses of `.share_image` and `.canonical` are completed with the first of your `domains`. Without it, write complete addresses, otherwise they are left out of the prepared page.
