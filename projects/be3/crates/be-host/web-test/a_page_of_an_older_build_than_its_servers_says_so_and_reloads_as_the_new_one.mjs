// A page left open while its server was updated goes on with what the browser keeps, says that it
// must be updated to sync, and Reload brings the build that is served now, which syncs.
export default async function (test) {
    await test.drive("synced");
    await test.close();
    // The page is of another build than the server until it is served as it is again.
    const older = async (route) => {
        const answer = await route.fetch();
        const info = await answer.json();
        await route.fulfill({ response: answer, json: { ...info, id: "x".repeat(info.id.length) } });
    };
    await test.context.route("**/build-info.json", older);
    await test.openPage();
    const reload = "#toast.18446744073709551613.action.update";
    await test.drive("wait", reload);
    await test.drive("wait", "#file-tree.filter");

    await test.context.unroute("**/build-info.json", older);
    const loaded = test.page.waitForEvent("load");
    // The page may go before it answers.
    await Promise.all([loaded, test.drive("click", reload).catch(() => {})]);
    await test.until(() => test.drive("synced").then(() => true, () => false), "the page to sync once it is of the server's build");
    await test.drive("wait", "not", reload);
}
