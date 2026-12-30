// Starts the web host in Firefox and uses it a little (firefox_program in drive.bzl):
//
//   node web-firefox-test.mjs --bundle=DIR --firefox=BIN [--out=DIR]
//
// It serves the bundle with no server behind it, opens the page in Firefox through Playwright,
// makes an account on this device, opens its organization, makes a text and types in it.
// Targets are the names `drive` uses, and the typing is the browser's own. Each step has a
// bound, so a page that keeps loading fails it. A failure prints what the host shows and ends
// with status 1. The console (console.log) and a screenshot of the page as it was left
// (screen.png) go to --out, or to a directory it names.

import { appendFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { playwright, serve } from "./browser.mjs";

const TIMEOUT = 120_000;
const option = (name) => process.argv.find((argument) => argument.startsWith(`--${name}=`))?.slice(name.length + 3);
const bundle = option("bundle");
const executablePath = option("firefox");
if (!bundle || !executablePath) {
    console.error("usage: web-firefox-test.mjs --bundle=DIR --firefox=BIN [--out=DIR]");
    process.exit(2);
}
const out = resolve(option("out") ?? mkdtempSync("/tmp/be3-web-firefox-"));
mkdirSync(out, { recursive: true });
const log = join(out, "console.log");
writeFileSync(log, "");

// `work`, unless it takes longer than the bound, which fails naming `what`.
async function bounded(what, work) {
    console.log(what);
    let timer;
    const late = new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error(`${what}: not done within ${TIMEOUT / 1000} s`)), TIMEOUT);
    });
    try {
        return await Promise.race([work(), late]);
    } finally {
        clearTimeout(timer);
    }
}

const server = await serve(resolve(bundle));
const profile = mkdtempSync("/tmp/be3-firefox-");
let context;
let page;
// A command of drive's, answered by the host in the page.
const ask = (words) =>
    page.evaluate(
        async ({ words, timeout }) => {
            const app = await import(new URL("be_host.js", document.baseURI).href);
            return app.automate(words, timeout);
        },
        { words, timeout: TIMEOUT },
    );
const drive = (...words) => bounded(`drive ${words.join(" ")}`, () => ask(words));
const press = async (target) => {
    await drive("wait", target);
    await drive("click", target);
};

let failed = true;
try {
    context = await playwright().firefox.launchPersistentContext(profile, {
        executablePath: resolve(executablePath),
        // Headless, it has no WebGL without a GPU; on a display, Mesa draws it on the CPU.
        headless: false,
        viewport: { width: 960, height: 600 },
        // The site may keep its data, which Firefox would ask the person, and the host waits for.
        firefoxUserPrefs: { "permissions.default.persistent-storage": 1 },
    });
    page = context.pages()[0] ?? (await context.newPage());
    page.on("console", (message) => appendFileSync(log, `[${message.type()}] ${message.text()}\n`));
    page.on("pageerror", (error) => appendFileSync(log, `[pageerror] ${error}\n`));

    await bounded("open the page", () => page.goto(`${server.origin}/?automation`));
    await bounded("the host starts", async () => {
        await page.waitForFunction(() => globalThis.blockStarted !== undefined, null, { timeout: TIMEOUT });
        await page.evaluate(() => globalThis.blockStarted);
    });

    await press('Button "Add account"');
    await press("#account.local");
    await press("#account.name");
    await page.keyboard.type("Ada");
    await press("#account.confirm");
    await press('Button "Personal"');
    await press("#dock.files.pin.child.file-tree.new");
    await press('ListBoxOption "Text"');
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await page.keyboard.press("Enter");
    await drive("wait", "not", 'TextInput "Name" value="Text"');
    await press("#text.surface");
    await page.keyboard.type("Typed in Firefox");
    await drive("wait", "Typed in Firefox");
    failed = false;
} catch (error) {
    console.error(`failed: ${error?.stack ?? error}`);
    const shown = page && (await bounded("what the host shows", () => ask(["--no-settle", "tree"])).catch(String));
    console.error(shown);
} finally {
    await page?.screenshot({ path: join(out, "screen.png"), timeout: 30_000 }).catch((error) => console.error(`no screenshot: ${error}`));
    await context?.close();
    server.close();
    rmSync(profile, { recursive: true, force: true });
    console.log(`the console and a screenshot are in ${out}`);
}
process.exit(failed ? 1 : 0);
