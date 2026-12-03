// SPDX-License-Identifier: MIT OR Apache-2.0
// One service worker for two jobs, because two cannot share a scope:
//   1. offline use: every same-origin file that was loaded is kept;
//   2. cross-origin isolation (needed for SharedArrayBuffer, so input() and debugging can wait)
//      on hosts that cannot send headers, such as GitHub Pages.
// The header technique is the one popularised by coi-serviceworker (Guido Zuidhof, MIT); this is
// an independent implementation.

const CACHE = "thonny-web-v1";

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

self.addEventListener("fetch", (event) => {
    const request = event.request;
    if (request.method !== "GET" || new URL(request.url).origin !== self.location.origin) return;
    event.respondWith(respond(request));
});

// Network first, so an update is picked up as soon as there is a connection.
async function respond(request) {
    const cache = await caches.open(CACHE);
    try {
        const response = await fetch(request);
        if (response.status === 200) await cache.put(request, response.clone());
        return isolate(response);
    } catch (error) {
        const stored = await cache.match(request, { ignoreSearch: request.mode === "navigate" });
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
