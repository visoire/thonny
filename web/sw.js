// SPDX-License-Identifier: MIT OR Apache-2.0
// One service worker for three jobs, because two cannot share a scope:
//   1. offline use: once Python has loaded, the page asks for every file of the app to be kept;
//   2. cross-origin isolation (needed for SharedArrayBuffer, so input() and debugging can wait)
//      on hosts that cannot send headers, such as GitHub Pages;
//   3. where a page cannot be isolated (embedded in another site), carrying the answers to a
//      program that waits (see worker-bootstrap.js). Nothing of it leaves the browser.
// The header technique is the one popularised by coi-serviceworker (Guido Zuidhof, MIT); this is
// an independent implementation.

// Change the Pyodide version here together with tools/fetch_pyodide.py: its files are served from
// this cache without asking the server again.
const CACHE = "thonny-web-v2-pyodide-0.29.5";

// What the app needs without a server, besides the files index.html names.
const FILES = [
    "manifest.webmanifest",
    "icons/icon.svg",
    "icons/apple-touch-icon.png",
    "worker-bootstrap.js",
    "editor-bridge.js",
    ...[
        "autocomplete", "commands", "crelt", "find-cluster-break", "keyname", "lang-python", "language",
        "lezer-common", "lezer-highlight", "lezer-lr", "lezer-python", "state", "streamparser", "style-mod", "view",
    ].map((name) => `vendor/codemirror/${name}.js`),
    ...["__init__", "analysis", "files", "inspector", "io", "tracer", "turtle_graphics", "values", "web"].map((name) => `thonny_rt/${name}.py`),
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

// How long a request for an answer is held before the worker is told to ask again.
const HOLD_MS = 5000;
const waiting = new Map(); // channel -> hands an answer to the held request
const answered = new Map(); // channel -> an answer nobody has asked for yet

function reply(json) {
    return new Response(json, {
        status: json === null ? 204 : 200,
        headers: {
            "Cache-Control": "no-store",
            "Content-Type": "application/json",
            "Cross-Origin-Resource-Policy": "same-origin",
            "X-Thonny-Relay": "1",
        },
    });
}

function relayed(url) {
    const channel = url.pathname.split("/").pop();
    if (url.search === "?probe") return reply(null);
    const json = answered.get(channel);
    if (json !== undefined) {
        answered.delete(channel);
        return reply(json);
    }
    return new Promise((resolve) => {
        const done = (value) => {
            clearTimeout(timer);
            waiting.delete(channel);
            resolve(reply(value));
        };
        const timer = setTimeout(() => done(null), HOLD_MS);
        waiting.set(channel, done);
    });
}

self.addEventListener("message", (event) => {
    if (event.data?.kind === "answer") {
        const take = waiting.get(event.data.channel);
        if (take) take(event.data.json);
        else answered.set(event.data.channel, event.data.json);
        return;
    }
    // A failure, for example no connection, leaves what is already kept.
    if (event.data === "keep") event.waitUntil(keepAll().catch(() => {}));
});

self.addEventListener("fetch", (event) => {
    const request = event.request;
    const url = new URL(request.url);
    if (request.method !== "GET" || url.origin !== self.location.origin) return;
    const answers = url.href.startsWith(new URL("thonny-answer/", self.registration.scope).href);
    event.respondWith(answers ? relayed(url) : respond(request));
});

// A name with a hash, or part of the pinned Pyodide: what is stored under it never changes.
function unchanging(url) {
    const path = new URL(url).pathname;
    const name = path.split("/").pop();
    return name.match(BUILT)?.[0] === name || path.startsWith(new URL("vendor/pyodide/", self.registration.scope).pathname);
}

// Fetches what is missing or may have changed, and drops the files of earlier builds.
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
        if (unchanging(url) && (await cache.match(url, { ignoreVary: true }))) continue;
        const response = await fetch(url, { cache: "no-cache" });
        if (response.status === 200) await cache.put(url, response);
    }
    for (const request of await cache.keys()) {
        const name = new URL(request.url).pathname.split("/").pop();
        if (name.match(BUILT)?.[0] === name && !built.has(name)) await cache.delete(request);
    }
}

// What never changes comes from the cache, so that a start does not wait for megabytes. Everything
// else is asked for first, so that an update is picked up as soon as there is a connection.
async function respond(request) {
    const cache = await caches.open(CACHE);
    const fixed = unchanging(request.url);
    if (fixed) {
        const stored = await cache.match(request, { ignoreVary: true });
        if (stored) return isolate(stored);
    }
    try {
        // "no-cache": ask the server, even while the browser's own copy counts as fresh.
        let response = await fetch(request, fixed ? undefined : { cache: "no-cache" });
        // WebKit passes on the browser's own "has it changed?", and a "no" has no body to hand
        // out with other headers: ask for the whole file instead.
        if (response.status === 304) response = await fetch(request.url, { cache: "reload" });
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
