// SPDX-License-Identifier: MIT OR Apache-2.0
// Starts Pyodide in a worker and connects it to thonny_rt. All logic is in Python (thonny_rt) and
// Rust (crates/web); this file only moves strings.
//
// Page -> idle worker: postMessage({kind: "command", json}).
// Page -> busy worker: the SharedArrayBuffer, because a worker running Python receives nothing.
//   Int32 [0] = 1 when an answer is ready, Int32 [1] = its length, bytes from 8 = UTF-8 JSON.
//   Mirrored in crates/web/src/runtime.rs.
//   Without shared memory: a synchronous request to thonny-answer/<channel>, which sw.js holds
//   until the page has handed it the answer (204 means: ask again).
// Page -> computing worker: a second shared word, which Pyodide watches for interrupts.
// Worker -> page: {kind: "event", json} | {kind: "unavailable" | "broken", reason}.

const PYODIDE = new URL("./vendor/pyodide/", self.location.href);
const RUNTIME_FILES = ["__init__.py", "analysis.py", "files.py", "inspector.py", "io.py", "tracer.py", "turtle_graphics.py", "values.py", "web.py"];
const HEADER_BYTES = 8;

let answers = null; // {header: Int32Array, body: Uint8Array}
let relay = null; // where to ask for answers when there is no shared memory
let handle = null; // thonny_rt's command handler
let interrupt = null; // Uint8Array over the page's interrupt word
const early = []; // commands that arrived while Pyodide was loading

self.onmessage = async ({ data }) => {
    if (data.kind === "init") {
        if (data.buffer) {
            answers = {
                header: new Int32Array(data.buffer, 0, 2),
                body: new Uint8Array(data.buffer, HEADER_BYTES),
            };
        }
        if (data.interrupt) interrupt = new Uint8Array(data.interrupt);
        if (data.channel) {
            relay = new URL(`./thonny-answer/${data.channel}`, self.location.href).href;
        }
        await boot();
    } else if (data.kind === "command") {
        if (handle) run(data.json);
        else early.push(data.json);
    }
};

function post(json) {
    self.postMessage({ kind: "event", json: String(json) });
}

function ask(address) {
    const request = new XMLHttpRequest();
    request.open("GET", address, false);
    request.send();
    return request;
}

// Whether requests of this worker reach the service worker, which marks its replies.
function relayAnswers() {
    try {
        return ask(`${relay}?probe`).getResponseHeader("X-Thonny-Relay") === "1";
    } catch {
        return false;
    }
}

// Blocks the worker until the page has answered.
function wait() {
    if (relay) {
        for (;;) {
            const request = ask(relay);
            if (request.status === 200) return request.responseText;
            if (request.status !== 204) throw new Error(`no answer from the page: HTTP ${request.status}`);
        }
    }
    Atomics.wait(answers.header, 0, 0);
    // slice() copies out of shared memory, which TextDecoder does not accept.
    const bytes = answers.body.slice(0, Atomics.load(answers.header, 1));
    Atomics.store(answers.header, 0, 0);
    return new TextDecoder().decode(bytes);
}

function run(json) {
    try {
        handle(json);
    } catch (error) {
        self.postMessage({ kind: "broken", reason: String(error) });
    }
}

async function boot() {
    let loadPyodide;
    try {
        ({ loadPyodide } = await import(new URL("pyodide.mjs", PYODIDE).href));
    } catch {
        self.postMessage({
            kind: "unavailable",
            reason: "Pyodide is missing. Run tools/fetch_pyodide.py and rebuild.",
        });
        return;
    }
    try {
        const pyodide = await loadPyodide({ indexURL: PYODIDE.href });
        pyodide.FS.mkdirTree("/lib/thonny/thonny_rt");
        for (const name of RUNTIME_FILES) {
            const response = await fetch(new URL(`./thonny_rt/${name}`, self.location.href));
            if (!response.ok) throw new Error(`thonny_rt/${name}: HTTP ${response.status}`);
            pyodide.FS.writeFile(`/lib/thonny/thonny_rt/${name}`, await response.text());
        }
        pyodide.runPython("import sys; sys.path.insert(0, '/lib/thonny')");
        if (interrupt) pyodide.setInterruptBuffer(interrupt);
        if (relay && !relayAnswers()) {
            relay = null;
            self.postMessage({ kind: "no-relay" });
        }
        // Without a way to answer a running program, undefined is Python's None.
        handle = pyodide.pyimport("thonny_rt.web").start(post, answers || relay ? wait : undefined);
        early.splice(0).forEach(run);
    } catch (error) {
        self.postMessage({ kind: "broken", reason: String(error) });
    }
}
