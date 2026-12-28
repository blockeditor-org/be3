import { fetchModule, release } from "./fetch_module.js";
            import { bindMemory } from "./wasi.js";
            import { bindThreads } from "./threads.js";
            import init, * as program from "./__MODULE__.js";

            // beui_host_window::main! exports beui_start, which shows the program in #app
            // until it ends (the HTML core's until it runs), and automate, which drive's browser
            // tests call once beuiStarted gives them the module.
            const status = document.getElementById("status");
            let ready = false;
            document.addEventListener(
                "beui-ready",
                () => {
                    ready = true;
                    status.hidden = true;
                },
                { once: true },
            );
            // What drive asks is answered from here on, whether or not the program is ready.
            const drivable = new Promise((resolve) =>
                document.addEventListener("beui-running", resolve, { once: true }),
            );
            // The program ended and draws nothing more, so the page says it, once.
            let over = false;
            const ended = (said, why = "") => {
                if (over) {
                    return;
                }
                over = true;
                const [title, detail] = [said, why].map((text) => {
                    const line = document.createElement("div");
                    line.textContent = text;
                    return line;
                });
                detail.className = "detail";
                const reload = document.createElement("button");
                reload.textContent = "Reload";
                reload.addEventListener("click", () => location.reload());
                status.hidden = false;
                status.replaceChildren(title, reload, detail);
            };
            const failed = (error) => {
                console.error(error);
                ended("The program stopped.", String(error));
            };
            // A panic in the module, in a call of the page's or in a task.
            const trapped = (error) => {
                if (error instanceof WebAssembly.RuntimeError) {
                    failed(error);
                }
            };
            addEventListener("error", ({ error }) => trapped(error));
            addEventListener("unhandledrejection", ({ reason }) => trapped(reason));
            globalThis.beuiStarted = (async () => {
                if (!self.crossOriginIsolated) {
                    throw new Error(
                        "the page is not cross-origin isolated, so it cannot hold the module's " +
                            "shared memory; serve it with Cross-Origin-Opener-Policy: same-origin " +
                            "and Cross-Origin-Embedder-Policy: require-corp",
                    );
                }
                const { module, bytes } = await fetchModule("./__MODULE___bg.wasm");
                release(bytes);
                const wasm = await init({ module_or_path: module });
                bindMemory(wasm.memory);
                bindThreads(module, wasm.memory);
                const running = program.beui_start("app").then(() => {
                    if (!ready) {
                        ended("The program closed.");
                    }
                });
                running.catch(failed);
                await Promise.race([running, drivable]);
                return program;
            })();
            globalThis.beuiStarted.catch((error) => over || failed(error));
