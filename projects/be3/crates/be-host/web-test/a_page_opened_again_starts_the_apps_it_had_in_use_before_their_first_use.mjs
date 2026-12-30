// A text was open, so its app was in use: a page opened again with no tab open starts it ahead of
// the next text, as be-host does natively (be-host-tests' a_restarted_host_starts_the_apps_it_had_in_use…).

export default async function (test) {
    const { drive } = test;
    const press = async (target) => {
        await drive("wait", target);
        await drive("click", target);
    };
    await press("#file-tree.new");
    await press('MenuItem "New in My files…"');
    // The picker's row that makes one.
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text"');
    await press('TextInput "Name" value="Text"');
    await drive("key", "Enter");
    await drive("wait", "#text.surface");
    // Before its tab closes: an app no editor holds stops a while after, and is in use no more.
    await drive("synced");
    await press('Button "Close tab"');
    await drive("wait", "No file open");
    // The tabs a page has are kept once they were still for a second
    // (projects/be3/decisions/view_state_is_sent_once_it_is_still.md). Not `synced`, which waits
    // 30 s for the edit to be sealed: as long as the text's app idles before it stops.
    await drive("pause", "1100");
    await drive("settle");
    await test.close();

    // What the page starts a worker with, from its first: an app started and stopped again counts.
    await test.context.addInitScript(() => {
        globalThis.startedApps = [];
        const post = Worker.prototype.postMessage;
        Worker.prototype.postMessage = function (message, ...rest) {
            if (message?.kind === "start" && message.url) globalThis.startedApps.push(message.url);
            return post.call(this, message, ...rest);
        };
    });
    await test.openPage();
    await drive("wait", "No file open");
    await test.until(
        () => test.page.evaluate(() => globalThis.startedApps.some((url) => url.endsWith("/text_block.wasm"))),
        "the page to start the text's app, which nothing opened",
    );
}
