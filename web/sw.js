// SPDX-License-Identifier: MIT OR Apache-2.0
// One service worker for two jobs, because two cannot share a scope:
//   1. offline use: once Python has loaded, the page asks for every file of the app to be kept;
//   2. cross-origin isolation (needed for SharedArrayBuffer, so input() and debugging can wait)
//      on hosts that cannot send headers, such as GitHub Pages.
// The header technique is the one popularised by coi-serviceworker (Guido Zuidhof, MIT); this is
// an independent implementation.

const CACHE = "thonny-web-v1";

// What the app needs without a server, besides the files index.html names.
const FILES = [
    "manifest.webmanifest",
    "icons/icon.svg",
    "worker-bootstrap.js",
    ...["__init__", "files", "io", "tracer", "turtle_graphics", "values", "web"].map((name) => `thonny_rt/${name}.py`),
    ...["pyodide.mjs", "pyodide.asm.js", "pyodide.asm.wasm", "python_stdlib.zip", "pyodide-lock.json"].map(
        (name) => `vendor/pyodide/${name}`,
    ),
];
// The build puts a hash of the contents into the names of these: up to 16 hex digits, fewer when
// the number starts with zeros.
const BUILT = /[\w-]+-[0-9a-f]{8,16}(?:_bg)?\.(?:js|wasm|css)/g;

self.addEventListener("install", () => self.skipWaiting());

self.addEventListener("activate", (event) => {
    event.waitUntil(
        (async () => {
            for (const key of await caches.keys()) {
                if (key.startsWith("thonny-web-") && key !== CACHE) await caches.delete(key);
            }
            await self.clients.claim();
        })(),
    );
});

self.addEventListener("message", (event) => {
    // A failure, for example no connection, leaves what is already kept.
    if (event.data === "keep") event.waitUntil(keepAll().catch(() => {}));
});

self.addEventListener("fetch", (event) => {
    const request = event.request;
    if (request.method !== "GET" || new URL(request.url).origin !== self.location.origin) return;
    event.respondWith(respond(request));
});

// Fetches what is missing and drops the files of earlier builds.
async function keepAll() {
    const cache = await caches.open(CACHE);
    const home = self.registration.scope;
    const page = await fetch(home, { cache: "no-cache" });
    if (!page.ok) return;
    const built = new Set((await page.clone().text()).match(BUILT));
    // Not our page, for example a network's sign-in form: keep what we have.
    if (built.size === 0) return;
    await cache.put(home, page);
    for (const name of [...built, ...FILES]) {
        const url = new URL(name, home).href;
        if (await cache.match(url)) continue;
        const response = await fetch(url);
        if (response.status === 200) await cache.put(url, response);
    }
    for (const request of await cache.keys()) {
        const name = new URL(request.url).pathname.split("/").pop();
        if (name.match(BUILT)?.[0] === name && !built.has(name)) await cache.delete(request);
    }
}

// Network first, so an update is picked up as soon as there is a connection.
async function respond(request) {
    const cache = await caches.open(CACHE);
    try {
        const response = await fetch(request);
        if (response.status === 200) await cache.put(request, response.clone());
        return isolate(response);
    } catch (error) {
        const page = request.mode === "navigate";
        const stored =
            (await cache.match(request, { ignoreSearch: page })) ??
            (page ? await cache.match(self.registration.scope) : undefined);
        if (stored) return isolate(stored);
        throw error;
    }
}

function isolate(response) {
    if (response.status === 0) return response;
    const headers = new Headers(response.headers);
    headers.set("Cross-Origin-Opener-Policy", "same-origin");
    headers.set("Cross-Origin-Embedder-Policy", "require-corp");
    headers.set("Cross-Origin-Resource-Policy", "same-origin");
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers });
}
