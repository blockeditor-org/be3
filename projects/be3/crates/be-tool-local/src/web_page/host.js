import { fetchModule, release } from "./fetch_module.js";
            import { prepare } from "./app.js";
            import { bindMemory, refuseFiles, CONTROL } from "./wasi.js";
            import { bindMemory as bindEnvironmentMemory } from "./env.js";
            import { bindHostFiles, bindThreads, receiveLetters, refuseThreads } from "./threads.js";
            import init, {
                be_letter_arrived,
                beui_start,
                link_opened,
                push_open,
                push_pressed,
                push_register,
                push_server_key,
                push_unregister,
            } from "./be_host.js";
            import {
                bindPush,
                currentPush,
                pushPermission,
                pushState,
                subscribePush,
                unsubscribePush,
            } from "./push.js";

            // The page's own bar (`#status`) stays over the canvas until the root shows its first
            // screen: until then the canvas shows nothing, or a bar of the root's just as this one.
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
            const address = location.href;
            // The next start's background, before anything of the program loaded (`background.js`):
            // kept only while the app is light on a dark system or the other way round.
            addEventListener("pagehide", () => {
                const shown = document.body.style.background;
                const [red, green, blue] = shown.match(/\d+/g)?.map(Number) ?? [];
                const light = red + green + blue > 382;
                try {
                    if (blue === undefined) {
                        return;
                    }
                    if (light === matchMedia("(prefers-color-scheme: light)").matches) {
                        localStorage.removeItem("be-background");
                    } else {
                        localStorage.setItem("be-background", shown);
                    }
                } catch {}
            });

            // Resolved once the module can be called, so drive waits for it
            // after a reload; automation asks made before the app runs wait
            // in its inbox.
            let started;
            globalThis.blockStarted = new Promise((resolve, reject) => {
                started = { resolve, reject };
            });
            globalThis.blockStarted.catch(() => {});

            // The host ended, by itself or as it failed with `error`: it draws nothing more, so the
            // page says it. What fails after that fails for it, and says nothing new.
            let over = false;
            function ended(error) {
                if (over) {
                    return;
                }
                over = true;
                const title = document.createElement("div");
                const reload = document.createElement("button");
                reload.textContent = "Reload";
                reload.addEventListener("click", () => location.reload());
                const parts = [title, reload];
                if (error === undefined) {
                    title.textContent = "be-host closed.";
                } else {
                    title.textContent =
                        error?.name === "BeSavedData"
                            ? "be-host couldn't open its saved data."
                            : ready
                              ? "be-host stopped because of an error."
                              : "be-host couldn't start.";
                    const detail = document.createElement("div");
                    detail.className = "detail";
                    detail.textContent = error?.message ?? String(error);
                    parts.push(detail);
                }
                status.hidden = false;
                status.replaceChildren(...parts);
            }
            // A panic in the module, in a call of the page's or in a task: nothing runs on after it.
            const trapped = (error) => {
                if (error instanceof WebAssembly.RuntimeError) {
                    ended(error);
                }
            };
            addEventListener("error", ({ error }) => trapped(error));
            addEventListener("unhandledrejection", ({ reason }) => trapped(reason));

            function show(text) {
                status.hidden = false;
                status.innerHTML = "";
                const body = document.createElement("div");
                body.className = "detail";
                body.textContent = text;
                status.append(body);
            }

            // One tab at a time owns the files: a second waits here until the
            // first closes, and then starts. The lock is held until the page
            // goes away.
            async function ownTheFiles() {
                if (!navigator.locks) {
                    return;
                }
                const held = (resolve) => (lock) => {
                    resolve(lock !== null);
                    return lock === null ? undefined : new Promise(() => {});
                };
                const name = "be-host-files";
                const owned = await new Promise((resolve) =>
                    navigator.locks.request(name, { ifAvailable: true }, held(resolve)),
                );
                if (!owned) {
                    const bar = [...status.childNodes];
                    show("be-host is open in another tab. It opens here once that tab is closed.");
                    await new Promise((resolve) => navigator.locks.request(name, held(resolve)));
                    status.replaceChildren(...bar);
                }
            }

            // The worker that answers the module's file calls (files.js), and
            // the shared channel they reach it through.
            async function startFiles() {
                const channel = {
                    control: new SharedArrayBuffer(CONTROL.WORDS * 4),
                    args: new SharedArrayBuffer(CONTROL.ARGUMENTS * 8),
                };
                const worker = new Worker(new URL("./files.js", import.meta.url), { type: "module" });
                const ready = new Promise((resolve, reject) => {
                    worker.onmessage = (event) => resolve(event.data);
                    worker.onerror = (event) => reject(new Error(`the file worker failed: ${event.message}`));
                });
                worker.postMessage(channel);
                await ready;
                return { worker, channel };
            }

            // The build this page is of. While it is open sw.js keeps that build's files, and once the
            // host settled that build is the one opened without a network, if sw.js answered this page:
            // of the first one it knows no files.
            const build = new URL("./", document.baseURI).href;
            navigator.locks?.request(`be-host-build ${build}`, { mode: "shared" }, () => new Promise(() => {}));
            const answered = navigator.serviceWorker?.controller;
            globalThis.beSettled = () => answered?.postMessage({ settled: build });

            try {
                if (!self.crossOriginIsolated) {
                    throw new Error(
                        "the page is not cross-origin isolated, so it cannot hold the " +
                            "shared memory the module's threads run on; the server must send " +
                            "Cross-Origin-Opener-Policy: same-origin and " +
                            "Cross-Origin-Embedder-Policy: require-corp",
                    );
                }

                // The module is compiled here rather than inside the glue,
                // because starting a thread means instantiating this very
                // module again on a Worker, and only the page holds it.
                // Kept for opening offline (sw.js): the bundle's own worker,
                // answering for the page's own address and below. Deployed,
                // the page is the entry point at / and the bundle is under
                // /data/BUILD/web/, whose worker may answer for / because the
                // CDN sends Service-Worker-Allowed: / (projects/be3/guides/hosting.md).
                navigator.serviceWorker
                    ?.register(new URL("sw.js", document.baseURI), {
                        scope: new URL("./", location.href).href,
                    })
                    .catch((error) => console.warn("the app cannot be kept for offline use", error));
                await ownTheFiles();
                // What the host starts first: its root, with the libraries it is linked to, and the
                // block stack's instance.
                prepare(["be_root.wasm", "stack.wasm"]);
                const files = await startFiles();
                const { module, bytes } = await fetchModule("./be_host_bg.wasm");
                release(bytes);
                const wasm = await init({ module_or_path: module });
                // The glue runs the module's start function before returning,
                // so this is the earliest the shims can be given memory.
                bindMemory(wasm.memory);
                bindEnvironmentMemory(wasm.memory);
                bindThreads(module, wasm.memory);
                receiveLetters(be_letter_arrived);
                // The page makes no file call and starts no thread: files.js answers the host's
                // worker, in its own memory, a thread would share the page's, and either fails
                // loudly here (projects/be3/decisions/the_web_page_never_waits.md).
                refuseFiles();
                refuseThreads();
                bindHostFiles(files);
                bindPush({
                    open: push_open,
                    pressed: push_pressed,
                    changed: () => globalThis.bePush.sync().catch(() => {}),
                });
                // What the host's "Notifications" switch calls (projects/be3/plans/notifications.md):
                // `enable` must run in a person's gesture.
                globalThis.bePush = {
                    permission: pushPermission,
                    state: pushState,
                    // The address of this browser's subscription, or null.
                    async address() {
                        return (await currentPush())?.address ?? null;
                    },
                    unsubscribe: unsubscribePush,
                    async enable() {
                        const { address, p256dh, auth, replaced } = await subscribePush(await push_server_key());
                        try {
                            if (replaced) {
                                await push_unregister(replaced).catch(() => {});
                            }
                            await push_register(address, p256dh, auth);
                        } catch (error) {
                            // Not registered, so not on: leave no subscription behind.
                            await unsubscribePush().catch(() => {});
                            throw error;
                        }
                        return address;
                    },
                    async disable() {
                        const address = await unsubscribePush();
                        if (address) {
                            await push_unregister(address);
                        }
                    },
                    // Tells the server about this browser's subscription for the open
                    // organization: it is registered per organization, and the push service
                    // may have replaced it while no page was open.
                    async sync() {
                        const current = await currentPush();
                        if (current) {
                            await push_register(current.address, current.p256dh, current.auth);
                        }
                    },
                };
                // A page opened by pressing a notification names what it opens in the address.
                try {
                    const url = new URL(location.href);
                    const opened = url.searchParams.get("open-pushed");
                    if (opened !== null) {
                        push_pressed(opened);
                        url.searchParams.delete("open-pushed");
                        history.replaceState(history.state, "", url);
                    }
                } catch (error) {
                    console.warn("what a notification opens could not be opened", error);
                }
                // A link of the page's own (an invitation's, a share's or a contact's) in the address, a
                // bearer secret, is taken out of there, so that a reload does not open it again.
                const openAddress = () => {
                    if (link_opened(location.href)) {
                        history.replaceState(history.state, "", location.pathname + location.search);
                    }
                };
                openAddress();
                addEventListener("hashchange", openAddress);
                // One page holds the files, so the installed app opens a link in the page there is
                // (`launch_handler`). The launch that opened this page has its link in the address.
                let own = address;
                globalThis.launchQueue?.setConsumer(({ targetURL }) => {
                    if (targetURL && targetURL !== own) {
                        link_opened(targetURL);
                    }
                    own = null;
                });
                started.resolve();

                // Until the host ends.
                await beui_start("host");
                ended();
            } catch (error) {
                console.error(error);
                started.reject(error);
                ended(error);
            }
