// How everything in a browser gets a module it runs: the pages, what they compile ahead and the
// libraries apps are linked to import this file, and be-wasm-guest-host's worker (guest.js) has it
// in its own source.

// How long nothing may come of a module before it counts as failed, so whatever waits for it can
// say so: one that still comes, however slowly, takes as long as it likes.
const SILENCE = 30_000;

/**
 * The module at url, compiled, and its bytes. The compile streams, which lets the browser keep
 * the compiled code for the next page that fetches the same module; where it cannot (a server
 * that says another type), the bytes compile without.
 */
export async function fetchModule(url) {
    const fetching = new AbortController();
    let waiting;
    const heard = () => {
        clearTimeout(waiting);
        const due = Date.now() + SILENCE;
        waiting = setTimeout(() => {
            // Well past its time, this device slept, and so did the download.
            if (Date.now() > due + 5_000) heard();
            else fetching.abort(new Error(`${url} stopped downloading`));
        }, SILENCE);
    };
    heard();
    try {
        const response = await fetch(url, { signal: fetching.signal });
        heard();
        if (!response.ok) {
            throw new Error(`${url} could not be fetched: ${response.status}`);
        }
        const heeded = new TransformStream({
            transform(bytes, on) {
                heard();
                on.enqueue(bytes);
            },
            // Compiling what came may take longer.
            flush: () => clearTimeout(waiting),
        });
        const [bytes, compiled] = await Promise.all([
            new Response(response.clone().body.pipeThrough(heeded)).arrayBuffer(),
            WebAssembly.compileStreaming(response).catch(() => null),
        ]);
        return { module: compiled ?? (await WebAssembly.compile(bytes)), bytes };
    } catch (error) {
        // What read the answer hears only that it broke off.
        throw fetching.signal.aborted ? fetching.signal.reason : error;
    } finally {
        clearTimeout(waiting);
    }
}

/**
 * Frees `bytes` now rather than at the next garbage collection. A worker that
 * has linked its app idles until it is asked for something, and V8 collects
 * only as a worker allocates, so the bytes of the modules it fetched (some
 * 100 MB for an app's libraries) would stay in memory for its life. Detaching
 * the buffer frees them at once; the compiled modules keep copies of their own.
 */
export function release(bytes) {
    bytes.transfer(0);
}
