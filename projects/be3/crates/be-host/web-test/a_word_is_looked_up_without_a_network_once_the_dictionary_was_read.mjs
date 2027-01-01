// The dictionary every text looks words up in is downloaded with the first word asked for, not with
// the page, and kept by the page's service worker: a page opened without a network has it.
export default async function (test) {
    const { drive, context } = test;
    const asked = [];
    context.on("request", (request) => {
        if (request.url().endsWith("/english.dictionary")) asked.push(request.url());
    });
    const press = async (target, ...how) => {
        await drive("wait", target);
        await drive("click", target, ...how);
    };
    const looksUp = async (word, said) => {
        await press(`Label value="${word}"`, "double");
        await press(`Label value="${word}"`, "right");
        await press('"Look Up"');
        await drive("wait", said);
        await drive("key", "Escape");
        await drive("wait", "not", said);
    };
    await press('TreeItem "My files" > Button "New here"');
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await drive("type", "Notes");
    await drive("key", "Enter");
    await drive("wait", 'TreeItem "Notes"');
    await press("#text.surface");
    await drive("type", "mice");
    await drive("settle");
    await drive("synced");
    // The second page's build is the one the worker keeps.
    await test.close();
    await test.openPage();
    const kept = async () => (await caches.open("be-host")).match("/?kept").then(Boolean);
    await test.until(() => test.page.evaluate(kept), "the build to be the one kept");
    if (asked.length !== 0) throw new Error("the page reads the dictionary before a word is looked up");
    await looksUp("mice", "rodents");
    if (asked.length === 0) throw new Error("the page never read the dictionary");
    await drive("synced");

    await test.close();
    await context.setOffline(true);
    await test.openPage();
    await looksUp("mice", "rodents");
}
