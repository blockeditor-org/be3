// Runs a page that checks itself (page_test in drive.bzl) in Chromium through
// Playwright:
//
//   node page-test.mjs DIR
//
// DIR is served as it is, and its index.html sets globalThis.outcome to a
// promise of { passed: true, message } or { error }. `began(check)` says which of its checks it
// is in from now on, which a page that runs out of time is failed with. The browser is BE3_CHROME
// when set, else Playwright's Chromium, as for projects/be3/buck/program/web-test.mjs.
// `await deliverPush(text)` delivers a push whose
// payload is `text` to its service worker, as a push service would (DevTools
// `ServiceWorker.deliverPushMessage`). `await putInput(words)` puts in input as a person would,
// trusted as theirs is, through Playwright: `key CODE` presses and lets go of the key a DOM
// `code` names, `move X Y` moves the mouse to that point of the viewport, `press` and `release`
// its left button, `wheel-down` turns its wheel a notch towards the person, and `resize W H`
// makes the viewport that size. `time-zone NAME` takes the browser to that time zone.

import { mkdtemp, rm } from "node:fs/promises";
import { resolve } from "node:path";

import { launch, serve } from "./browser.mjs";

const TIMEOUT = 60_000;
const directory = resolve(process.argv[2] ?? ".");

const server = await serve(directory);
const temporary = await mkdtemp("/tmp/be3-page-test-");
// Sound plays without the gesture a person's browser waits for.
const browser = await launch({ args: ["--autoplay-policy=no-user-gesture-required"], temporary });
let failed = true;
// Each check the page began, and when.
const begun = [];

// Which check the page is in and how long each before it took, which tells a hang from a slow run.
function progress() {
    const now = performance.now();
    const took = begun.map(({ check, at }, index) => {
        const ended = begun[index + 1]?.at ?? now;
        return `${((ended - at) / 1000).toFixed(1)}s ${check}`;
    });
    const running = took.pop();
    if (!running) return "";
    return `, ${running} (still running)${took.length > 0 ? `; before it: ${took.join(", ")}` : ""}`;
}

try {
    const context = await browser.newContext();
    const page = await context.newPage();
    page.on("console", (message) => console.log(`[${message.type()}] ${message.text()}`));
    page.on("pageerror", (error) => console.log(`[pageerror] ${error}`));
    const { origin } = server;
    const session = await context.newCDPSession(page);
    let registration;
    session.on("ServiceWorker.workerRegistrationUpdated", ({ registrations }) => {
        registration = registrations.at(-1)?.registrationId ?? registration;
    });
    await session.send("ServiceWorker.enable");
    await page.exposeFunction("deliverPush", async (data) => {
        if (!registration) {
            throw new Error("no service worker is registered");
        }
        await session.send("ServiceWorker.deliverPushMessage", { origin, registrationId: registration, data });
    });
    await page.exposeFunction("putInput", async (words) => {
        const [kind, ...rest] = words.split(" ");
        const numbers = rest.map(Number);
        switch (kind) {
            case "key":
                return await page.keyboard.press(rest[0]);
            case "move":
                return await page.mouse.move(numbers[0], numbers[1]);
            case "press":
                return await page.mouse.down();
            case "release":
                return await page.mouse.up();
            case "wheel-down":
                return await page.mouse.wheel(0, 100);
            case "resize":
                return await page.setViewportSize({ width: numbers[0], height: numbers[1] });
            case "time-zone":
                return await session.send("Emulation.setTimezoneOverride", { timezoneId: rest[0] });
            default:
                throw new Error(`putInput does not know ${words}`);
        }
    });
    await page.exposeFunction("began", (check) => void begun.push({ check, at: performance.now() }));
    await page.goto(`${origin}/`);
    // Timed here, so a page whose thread hangs is stopped too.
    let timer;
    const late = new Promise((resolve) => {
        timer = setTimeout(() => resolve({ error: `timed out${progress()}` }), TIMEOUT);
    });
    const outcome = await Promise.race([page.evaluate(() => globalThis.outcome), late]);
    clearTimeout(timer);
    if (outcome?.passed === true) {
        console.log(outcome.message ?? "the page passed");
        failed = false;
    } else {
        console.error(`the page failed: ${outcome?.error ?? JSON.stringify(outcome)}`);
    }
} finally {
    await browser.close();
    server.close();
    await rm(temporary, { recursive: true, force: true });
}
process.exit(failed ? 1 : 0);
