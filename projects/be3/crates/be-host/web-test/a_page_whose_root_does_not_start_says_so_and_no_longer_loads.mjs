// A host whose root cannot start ends, drawing nothing: the page says so in the place of its bar.

export default async function (test) {
    await test.drive("synced");
    await test.close();

    await test.context.addInitScript(() => {
        const fetched = globalThis.fetch;
        globalThis.fetch = async (asked, ...rest) =>
            String(asked?.url ?? asked).endsWith("/be_root.wasm")
                ? new Response("no module")
                : fetched(asked, ...rest);
    });
    // It resolves once the host shows a workspace, which this one never does.
    test.openPage().catch(() => {});
    const said = await test.until(
        () =>
            test.page
                .evaluate(() => document.querySelector("#status:not([hidden]) .detail")?.textContent)
                // The page is closed until the new one opens.
                .catch(() => null),
        "the page to say that the host stopped",
    );
    if (!said.includes("the root be_root.wasm stopped")) throw new Error(`the page says: ${said}`);
}
