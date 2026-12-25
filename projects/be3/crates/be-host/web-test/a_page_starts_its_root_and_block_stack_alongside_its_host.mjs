// The root, the libraries it is linked to and the block stack's instance start once the host runs,
// so the page fetches and compiles them while it does the host's own module, each once.

export default async function (test) {
    await test.drive("synced");
    await test.close();

    // The host's module is handed to the page only once the test lets it go.
    await test.context.addInitScript(() => {
        const compile = WebAssembly.compileStreaming;
        const released = new Promise((resolve) => (globalThis.releaseHost = resolve));
        WebAssembly.compileStreaming = async (source) => {
            const response = await source;
            if (response.url.endsWith("/be_host_bg.wasm")) await released;
            return compile.call(WebAssembly, response);
        };
    });
    const asked = [];
    test.context.on("request", (request) => {
        const name = new URL(request.url()).pathname.split("/").pop();
        const started = name === "be_root.wasm" || name === "stack.wasm" || name.startsWith("lib-");
        // What the service worker asks for in turn is not the page's.
        if (started && !request.serviceWorker()) asked.push(name);
    });
    const opening = test.openPage();
    opening.catch(() => {});
    const libraries = () => asked.filter((name) => name.startsWith("lib-"));
    await test.until(
        () => asked.includes("be_root.wasm") && asked.includes("stack.wasm") && libraries().length === 2,
        "the page to ask for the root, its two libraries and the block stack while its host is on its way",
    );
    await test.page.evaluate(() => globalThis.releaseHost());
    await opening;

    const again = asked.filter((name, at) => asked.indexOf(name) !== at);
    if (again.length > 0) throw new Error(`the page asked again for ${again}`);
}
