// A page left open while its server was updated goes on with what the browser keeps, which opens
// and takes edits as when offline, says that it must be updated to sync, and Reload, only once
// pressed, brings the build that is served now, which syncs them.
export default async function (test) {
    const { drive } = test;
    const press = async (target) => {
        await drive("wait", target);
        await drive("click", target);
    };
    await press('TreeItem "My files" > Button "New here"');
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await drive("key", "Enter");
    await press("#text.surface");
    await drive("type", "Soup");
    await drive("wait", "Soup");
    await drive("synced");
    await test.close();
    // The page is of another build than the server until it is served as it is again.
    const older = async (route) => {
        const answer = await route.fetch();
        const info = await answer.json();
        // The page may still be at about:blank as it asks.
        const url = new URL(route.request().url()).origin;
        const default_server = { name: "The server", api_url: url, auth_url: url };
        await route.fulfill({ response: answer, json: { ...info, id: "x".repeat(info.id.length), default_server } });
    };
    await test.context.route("**/build-info.json", older);
    await test.openPage();
    const reload = "#toast.18446744073709551613.action.update";
    await test.drive("wait", reload);
    await press("#text.surface");
    await drive("key", "ctrl+End");
    await drive("type", " and bread");
    await drive("wait", "Soup and bread");
    // Kept, and opened again by the older build still, in the only organization this browser knows.
    // Leaving the workspace saves what a reload right after the typing would have asked about.
    await press("#file-tree.host-menu");
    await press("#host.menu.switch-organization");
    await drive("wait", 'Button "Personal"');
    await drive("settle");
    await test.page.reload();
    await drive("wait", "Soup and bread");
    await drive("wait", reload);

    const asked = [];
    test.page.on("dialog", async (dialog) => {
        asked.push(dialog.type());
        await dialog.accept();
    });
    const reloads = async () => {
        const loaded = test.page.waitForEvent("load");
        // The page may go before it answers.
        await Promise.all([loaded, test.drive("--no-settle", "click", reload).catch(() => {})]);
    };
    // What can't be written keeps the page, which says so, until Reload is pressed again: then the
    // browser asks.
    await press("#text.surface");
    await drive("key", "ctrl+End");
    await drive("store", "hold");
    await drive("--no-settle", "type", " and salt");
    await drive("--no-settle", "click", reload);
    await drive("--no-settle", "wait", "Saving changes…");
    if (asked.length > 0) throw new Error("the page went before it gave up on saving");
    await reloads();
    if (asked.splice(0).length !== 1) throw new Error("a page with something unsaved went unasked");
    await drive("wait", reload);
    await drive("wait", "Soup and bread");

    await test.context.unroute("**/build-info.json", older);
    // Typed just before, which it saves first, however slow the machine: the browser has nothing to
    // ask about.
    await press("#text.surface");
    await drive("key", "ctrl+End");
    await drive("type", " and wine");
    await reloads();
    await test.until(() => test.drive("synced").then(() => true, () => false), "the page to sync once it is of the server's build");
    await drive("wait", "not", reload);
    await drive("wait", " and wine");
    if (asked.length > 0) throw new Error("the browser asked about what was typed");
}
