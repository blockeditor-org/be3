// The page can be installed as an app: Chromium finds nothing missing, and its icons are there. As
// an app it keeps clear of what covers the screen's edges, colours the system's bars as its theme
// is, and opens a link of its own where it runs, without loading again and out of the address.
export default async function (test) {
    const { drive, page } = test;
    const devtools = await page.context().newCDPSession(page);
    const expect = (what, found, wanted) => {
        const [has, wants] = [JSON.stringify(found), JSON.stringify(wanted)];
        if (has !== wants) throw new Error(`${what}: ${has}, not ${wants}`);
    };

    const { installabilityErrors } = await devtools.send("Page.getInstallabilityErrors");
    expect("what keeps it from being installed", installabilityErrors, []);
    const { errors, data } = await devtools.send("Page.getAppManifest");
    expect("what is wrong with its manifest", errors, []);
    expect("how it opens", JSON.parse(data).display, "standalone");
    const sides = await page.evaluate(async () => {
        const manifest = await (await fetch(document.querySelector("link[rel=manifest]").href)).json();
        const icons = manifest.icons.map(({ src, sizes }) => [src, sizes]);
        icons.push([document.querySelector("link[rel=apple-touch-icon]").href, "180x180"]);
        const wrong = [];
        for (const [src, sizes] of icons) {
            const picture = await createImageBitmap(await (await fetch(src)).blob());
            if (`${picture.width}x${picture.height}` !== sizes) wrong.push(src);
        }
        return wrong;
    });
    expect("the icons of another size than they say", sides, []);

    const bars = () =>
        page.evaluate(() => {
            const [red, green, blue] = document
                .querySelector("meta[name=theme-color]")
                .content.match(/\d+/g)
                .map(Number);
            return red + green + blue > 382 ? "light" : "dark";
        });
    for (const colorScheme of ["dark", "light"]) {
        await page.emulateMedia({ colorScheme });
        await test.until(async () => (await bars()) === colorScheme, `the system's bars to be ${colorScheme}`);
    }

    // As on an iPhone: a bar over the top, and the home indicator.
    const top = async () => Number((await drive("find", "#dock.files.menu")).match(/at -?[\d.]+,(-?[\d.]+)/)[1]);
    const before = await top();
    await devtools.send("Emulation.setSafeAreaInsetsOverride", { insets: { top: 47, bottom: 34 } });
    await test.until(async () => (await top()) === before + 47, "the page to keep clear of the top");
    await devtools.send("Emulation.setSafeAreaInsetsOverride", { insets: {} });
    await test.until(async () => (await top()) === before, "the page to take the top again");

    for (const target of ["#file-tree.host-menu", "#host.menu.contacts", "#host.contacts.new-link"]) {
        await drive("wait", target);
        await drive("click", target);
    }
    await drive("wait", "#host.contacts.link");
    const link = (await drive("tree"))
        .split("\n")
        .map((line) => line.split('value="')[1]?.split('"')[0])
        .find((value) => value?.includes("#contact/"));
    const ada = await test.account("Ada");
    await ada.page.evaluate((link) => {
        globalThis.sameLoad = true;
        location.hash = new URL(link).hash;
    }, link);
    await ada.drive("wait", 'AlertDialog "Connect?"');
    const seen = await ada.page.evaluate(() => [location.hash, globalThis.sameLoad]);
    expect("the address, and whether the page is the same still", seen, ["", true]);
}
