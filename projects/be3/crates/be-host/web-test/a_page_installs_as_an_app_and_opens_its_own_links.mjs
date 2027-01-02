// The page can be installed as an app: Chromium finds nothing missing, and its icons are there. As
// an app it keeps clear of what covers the screen's edges, colours the system's bars as its theme
// is, and opens a link of its own where it runs, without loading again and out of the address.
import { createServer, request } from "node:http";
import { connect } from "node:net";

// The page's server at an address of its own, which lets the page call it, as the deployment's
// gateway does: answers the address.
async function serverElsewhere(origin) {
    const { hostname, port } = new URL(origin);
    const lets = { "access-control-allow-origin": origin, "access-control-allow-credentials": "true" };
    const server = createServer((asked, answer) => {
        if (asked.method === "OPTIONS") {
            answer.writeHead(204, {
                ...lets,
                "access-control-allow-methods": "GET, POST, PUT, OPTIONS",
                "access-control-allow-headers": asked.headers["access-control-request-headers"] ?? "",
            });
            answer.end();
            return;
        }
        const headers = { ...asked.headers, host: `${hostname}:${port}` };
        const passed = request({ hostname, port, path: asked.url, method: asked.method, headers }, (said) => {
            answer.writeHead(said.statusCode, { ...said.headers, ...lets });
            said.pipe(answer);
        });
        passed.on("error", () => answer.destroy());
        asked.pipe(passed);
    });
    server.on("upgrade", (asked, socket, head) => {
        const passed = connect(port, hostname, () => {
            const headers = Object.entries({ ...asked.headers, host: `${hostname}:${port}` });
            passed.write([`GET ${asked.url} HTTP/1.1`, ...headers.map(([name, value]) => `${name}: ${value}`), "", ""].join("\r\n"));
            passed.write(head);
            passed.pipe(socket);
            socket.pipe(passed);
        });
        passed.on("error", () => socket.destroy());
        socket.on("error", () => passed.destroy());
    });
    await new Promise((listening) => server.listen(0, "127.0.0.1", listening));
    server.unref();
    return `http://127.0.0.1:${server.address().port}`;
}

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
    const top = async () => Number((await drive("find", "#file-tree.search")).match(/at -?[\d.]+,(-?[\d.]+)/)[1]);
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
    // As deployed: the server is at another address than the page, and links name the server's.
    const server = await serverElsewhere(new URL(page.url()).origin);
    const ada = await test.account("Ada", server);
    await ada.page.evaluate((link) => {
        globalThis.sameLoad = true;
        location.hash = new URL(link).hash;
    }, link);
    await ada.drive("wait", 'AlertDialog "Connect?"');
    const seen = await ada.page.evaluate(() => [location.hash, globalThis.sameLoad]);
    expect("the address, and whether the page is the same still", seen, ["", true]);
    await ada.drive("click", "#host.contacts.offered.cancel");
    await ada.drive("key", "Escape");
    await ada.drive("wait", "not", 'Dialog "Contacts"');

    // The system hands the installed app's page the links it opens: its server's, and another's.
    await ada.page.addInitScript(() => {
        const launchQueue = { setConsumer: (launch) => (globalThis.launch = launch) };
        Object.defineProperty(globalThis, "launchQueue", { value: launchQueue });
        // The second in which the page's own launch may come ends as the test says.
        const { setTimeout } = globalThis;
        const waiting = [];
        globalThis.setTimeout = (run, delay, ...rest) => {
            if (delay !== 1000) return setTimeout(run, delay, ...rest);
            waiting.push(run);
            return 0;
        };
        globalThis.passSecond = () => waiting.splice(0).forEach((run) => run());
    });
    await ada.page.reload();
    const launch = (targetURL) => ada.page.evaluate((targetURL) => globalThis.launch({ targetURL }), targetURL);
    await test.until(() => ada.page.evaluate("Boolean(globalThis.launch)"), "the page to take launches");
    await ada.drive("wait", "#file-tree.host-menu");
    await launch("https://example.com/#contact/ABC");
    await ada.drive("settle");
    await ada.drive("wait", "not", "AlertDialog");
    await launch(`${server}/${new URL(link).hash}`);
    await ada.drive("wait", 'AlertDialog "Connect?"');
    await ada.drive("click", "#host.contacts.offered.cancel");
    await ada.drive("wait", "not", "AlertDialog");

    // A page loaded at a link opens it once, though the launch that loaded it names it too.
    const { hash } = new URL(link);
    const loadAtLink = async () => {
        const address = await ada.page.evaluate((hash) => {
            history.replaceState(null, "", hash);
            return location.href;
        }, hash);
        await ada.page.reload();
        await ada.drive("wait", 'AlertDialog "Connect?"');
        await ada.drive("click", "#host.contacts.offered.cancel");
        await ada.drive("key", "Escape");
        await ada.drive("wait", "not", 'Dialog "Contacts"');
        return address;
    };
    await launch(await loadAtLink());
    await ada.drive("settle");
    // A link that is none opens Contacts, whose button waits for what was asked of the server: had
    // the link been opened again, "Connect?" would be there by the time the button can be pressed.
    await launch(`${server}/#contact/none`);
    await ada.drive("wait", "That is not a contact link.");
    await ada.drive("wait", "#host.contacts.new-link");
    await ada.drive("wait", "not", "disabled #host.contacts.new-link");
    await ada.drive("wait", "not", "AlertDialog");
    await ada.drive("key", "Escape");
    await ada.drive("wait", "not", 'Dialog "Contacts"');

    // A later launch is the person opening the link again.
    const address = await loadAtLink();
    await ada.page.evaluate(() => globalThis.passSecond());
    await launch(address);
    await ada.drive("wait", 'AlertDialog "Connect?"');

    // A page that can't tell its server opens no link, which stays in the address for a reload.
    await ada.page.addInitScript(() => {
        const { fetch } = globalThis;
        globalThis.fetch = (asked, ...rest) =>
            String(asked).endsWith("build-info.json") ? Promise.reject(new TypeError("offline")) : fetch(asked, ...rest);
    });
    await ada.page.evaluate((hash) => history.replaceState(null, "", hash), hash);
    await ada.page.reload();
    await ada.drive("wait", 'Label value="Reload to open the link."');
    expect("the address of a page that can't open its link", await ada.page.evaluate("location.hash"), hash);
}
