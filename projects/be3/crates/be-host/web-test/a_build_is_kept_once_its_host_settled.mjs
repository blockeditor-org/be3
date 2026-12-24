// Once its host settled the page says so, and its build is the kept one: the next start asks the
// server for none of its modules (kept-web-test holds the service worker to the rest).

export default async function (test) {
    // The modules the service worker asked the server for.
    const asked = [];
    test.context.on("request", (request) => {
        const name = new URL(request.url()).pathname.split("/").pop();
        if (request.serviceWorker() && name.endsWith(".wasm")) asked.push(name);
    });
    // The first page was here before the worker, which keeps the build from the second.
    await test.drive("synced");
    await test.close();
    await test.openPage();
    const kept = async () => (await caches.open("be-host")).match("/?kept").then(Boolean);
    await test.until(() => test.page.evaluate(kept), "the build to be the one kept");
    if (!asked.includes("be_root.wasm")) throw new Error(`the worker asked for ${asked}, without the root`);
    await test.drive("synced");
    await test.close();

    asked.length = 0;
    await test.openPage();
    if (asked.length > 0) throw new Error(`a start of the kept build asked the server for ${asked}`);
}
