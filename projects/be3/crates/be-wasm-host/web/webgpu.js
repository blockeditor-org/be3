// be-wasm-guest-webgpu in a browser, run as standalone.js runs the standalone guest: it passes
// every shape the gpu's WIT uses, and sends "done" once all of it answered as it should. What it
// waits on settles between its steps, so it is stepped until it has.

import { fetchModule } from "./bundle/fetch_module.js";
import { runtime } from "./bundle/guest.js";

// Which the worker has in its own source (be-wasm-guest-host's src/web.rs).
globalThis.fetchModule = fetchModule;

const STEPS = 2000;

async function run() {
    const posted = [];
    const guest = runtime((message) => posted.push(message));
    await guest.receive({
        kind: "start",
        url: new URL("./webgpu.wasm", import.meta.url).href,
        extension: new URL("./bundle/app.js", import.meta.url).href,
        imports: [],
    });
    for (let step = 1; step <= STEPS; step++) {
        await guest.receive({ kind: "step", frames: [] });
        const failed = posted.find(({ kind }) => kind === "error");
        if (failed) {
            return { error: failed.message };
        }
        const frames = posted.flatMap((report) => report.frames ?? []).map((frame) => new TextDecoder().decode(frame));
        if (frames.length > 0) {
            return frames[0] === "\0done"
                ? { passed: true, message: `every shape of the gpu's WIT crossed in Chromium, in ${step} steps` }
                : { error: `the app sent ${JSON.stringify(frames)}` };
        }
        await new Promise((resolve) => setTimeout(resolve, 5));
    }
    return { error: `the app was not done in ${STEPS} steps` };
}

self.onmessage = async () => {
    try {
        self.postMessage(await run());
    } catch (error) {
        self.postMessage({ error: String(error?.stack ?? error) });
    }
};
