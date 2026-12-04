# Running this app on your own server

*Deutsch: Den Ordner `thonny` auf den Webserver kopieren und über **HTTPS** öffnen (oder auf dem
Server selbst über `http://localhost/thonny/`). Es sind nur statische Dateien: keine Datenbank,
kein PHP, keine Anmeldung. Die App ist **pre-alpha** und noch nicht für den Unterricht
freigegeben.*

This folder is the whole app: static files, no database, no server program, no account. It is
**pre-alpha**, not yet meant for lessons.

## Copy it

Put the folder `thonny` where your web server finds its pages, for example
`C:\xampp\htdocs\thonny` (XAMPP) or `/var/www/html/thonny`. The folder may have any name and may
lie deeper; all paths in the app are relative.

Then open `https://your-server/thonny/`. Opening `index.html` from disk does not work.

## HTTPS is needed

Browsers allow what `input()`, the debugger, offline use and "copy link" are built on only on
pages loaded over **HTTPS**, or from `localhost` on the machine itself. Over plain
`http://your-server/` programs still run, but `input()` and the debugger do not, and the app says
so.

## Apache (also XAMPP)

The included `.htaccess` sets the file types and three headers. It needs `AllowOverride FileInfo`
(or `All`) for the folder; XAMPP's `htdocs` has that. The headers need `mod_headers`. Without
them the app's own service worker adds the same headers after reloading itself once.

## nginx

```nginx
location /thonny/ {
    add_header Cross-Origin-Opener-Policy "same-origin" always;
    add_header Cross-Origin-Embedder-Policy "require-corp" always;
    add_header Cross-Origin-Resource-Policy "same-origin" always;
}
```

`.wasm` must be served as `application/wasm`, `.js` and `.mjs` as `text/javascript`. If your
`mime.types` lacks one of them, add it there. Compressing `.wasm`, `.js` and `.zip` makes the
first start faster.

## Hosts that cannot send headers

GitHub Pages and similar hosts work as they are, over HTTPS: the service worker adds the headers.

## Inside another page, such as a learning platform

```html
<iframe src="https://your-server/thonny/" title="Python" allow="clipboard-write"
        style="width:100%; height:700px; border:0"></iframe>
```

An embedded page usually cannot be cross-origin isolated. `input()` and the debugger then go
through the service worker. One thing is lost: **Interrupt** cannot stop a program that is busy
computing (**Stop** can, and restarts Python). A browser that refuses storage to embedded sites
would leave `input()` and the debugger unavailable; opening the app in a tab of its own avoids
that.

This has been tried in the automated test browsers only (Chromium, Firefox, WebKit on Windows),
not in a real learning platform, on a real iPad or in real Safari.

## Updating

Replace the folder with the new one. A browser takes the new version the next time it loads the
page with a connection. Pupils' files are kept in their browser, tied to the address of the app:
if you move the app to another address, they do not move with it. Ask them to download their
files first (File, Download all).

## Privacy and licences

Programs run and stay in the browser. The app sends nothing to other servers. Your web server
writes its usual logs.

The licences of the app and of what it contains: `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE.txt`,
`THIRD-PARTY-NOTICES.txt`, `LICENSES-crates.txt`, `LICENSE-pyodide.txt`, `LICENSE-cpython.txt`,
and `vendor/codemirror/`.
