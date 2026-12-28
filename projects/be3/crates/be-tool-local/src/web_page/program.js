import { bindMemory } from "./wasi.js";
            import { bindThreads } from "./threads.js";
            import init, * as program from "./__MODULE__.js";

            // beui_host_window::main! exports beui_start, which shows the program in #app
            // until it ends (the HTML core's until it runs), and automate, which drive's browser
            // tests call once beuiStarted gives them the module.
            const status = document.getElementById("status");
            const ready = new Promise((resolve) =>
                document.addEventListener("beui-ready", resolve, { once: true }),
            );
            ready.then(() => (status.hidden = true));
            // The program failed: it draws nothing more, so the page says it.
            const ended = (error) => {
                console.error(error);
                status.hidden = false;
                status.textContent = `The program stopped.\n\n${error}`;
            };
            addEventListener("error", ({ error }) => {
                if (error instanceof WebAssembly.RuntimeError) {
                    ended(error);
                }
            });
            globalThis.beuiStarted = (async () => {
                if (!self.crossOriginIsolated) {
                    throw new Error(
                        "the page is not cross-origin isolated, so it cannot hold the module's " +
                            "shared memory; serve it with Cross-Origin-Opener-Policy: same-origin " +
                            "and Cross-Origin-Embedder-Policy: require-corp",
                    );
                }
                const module = await WebAssembly.compileStreaming(fetch("./__MODULE___bg.wasm"));
                const wasm = await init({ module_or_path: module });
                bindMemory(wasm.memory);
                bindThreads(module, wasm.memory);
                const running = program.beui_start("app");
                running.catch(ended);
                await Promise.race([running, ready]);
                return program;
            })();
            globalThis.beuiStarted.catch(ended);
