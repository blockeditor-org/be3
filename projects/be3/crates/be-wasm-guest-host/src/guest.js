// The worker every guest runs in in a browser: a pure guest, such as a type
// module, or an app, whose module it fetches or is handed compiled.
//
// be-wasm-guest-host embeds this file and starts it as a blob worker, so it needs
// no file served beside the app. The page steps the guest the way the native
// host does: it says "step" with the frames it has for the guest, and the worker
// steps once and answers with what came out. A guest that wakes between steps
// says so, so the page steps it again.
//
// On its own the worker answers what every guest calls its host by (be-wasm-guest-abi's
// WIT), in the component model's canonical ABI, and the few WASI calls a pure guest
// makes (pureWasi), and refuses any other import, which is all a type module
// has. An app's start names an
// extension, be-host's app.js, which instantiates the guest with its
// libraries, WASI, threads and the gpu, answers what the worker does not,
// handles the page's other messages and adds what it painted to each report.

// What a standalone guest, or the root library under a linked one, runs before
// anything else: the WASI reactor's _initialize when it has one, else the
// constructors LLVM collected.
function initialize(exports) {
    if (typeof exports._initialize === "function") {
        exports._initialize();
    } else {
        exports.__wasm_call_ctors?.();
    }
}

// ChaCha20's keystream (RFC 7539) under the 32-byte `seed` as its key, with a
// zero nonce and the block counter from zero, drawn byte by byte: be-wasm-pure-wasi's
// stream, so a pure guest draws the same randomness here as natively.
export function keystream(seed) {
    const key = new Uint32Array(8);
    const seeded = new DataView(seed.buffer, seed.byteOffset, 32);
    for (let index = 0; index < 8; index++) key[index] = seeded.getUint32(index * 4, true);
    const initial = new Uint32Array(16);
    const state = new Uint32Array(16);
    const block = new Uint8Array(64);
    const words = new DataView(block.buffer);
    let counter = 0;
    let used = 64;
    const rotate = (value, by) => (value << by) | (value >>> (32 - by));
    function quarter(a, b, c, d) {
        state[a] += state[b];
        state[d] = rotate(state[d] ^ state[a], 16);
        state[c] += state[d];
        state[b] = rotate(state[b] ^ state[c], 12);
        state[a] += state[b];
        state[d] = rotate(state[d] ^ state[a], 8);
        state[c] += state[d];
        state[b] = rotate(state[b] ^ state[c], 7);
    }
    function next() {
        initial.set([0x61707865, 0x3320646e, 0x79622d32, 0x6b206574]);
        initial.set(key, 4);
        initial[12] = counter;
        state.set(initial);
        for (let round = 0; round < 10; round++) {
            quarter(0, 4, 8, 12);
            quarter(1, 5, 9, 13);
            quarter(2, 6, 10, 14);
            quarter(3, 7, 11, 15);
            quarter(0, 5, 10, 15);
            quarter(1, 6, 11, 12);
            quarter(2, 7, 8, 13);
            quarter(3, 4, 9, 14);
        }
        for (let index = 0; index < 16; index++) {
            words.setUint32(index * 4, (state[index] + initial[index]) >>> 0, true);
        }
        counter = (counter + 1) >>> 0;
        used = 0;
    }
    return (bytes) => {
        for (let index = 0; index < bytes.length; index++) {
            if (used === 64) next();
            bytes[index] = block[used++];
        }
    };
}

// The WASI a pure guest is answered, as be-wasm-pure-wasi answers it natively:
// randomness from its seed, standard output and error to the console a line at
// a time, no arguments or environment, no clock, and exiting stops it.
export function pureWasi(guest, seed) {
    const SUCCESS = 0;
    const EBADF = 8;
    const ENOSYS = 52;
    if (seed !== undefined && seed.length !== 32) {
        throw new Error(`a pure guest's seed is 32 bytes, not ${seed.length}`);
    }
    const random = keystream(seed ?? new Uint8Array(32));
    const decoder = new TextDecoder();
    let line = "";
    const view = () => new DataView(guest.memory.buffer);
    const none = (count, size) => {
        view().setUint32(count >>> 0, 0, true);
        view().setUint32(size >>> 0, 0, true);
        return SUCCESS;
    };
    return {
        args_get: () => SUCCESS,
        args_sizes_get: none,
        environ_get: () => SUCCESS,
        environ_sizes_get: none,
        clock_res_get: () => ENOSYS,
        clock_time_get: () => ENOSYS,
        fd_write(fd, iovecs, count, written) {
            if (fd !== 1 && fd !== 2) return EBADF;
            const memory = view();
            let total = 0;
            for (let index = 0; index < count >>> 0; index++) {
                const at = (iovecs >>> 0) + index * 8;
                const pointer = memory.getUint32(at, true);
                const length = memory.getUint32(at + 4, true);
                line += decoder.decode(new Uint8Array(guest.memory.buffer, pointer, length), { stream: true });
                total += length;
                if (total >= guest.memory.buffer.byteLength) break;
            }
            const lines = line.split("\n");
            line = lines.pop();
            for (const complete of lines) {
                // How Rust's standard library says, just before it traps, that an allocation failed.
                if (complete.startsWith("memory allocation of ")) guest.outOfMemory = true;
                console.error(complete);
            }
            memory.setUint32(written >>> 0, total, true);
            return SUCCESS;
        },
        proc_exit(status) {
            throw new Error(`the guest exited with status ${status}`);
        },
        random_get(pointer, length) {
            random(new Uint8Array(guest.memory.buffer, pointer >>> 0, length >>> 0));
            return SUCCESS;
        },
    };
}

