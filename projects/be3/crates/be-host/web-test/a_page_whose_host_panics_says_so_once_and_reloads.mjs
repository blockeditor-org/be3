// A panic in the host's module, in a frame or in a task, traps, and the host draws nothing more: the
// page says so, keeps saying what failed first, and starts over as its button is pressed.

export default async function (test) {
    // Traps as a panic does, with `how` calling it as the module's code is.
    const trap = (how) =>
        test.page.evaluate((how) => {
            // A module that exports one function, "f", of the one instruction `unreachable`.
            const bytes = [
                0, 97, 115, 109, 1, 0, 0, 0, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 7, 5, 1, 1, 102, 0, 0, 10, 5, 1, 3, 0,
                0, 11,
            ];
            const { f } = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(bytes))).exports;
            if (how === "frame") requestAnimationFrame(() => f());
            else Promise.resolve().then(() => f());
        }, how);
    const said = () =>
        test.page
            .evaluate(() => {
                const status = document.querySelector("#status:not([hidden])");
                return status?.querySelector("button") ? status.textContent : null;
            })
            // The page is closed as it reloads.
            .catch(() => null);
    for (const how of ["frame", "task"]) {
        await test.drive("synced");
        await trap(how);
        const text = await test.until(said, "the page to say that the host stopped");
        if (!text.includes("stopped because of an error") || !text.includes("unreachable"))
            throw new Error(`after a panic in a ${how} the page says: ${text}`);
        await test.page.evaluate(() => {
            dispatchEvent(new ErrorEvent("error", { error: new WebAssembly.RuntimeError("a second one") }));
        });
        if ((await said()) !== text) throw new Error(`the page now says: ${await said()}`);
        await Promise.all([
            test.page.waitForNavigation(),
            test.page.evaluate(() => document.querySelector("#status button").click()),
        ]);
        await test.page.waitForFunction(() => document.getElementById("status").hidden);
    }
}
