// Once its host settled the page says so, and its build is the kept one: the next start asks the
// server for none of its modules (kept-web-test holds the service worker to the rest).

export default async function (test) {
    // The modules the service worker asked the server for.
    const asked = [];
    test.context.on("request", (request) => {
        const name = new URL(request.url()).pathname.split("/").pop();
        if (request.serviceWorker() && name.endsWith(".wasm")) asked.push(name);
    });
    // The first page was here before the worker, which knows nothing of the files it had, so it
    // has it keep nothing, and the build is kept from the second.
    await test.until(() => test.page.evaluate(() => navigator.serviceWorker.controller !== null), "the worker to answer the page");
    const told = await test.page.evaluate(() => {
        const messages = [];
        const { postMessage } = ServiceWorker.prototype;
        ServiceWorker.prototype.postMessage = (message) => messages.push(message);
        globalThis.beSettled();
        ServiceWorker.prototype.postMessage = postMessage;
        return messages;
    });
    if (told.length > 0) throw new Error(`the first page told the worker ${JSON.stringify(told)}`);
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