// The interface a guest calls, and what precedes the name of a function it exports.
const HOST = "be3:guest/host@0.1.0";
const PROGRAM = "be3:guest/program@0.1.0#";

// The longest frame that crosses either way (be-wasm-canonical's LONGEST).
const LONGEST = 2 ** 28 - 1;

export function runtime(post) {
    // Whether the guest is finding room for an answer, during which it may call its host for
    // nothing but to say it panicked.
    let reallocating = false;
    const guest = {
        exports: null,
        memory: null,
        // Whether it said that it ran out of memory, which its trap does not.
        outOfMemory: false,
        // The guest's cabi_realloc, by which it finds room for an answer.
        realloc: null,
        bindRealloc(exported) {
            this.realloc =
                exported &&
                ((old, held, align, size) => {
                    reallocating = true;
                    try {
                        return exported(old, held, align, size);
                    } finally {
                        reallocating = false;
                    }
                });
        },
    };
    let extension = null;
    let held = [];
    let running = false;
    let inbox = [];
    let outbox = [];
    let woken = false;
    // A granted instance's capability calls, answered here in its worker by the capabilities
    // shim (be-wasm-capabilities-shim), which takes them out of what the guest sends and asks for
    // a step of the guest's own when what they wait on arrives.
    let capabilities = null;
    let hostStep = false;
    // Whether the instance was granted timers, so follows the clock the page holds.
    let timersGranted = false;
    // Grants changed before the guest started, applied as it does.
    let regrants = [];
    // The most bytes its memory may hold.
    let limit = Infinity;

    // The memory a module asks for, held to that limit: the browser refuses to grow it further.
    function capped({ initial, maximum }) {
        const cap = Math.floor(limit / 65536);
        if (initial > cap) throw new Error(`the guest's memory starts at ${initial} pages, past its limit of ${cap}`);
        return new WebAssembly.Memory({ initial, maximum: Math.min(maximum ?? cap, cap, 65536) });
    }

    // One that defines its memory instead, as a pure guest compiled from its URL does, is stopped
    // as the step it outgrew that limit in ends.
    function checkMemory() {
        const held = guest.memory.buffer.byteLength;
        if (held > limit) throw new Error(`the guest's memory grew to ${held} bytes, past its limit of ${limit}`);
    }

    const bytes = () => new Uint8Array(guest.memory.buffer);
    // A pointer to `size` bytes, which JavaScript is given signed, refused as natively
    // (be-wasm-canonical's `check`).
    function checked(pointer, size, align) {
        const at = pointer >>> 0;
        if (at % align !== 0) throw new Error(`the pointer ${at} is not aligned to ${align} bytes`);
        const held = guest.memory.buffer.byteLength;
        if (at + size > held) throw new Error(`${size} bytes at ${at} run past the guest's memory of ${held}`);
        return at;
    }
    // A copy of the guest's bytes at a pointer.
    function lifted(pointer, length) {
        const size = length >>> 0;
        const at = checked(pointer, size, 1);
        if (size > LONGEST) throw new Error(`the lists and strings of one call are longer than ${LONGEST} bytes`);
        return bytes().slice(at, at + size);
    }
    function called() {
        if (reallocating) throw new Error("the app called its host from cabi_realloc");
    }
    const run = (name) => guest.exports[PROGRAM + name]();

    const host = {
        send(pointer, length) {
            called();
            outbox.push(lifted(pointer, length));
        },
        receive(result) {
            called();
            const at = checked(result, 12, 4);
            const frame = inbox.shift();
            if (frame === undefined) {
                bytes()[at] = 0;
                return;
            }
            if (frame.length > LONGEST) throw new Error(`a list or string of ${frame.length} bytes is too long to answer`);
            if (!guest.realloc) throw new Error("the app exports no cabi_realloc");
            const pointer = checked(guest.realloc(0, 0, 1, frame.length), frame.length, 1);
            // Finding room may have grown the memory, which makes its buffer another.
            const memory = bytes();
            memory.set(frame, pointer);
            memory[at] = 1;
            const words = new DataView(memory.buffer);
            words.setUint32(at + 4, pointer, true);
            words.setUint32(at + 8, frame.length, true);
        },
        wake() {
            called();
            woken = true;
        },
        panic(pointer, length) {
            throw new Error(new TextDecoder().decode(lifted(pointer, length)));
        },
    };

    // The imports of one module, with `answer` asked for any the worker does
    // not answer itself; an import nobody answers is refused.
    function imports(module, answer = () => undefined) {
        const resolved = { __proto__: null };
        for (const wanted of WebAssembly.Module.imports(module)) {
            let answered;
            if (wanted.module === HOST && Object.hasOwn(host, wanted.name)) {
                answered = host[wanted.name];
            } else {
                answered = answer(wanted);
            }
            if (answered === undefined) {
                throw new Error(`the guest imports ${wanted.module}.${wanted.name}, which its host does not answer`);
            }
            (resolved[wanted.module] ??= { __proto__: null })[wanted.name] = answered;
        }
        return resolved;
    }

    function fail(error) {
        guest.exports = null;
        running = false;
        stopCapabilities();
        const message = guest.outOfMemory ? "the app ran out of memory" : String((error && error.message) || error);
        post({ kind: "error", message });
    }

    function report(kind, step, more = {}) {
        const extra = extension?.report() ?? {};
        const sent = capabilities ? routed(outbox) : outbox;
        const busy = capabilities?.busy() ?? false;
        const crossed = capabilities?.crossed() ?? [];
        const frames = sent.map((frame) => frame.buffer);
        outbox = [];
        const wasWoken = woken;
        woken = false;
        post({ ...extra.fields, ...more, kind, frames, busy, crossed, woken: wasWoken, step }, [...frames, ...(extra.transfer ?? [])]);
        if (extra.failure) fail(extra.failure);
    }

    // Steps the guest with what its capability calls answered, from a task of the browser's own
    // (never inside the shim's call that asked), and reports it as a step its host ran, which the
    // page never asked for (be-wasm-guest-host's `Event::Ran`).
    // A MessageChannel's message, not setTimeout(0), which browsers clamp to 4 ms once nested.
    const stepping = new MessageChannel();
    stepping.port1.onmessage = () => {
        hostStep = false;
        if (!running || !capabilities) return;
        try {
            const started = performance.now();
            // One that brings the guest nothing (an instance it spawned is done with what it was
            // sent) only reports what its interfaces are doing.
            for (const frame of capabilities.answers(false)) inbox.push(frame);
            if (inbox.length > 0) {
                run("step");
                checkMemory();
            }
            report("ran", performance.now() - started);
        } catch (error) {
            fail(error);
        }
    };
    function askStep() {
        if (hostStep) return;
        hostStep = true;
        stepping.port2.postMessage(null);
    }

    // What the guest sent, its capability frames taken out by the shim, which is handed only the
    // head of each frame to claim it and then only the frames it claimed.
    function routed(frames) {
        const head = capabilities.claim_head();
        const claimed = [];
        const onward = [];
        for (const frame of frames) {
            (capabilities.claims(frame.subarray(0, head)) ? claimed : onward).push(frame);
        }
        if (claimed.length > 0) onward.push(...capabilities.route(claimed));
        return onward;
    }

    // Lets go of what the shim holds for the instance, its sockets and sleeps, once it stopped.
    function stopCapabilities() {
        capabilities?.stop();
        capabilities = null;
    }

    // Where the page holds the clock an instance granted timers sleeps on, in milliseconds, or
    // null while it runs: be-host's wasi.js reads it as the guest's monotonic clock, and the
    // shim times its sleeps on it (be-wasm-sandbox-host's `Clock`). Best-effort: a held clock
    // reaches the worker a message later than the page's frame.
    function holdClock(held) {
        globalThis.be3HeldClock = held;
        capabilities?.hold_clock();
    }

    // The capabilities shim, staged beside the extension that links the guest, for an instance
    // its spawner granted any (`data.grants`).
    async function grant(data) {
        timersGranted = Boolean(data.grants?.timers);
        if (!data.grants) return;
        if (timersGranted) holdClock(data.grants.heldClock ?? null);
        const url = new URL("./block_capabilities_shim.js", data.extension).href;
        const shim = await import(url);
        await shim.default();
        shim.start(
            Boolean(data.grants.net),
            Boolean(data.grants.timers),
            data.grants.audio || null,
            data.grants.sandbox ?? null,
            askStep,
        );
        capabilities = shim;
    }

    // A grant given or taken back while the instance runs, after the
    // frames the page sent before it: the shim serves it from now on, or ends what it held.
    function regrant(data) {
        capabilities?.regrant(data.what, Boolean(data.given), data.value ?? null);
    }

    // A start names the module's URL, which this fetches and compiles, so the browser keeps its
    // compiled code, with a port (`data.ahead`) if the page began to already (be-host's app.js,
    // `prepare`), or hands over one compiled already (be-wasm-sandbox-host's `compile`), with
    // the memory `data.memory` describes if it imports one. The extension it names links it; with
    // none it is a pure guest, instantiated as it is, its randomness drawn from `data.seed`, 32
    // bytes, or the zero seed.
    async function start(data) {
        limit = data.limit;
        // The libraries its spawner has compiled, which the extension links it to and which it
        // hands on to what it spawns.
        const handed = data.libraries?.size ?? 0;
        if (data.libraries) globalThis.be3Libraries = data.libraries;
        await grant(data);
        const loading = data.extension ? import(data.extension) : null;
        let fetched = null;
        let module = data.module;
        if (data.ahead) {
            // One the page compiles already, or why it could not.
            const ahead = await new Promise((resolve) => (data.ahead.onmessage = (event) => resolve(event.data)));
            if (ahead.error) throw new Error(ahead.error);
            ({ module, bytes: fetched } = ahead);
        } else if (!module) {
            const response = await fetch(data.url);
            if (!response.ok) throw new Error(`${data.url} could not be fetched: ${response.status}`);
            // The compile streams, for which the browser keeps the compiled code; where it cannot
            // (a server that says another type), the bytes compile without.
            const [bytes, compiled] = await Promise.all([
                response.clone().arrayBuffer(),
                WebAssembly.compileStreaming(response).catch(() => null),
            ]);
            fetched = bytes;
            module = compiled ?? (await WebAssembly.compile(bytes));
        }
        const wake = () => post({ kind: "wake" });
        if (loading) {
            // An app granted files has its WASI's file calls answered by a files.js worker
            // of its own, which this port reaches (be-host's app.js).
            const files = data.grants?.files ?? null;
            extension = await (await loading).boot({ bytes: fetched, memory: data.memory ?? null, module, guest, imports, initialize, capped, wake, files });
        } else {
            const memory = data.memory ? capped(data.memory) : undefined;
            const wasi = pureWasi(guest, data.seed);
            const answer = (wanted) => {
                if (wanted.kind === "memory") return memory;
                if (wanted.module === "wasi_snapshot_preview1" && Object.hasOwn(wasi, wanted.name)) return wasi[wanted.name];
                return undefined;
            };
            const instance = await WebAssembly.instantiate(module, imports(module, answer));
            guest.exports = instance.exports;
            guest.memory = memory ?? guest.exports.memory;
            guest.bindRealloc(guest.exports.cabi_realloc);
            initialize(guest.exports);
        }
        // Nothing reads the fetched bytes once the module is linked. Detaching frees them now: an
        // idle worker allocates nothing, so V8 would not collect them for the worker's life.
        fetched?.transfer(0);
        run("start");
        checkMemory();
        for (const changed of regrants) regrant(changed);
        regrants = [];
        for (const message of held) extension?.receive(message);
        held = [];
        running = true;
        // Those it had to fetch, its spawner hands to the next.
        const libraries = globalThis.be3Libraries;
        report("ready", 0, libraries?.size > handed ? { libraries } : {});
    }

    return {
        async receive(data) {
            try {
                if (data.kind === "start") {
                    await start(data);
                } else if (data.kind === "step") {
                    if (!running) return;
                    const started = performance.now();
                    if (capabilities) for (const frame of capabilities.answers(true)) inbox.push(frame);
                    for (const frame of data.frames) inbox.push(new Uint8Array(frame));
                    run("step");
                    checkMemory();
                    report("stepped", performance.now() - started);
                } else if (data.kind === "regrant") {
                    if (running) regrant(data);
                    else regrants.push(data);
                } else if (data.kind === "clock") {
                    if (timersGranted) holdClock(data.held);
                } else if (data.kind === "shutdown") {
                    if (guest.exports !== null) run("shutdown");
                    self.close();
                } else if (!running) {
                    held.push(data);
                } else {
                    extension?.receive(data);
                }
            } catch (error) {
                fail(error);
            }
        },
    };
}

export function serve() {
    const guest = runtime((message, transfer) => self.postMessage(message, transfer));
    self.onmessage = (event) => guest.receive(event.data);
}
