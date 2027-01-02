// Runs drive scripts against a web bundle on beui's HTML core, in Chromium
// through Playwright: web_drive_test in drive.bzl, and projects/be3/guides/testing_a_gui.md.
//
//   node web-test.mjs --bundle=DIR [--checks] SCRIPT.drive... [--nocapture] [NAME]
//
// It serves DIR, and for each script opens DIR's index.html with
// ?fixture=<the script's file name>, waits for it to settle and runs the script's commands, one a line
// as `drive -` reads them. The page answers the reading commands through its
// automate(words) (beui-core-html's automate: tree, ids, find, wait,
// settle, pause, clock); click, move, down, up, drag, wheel, type, key and touch (through CDP) are real browser input, at the
// place `find TARGET reveal` answers (the part of the target that shows, once a scroll that cuts it has
// revealed it; after a reveal every target of the command is found again, as native drive
// does), so the browser's own focus, key and text paths run.
// `clipboard TEXT` sets the clipboard, and `back` is the browser's back (a popstate).
// `attribute CSS NAME VALUE|none`, `history LENGTH`, `loads COUNT` and `history-state marker|none` (browser
// only) wait for an element's attribute, the history's length, and whether the current entry's
// state is the page's own back entry (`history.length` never shrinks on back, so only the state
// shows an entry taken back), and `reload` reloads the page; a shared script gives them as
// `#web` lines. `loads COUNT` fails unless the page has loaded exactly COUNT times.
// `activate TARGET` (browser only) clicks what lies at TARGET with no pointer events before the
// click, as the keyboard or a screen reader activates an element.
// `selection none` and `selection some` (browser only) fail unless the page's
// text selection is empty, or holds some text.
// `elements CSS COUNT` (browser only) waits until exactly COUNT elements match CSS.
// `shot NAME CSS [INSET]` (browser only) keeps what the element matching CSS looks like, but for INSET
// pixels at each edge, as NAME the first time, and from then on fails unless it looks just the same.
// `share-sheet` (browser only) gives the page a `navigator.share` that keeps what each share hands
// it, and reloads; `shared TEXT` waits until a share handed it TEXT.
// `css TEXT` (browser only) adds TEXT to the page as a stylesheet, to stand in for a browser
// that lacks a feature the page uses (`* { overflow-anchor: none !important; }` for Safari's
// missing scroll anchoring).
// `role ROLE NAME [STATE...]` (browser only) waits until Playwright's getByRole finds exactly one
// visible element with that ARIA role and exact accessible name, in each STATE given (checked,
// disabled, expanded, inert, modal, pressed, selected, each also as not-STATE, or level=N; inert
// and modal read Chrome's own accessibility tree: modal as the dialog's aria-modal reaches it,
// inert as an inert ancestor leaves the element out of it).
// `roles ROLE COUNT` (browser only) waits until exactly COUNT visible elements have that ARIA
// role, whatever their names.
// After every command the document itself must not scroll or overflow the
// viewport (a beui app owns its viewport, and only its Scrolls scroll), and the
// browser must not draw its focus ring on what beui draws its own for.
// --checks also opens ?checks, once in each colour scheme, and fails on any
// line of the page's checks() that is not "ok". NAME runs only the scripts and checks whose names contain
// it. The browser is BE3_CHROME when set, else Playwright's Chromium; with
// neither, it fails rather than skipping.

import { mkdtemp, readFile, rm } from "node:fs/promises";
import { basename, resolve } from "node:path";

import { launch, serve } from "./browser.mjs";
import { Failure, chord, commands, leadingOptions, shownPlaces, wheelPixels } from "./drive-words.mjs";

const SIZE = { width: 1100, height: 720 };

let bundle;
let checks = false;
let filter = "";
const scripts = [];
for (const argument of process.argv.slice(2)) {
    if (argument.startsWith("--bundle=")) {
        bundle = resolve(argument.slice("--bundle=".length));
    } else if (argument === "--checks") {
        checks = true;
    } else if (argument === "--nocapture") {
        continue;
    } else if (argument.endsWith(".drive")) {
        scripts.push(argument);
    } else {
        filter = argument;
    }
}
if (!bundle) {
    console.error("usage: web-test.mjs --bundle=DIR [--checks] SCRIPT.drive... [NAME]");
    process.exit(1);
}

const server = await serve(bundle);
const origin = `${server.origin}/`;
const temporary = await mkdtemp("/tmp/be3-web-test-");
const browser = await launch({ temporary });

async function open(query, colorScheme = "light") {
    const context = await browser.newContext({ viewport: SIZE, colorScheme });
    const page = await context.newPage();
    // A panic in wasm unwinds through a dozen frames of std before the code
    // that panicked, past the default limit of ten.
    await page.addInitScript(() => {
        Error.stackTraceLimit = 200;
    });
    const log = [];
    const errors = [];
    // How many times the page has loaded, which a reload or a traversal off the page's own
    // entry raises, but a same-document one does not.
    page.beuiLoads = 0;
    page.on("load", () => page.beuiLoads++);
    page.on("console", (message) => log.push(`[${message.type()}] ${message.text()}`));
    page.on("pageerror", (error) => errors.push(String(error?.stack ?? error)));
    await page.goto(origin + query);
    await page.waitForFunction(() => globalThis.beuiStarted !== undefined);
    const started = await page.evaluate(async () => {
        try {
            await globalThis.beuiStarted;
            return null;
        } catch (error) {
            return String(error?.stack ?? error);
        }
    });
    if (started) errors.push(`the page did not start: ${started}`);
    else {
        // As a native program's launch does, start from a settled page: its
        // first frames may still be laying out what it built.
        const { error } = await automate(page, ["settle"]);
        if (error !== undefined) errors.push(`the page did not settle: ${error}`);
    }
    return { context, page, log, errors };
}

async function automate(page, words) {
    return page.evaluate(async (words) => {
        try {
            const tests = await globalThis.beuiStarted;
            return { text: await tests.automate(words) };
        } catch (error) {
            return { error: String(error?.message ?? error) };
        }
    }, words);
}

async function answer(page, words) {
    const { text, error } = await automate(page, words);
    if (error !== undefined) throw new Failure(error);
    return text;
}

async function centers(page, targets, timeout) {
    const ratio = await page.evaluate(() => devicePixelRatio);
    const ask = async (target, mode) => {
        await answer(page, [`--timeout=${timeout}`, "wait", target.startsWith("#") ? target.split("+")[0] : target]);
        return answer(page, [`--timeout=${timeout}`, "find", target, mode]);
    };
    const places = await shownPlaces(ask, targets, ratio);
    return places.map(({ x, y, width, height }) => ({ x: x + width / 2, y: y + height / 2 }));
}

async function center(page, target, timeout) {
    return (await centers(page, [target], timeout))[0];
}

const BUTTONS = { left: "left", right: "right", middle: "middle" };

async function step(page, words) {
    const { timeout, options, rest } = leadingOptions(words);
    const [command, ...args] = rest;
    const settle = () => answer(page, [`--timeout=${timeout}`, "settle"]);
    const reload = async () => {
        await page.reload();
        await page.waitForFunction(() => globalThis.beuiStarted !== undefined);
        const started = await page.evaluate(async () => {
            try {
                await globalThis.beuiStarted;
                return null;
            } catch (error) {
                return String(error?.stack ?? error);
            }
        });
        if (started) throw new Failure(`the page did not start after the reload: ${started}`);
        return settle();
    };
    switch (command) {
        case "click": {
            const buttons = { right: ["right", 1], middle: ["middle", 1], double: ["left", 2] };
            const [button, clickCount] = buttons[args[1]] ?? ["left", 1];
            if (args[1] && !buttons[args[1]]) throw new Failure(`click takes right, middle or double, not ${args[1]}`);
            const { x, y } = await center(page, args[0], timeout);
            await page.mouse.move(x, y);
            await settle();
            await page.mouse.click(x, y, { button, clickCount });
            return settle();
        }
        case "activate": {
            // activate TARGET (browser only): a click with no pointer events before it, on what
            // lies at TARGET, as the keyboard or a screen reader activates an element.
            const { x, y } = await center(page, args[0], timeout);
            await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.click(), [x, y]);
            return settle();
        }
        case "move": {
            const { x, y } = await center(page, args[0], timeout);
            await page.mouse.move(x, y);
            return settle();
        }
        case "drag": {
            const [from, to] = await centers(page, args.slice(0, 2), timeout);
            let steps = 2;
            let button = "left";
            for (const extra of args.slice(2)) {
                if (BUTTONS[extra]) button = BUTTONS[extra];
                else if (/^\d+$/.test(extra)) steps = Number(extra);
                else throw new Failure(`drag takes a number of steps and a button, not ${extra}`);
            }
            await page.mouse.move(from.x, from.y);
            await page.mouse.down({ button });
            for (let at = 1; at <= steps; at += 1) {
                const part = at / steps;
                await page.mouse.move(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part);
                await settle();
            }
            await page.mouse.up({ button });
            return settle();
        }
        case "touch": {
            // touch down|move|up|cancel [FINGER=]TARGET...: fingers through the browser's
            // touch input (CDP), so its touch-action and panning run, as native drive's touch.
            const types = { down: "touchStart", move: "touchMove", up: "touchEnd", cancel: "touchCancel" };
            const type = types[args[0]];
            if (!type) throw new Failure(`touch takes down, move, up or cancel, not ${args[0]}`);
            const named = args.slice(1).map((spec) => {
                const split = /^(\d+)=(.+)$/.exec(spec);
                if (split) return { id: Number(split[1]), target: split[2] };
                if (/^\d+$/.test(spec)) return { id: Number(spec) };
                return { id: 0, target: spec };
            });
            const fingers = (page.beuiFingers ??= new Map());
            const lifting = type === "touchEnd" || type === "touchCancel";
            if (lifting) {
                const lifted = named.length === 0 ? [...fingers.keys()] : named.map((finger) => finger.id);
                if (lifted.length !== fingers.size || lifted.some((id) => !fingers.has(id))) {
                    throw new Failure("the browser lifts every finger at once: touch up names all that are down, or none");
                }
                fingers.clear();
            } else {
                if (named.length === 0 || named.some((finger) => finger.target === undefined)) {
                    throw new Failure("touch down and touch move need a TARGET for each finger");
                }
                const places = await centers(page, named.map((finger) => finger.target), timeout);
                for (const [index, finger] of named.entries()) {
                    const down = fingers.has(finger.id);
                    if (type === "touchStart" && down) throw new Failure(`finger ${finger.id} is already down`);
                    if (type === "touchMove" && !down) throw new Failure(`finger ${finger.id} is not down`);
                    fingers.set(finger.id, places[index]);
                }
            }
            const session = (page.beuiTouch ??= await page.context().newCDPSession(page));
            const touchPoints = [...fingers].map(([id, { x, y }]) => ({ id, x, y }));
            await session.send("Input.dispatchTouchEvent", { type, touchPoints });
            return settle();
        }
        case "down":
        case "up": {
            const named = args.filter((arg) => BUTTONS[arg]);
            const targets = args.filter((arg) => !BUTTONS[arg]);
            const button = BUTTONS[named[0]] ?? "left";
            if (targets[0] !== undefined) {
                const { x, y } = await center(page, targets[0], timeout);
                await page.mouse.move(x, y);
                await settle();
            } else if (command === "down") {
                throw new Failure("down needs a TARGET");
            }
            await (command === "down" ? page.mouse.down({ button }) : page.mouse.up({ button }));
            return settle();
        }
        case "wheel": {
            const { x, y } = await center(page, args[0], timeout);
            await page.mouse.move(x, y);
            await settle();
            await page.mouse.wheel(wheelPixels(args[2]), wheelPixels(args[1]));
            return settle();
        }
        case "resize": {
            const size = /^(\d+)x(\d+)$/.exec(args[0] ?? "");
            if (!size) throw new Failure(`resize takes WIDTHxHEIGHT, not ${args[0]}`);
            await page.setViewportSize({ width: Number(size[1]), height: Number(size[2]) });
            return settle();
        }
        case "type":
            await page.keyboard.type(args.join(" "));
            return settle();
        case "key":
            for (const pressed of args) await page.keyboard.press(chord(pressed));
            return settle();
        case "clipboard": {
            // Sets the clipboard for a following `key ctrl+v`, as native drive's does.
            if (args.length === 0) throw new Failure("clipboard takes the TEXT to hold; the browser run cannot read it back");
            await page.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin });
            await page.evaluate((text) => navigator.clipboard.writeText(text), args.join(" "));
            return "";
        }
        case "back":
            if (args.length > 0) throw new Failure("back takes nothing in the browser, which goes back at once");
            await page.evaluate(() => history.back());
            return settle();
        case "attribute": {
            // attribute CSS NAME VALUE|none: waits until the one element CSS selects has
            // attribute NAME at VALUE, or none.
            const [selector, name, value] = args;
            if (!selector || !name || value === undefined) throw new Failure("attribute takes a CSS selector, a NAME and a VALUE or none");
            const wanted = value === "none" ? null : value;
            try {
                await page.waitForFunction(([selector, name, wanted]) => {
                    const found = document.querySelectorAll(selector);
                    return found.length === 1 && found[0].getAttribute(name) === wanted;
                }, [selector, name, wanted], { timeout: timeout * 1000 });
            } catch {
                const shown = await page.evaluate(([selector, name]) => [...document.querySelectorAll(selector)].map((element) => element.getAttribute(name)), [selector, name]);
                throw new Failure(`${selector} has ${name} ${JSON.stringify(shown)}, not ${JSON.stringify(wanted)}`);
            }
            return "";
        }
        case "css": {
            // css TEXT (browser only): adds TEXT to the page as a stylesheet, so a script can
            // stand in for a browser without a feature (`overflow-anchor: none` for Safari).
            if (args.length === 0) throw new Failure("css takes the stylesheet's TEXT");
            await page.addStyleTag({ content: args.join(" ") });
            return settle();
        }
        case "reload":
            // reload: reloads the page, and waits for it to start and settle again.
            return reload();
        case "share-sheet":
            // share-sheet: gives the page a navigator.share that keeps what each share hands it
            // (its url, else its text) in beuiShared, as a browser with a share sheet would
            // (Chromium on Linux has none), and reloads, since the page reads it as it starts.
            if (args.length > 0) throw new Failure("share-sheet takes nothing");
            await page.addInitScript(() => {
                globalThis.beuiShared = [];
                Object.defineProperty(Navigator.prototype, "share", {
                    configurable: true,
                    value: async (data) => {
                        globalThis.beuiShared.push(data.url ?? data.text);
                    },
                });
            });
            return reload();
        case "shared": {
            // shared TEXT: waits until the page's share sheet (share-sheet) was handed TEXT.
            const wanted = args.join(" ");
            if (!wanted) throw new Failure("shared takes the TEXT a share hands the sheet");
            try {
                await page.waitForFunction((wanted) => globalThis.beuiShared?.includes(wanted), wanted, { timeout: timeout * 1000 });
            } catch {
                const shared = await page.evaluate(() => globalThis.beuiShared ?? null);
                throw new Failure(`the share sheet was handed ${JSON.stringify(shared)}, not ${JSON.stringify(wanted)}`);
            }
            return "";
        }
        case "history": {
            // history LENGTH: waits until the page's history holds LENGTH entries.
            const wanted = Number(args[0]);
            if (!Number.isInteger(wanted)) throw new Failure("history takes a LENGTH");
            try {
                await page.waitForFunction((wanted) => history.length === wanted, wanted, { timeout: timeout * 1000 });
            } catch {
                throw new Failure(`history holds ${await page.evaluate(() => history.length)} entries, not ${wanted}`);
            }
            return "";
        }
        case "loads": {
            // loads COUNT: waits until the page has loaded COUNT times (the first load
            // counts), so a step that must stay on the document can show it did.
            const wanted = Number(args[0]);
            if (!Number.isInteger(wanted)) throw new Failure("loads takes a COUNT");
            const deadline = Date.now() + timeout * 1000;
            while (page.beuiLoads < wanted && Date.now() < deadline) await page.waitForTimeout(20);
            if (page.beuiLoads !== wanted) throw new Failure(`the page loaded ${page.beuiLoads} times, not ${wanted}`);
            return "";
        }
        case "history-state": {
            // history-state marker|none: waits until the current history entry holds the
            // page's own back entry (state beuiBack), or none of it.
            const wanted = { marker: true, none: false }[args[0]];
            if (wanted === undefined) throw new Failure(`history-state takes marker or none, not ${args[0]}`);
            try {
                await page.waitForFunction((wanted) => (history.state?.beuiBack === true) === wanted, wanted, { timeout: timeout * 1000 });
            } catch {
                throw new Failure(`the history entry's state is ${JSON.stringify(await page.evaluate(() => history.state))}, not ${args[0]}`);
            }
            return "";
        }
        case "elements": {
            const [selector, count] = args;
            const wanted = Number(count);
            if (!selector || !Number.isInteger(wanted)) throw new Failure("elements takes a CSS selector and a COUNT");
            try {
                await page.waitForFunction(([selector, wanted]) => document.querySelectorAll(selector).length === wanted, [selector, wanted], { timeout: timeout * 1000 });
            } catch {
                const found = await page.evaluate((selector) => document.querySelectorAll(selector).length, selector);
                throw new Failure(`${found} elements match ${selector}, not ${wanted}`);
            }
            return "";
        }
        case "shot": {
            const [name, selector, inset = "0"] = args;
            const box = selector && await page.locator(selector).boundingBox({ timeout: timeout * 1000 });
            if (!box) throw new Failure("shot takes a NAME, a CSS selector of what shows and an INSET");
            const left = Number(inset);
            const clip = { x: box.x + left, y: box.y + left, width: box.width - 2 * left, height: box.height - 2 * left };
            const shot = await page.screenshot({ clip });
            page.beuiShots ??= new Map();
            const kept = page.beuiShots.get(name);
            if (!kept) page.beuiShots.set(name, shot);
            else if (!kept.equals(shot)) {
                throw new Failure(`${selector} looks unlike ${name}: ${shot.toString("base64")} not ${kept.toString("base64")}`);
            }
            return "";
        }
        case "selection": {
            const wanted = { none: false, some: true }[args[0]];
            if (wanted === undefined) throw new Failure(`selection takes none or some, not ${args[0]}`);
            const selected = await page.evaluate(() => String(getSelection() ?? ""));
            if ((selected.trim() !== "") !== wanted) {
                throw new Failure(selected ? `the page selected ${JSON.stringify(selected)}` : "the page selected nothing");
            }
            return "";
        }
        case "role": {
            const [role, name, ...states] = args;
            if (!role || name === undefined) throw new Failure("role takes a ROLE, a NAME and any STATEs");
            const query = { name, exact: true };
            const ax = {};
            for (const state of states) {
                const level = state.match(/^level=(\d+)$/);
                const [key, value] = level ? ["level", Number(level[1])]
                    : state.startsWith("not-") ? [state.slice(4), false] : [state, true];
                if (!["checked", "disabled", "expanded", "inert", "modal", "pressed", "selected", "level"].includes(key)) {
                    throw new Failure(`role takes checked, disabled, expanded, inert, modal, pressed, selected or level=N, not ${state}`);
                }
                if (key === "modal" || key === "inert") ax[key] = value;
                else query[key] = value;
            }
            if (ax.inert) query.includeHidden = true;
            const found = page.getByRole(role, query);
            try {
                await found.waitFor({ timeout: timeout * 1000 });
            } catch (error) {
                throw new Failure(`getByRole(${JSON.stringify(role)}, ${JSON.stringify(query)}): ${error.message.split("\n")[0]}`);
            }
            if (Object.keys(ax).length > 0) {
                const node = await axNode(page, found);
                const read = {
                    modal: node?.properties?.find(property => property.name === "modal")?.value?.value === true,
                    inert: (node?.ignoredReasons ?? []).some(reason => reason.name.startsWith("inert")),
                };
                for (const [key, wanted] of Object.entries(ax)) {
                    if (read[key] !== wanted) {
                        throw new Failure(`${role} ${JSON.stringify(name)} is ${wanted ? "not " : ""}${key} in Chrome's accessibility tree`);
                    }
                }
            }
            return "";
        }
        case "roles": {
            const [role, wanted] = args;
            const count = Number(wanted);
            if (!role || !Number.isInteger(count) || count < 0) throw new Failure("roles takes a ROLE and a COUNT");
            const found = page.getByRole(role);
            try {
                if (count > 0) await found.nth(count - 1).waitFor({ timeout: timeout * 1000 });
                await found.nth(count).waitFor({ state: "hidden", timeout: timeout * 1000 });
            } catch (error) {
                const shown = await found.count();
                throw new Failure(`getByRole(${JSON.stringify(role)}) found ${shown}, not ${count}: ${error.message.split("\n")[0]}`);
            }
            return "";
        }
        default:
            return answer(page, [...options, `--timeout=${timeout}`, command, ...args]);
    }
}

async function axNode(page, locator) {
    const mark = "data-web-test-ax";
    await locator.evaluate((element, mark) => element.setAttribute(mark, ""), mark);
    const session = await page.context().newCDPSession(page);
    try {
        const { root } = await session.send("DOM.getDocument", { depth: 0 });
        const { nodeId } = await session.send("DOM.querySelector", { nodeId: root.nodeId, selector: `[${mark}]` });
        const { nodes } = await session.send("Accessibility.getPartialAXTree", { nodeId, fetchRelatives: false });
        return nodes[0];
    } finally {
        await session.detach();
        await locator.evaluate((element, mark) => element.removeAttribute(mark), mark);
    }
}

async function pageChecks(page) {
    const moved = await page.evaluate(() => {
        const root = document.scrollingElement;
        const extent = `${root.scrollWidth}x${root.scrollHeight} at ${root.scrollLeft},${root.scrollTop}`;
        const still = root.scrollTop === 0 && root.scrollLeft === 0
            && root.scrollHeight <= innerHeight && root.scrollWidth <= innerWidth;
        return still ? null : `${extent} in a ${innerWidth}x${innerHeight} viewport`;
    });
    if (moved) throw new Failure(`the document scrolls (${moved}); only beui's Scrolls may`);
    const ring = await page.evaluate(() => {
        const focused = document.activeElement;
        if (!focused?.closest(".beui-root") || !focused.hasAttribute("tabindex") || focused.style.outline) return null;
        const style = getComputedStyle(focused);
        return style.outlineStyle === "none" ? null : `${style.outlineStyle} ${style.outlineWidth}`;
    });
    if (ring) throw new Failure(`the browser draws its own focus ring (${ring}) beside beui's`);
}

async function close(opened) {
    await opened.context.close();
}

async function report(opened, failure) {
    const lines = [`FAILED: ${failure}`];
    for (const error of opened.errors) lines.push(`page error: ${error}`);
    try {
        const tree = await automate(opened.page, ["tree"]);
        if (tree.text) lines.push(`the tree:\n${tree.text}`);
    } catch {}
    if (opened.log.length) lines.push(`the page's console:\n${opened.log.join("\n")}`);
    return lines.join("\n");
}

async function runScript(script) {
    const name = basename(script, ".drive");
    const transcript = [];
    const opened = await open(`?fixture=${encodeURIComponent(name)}`);
    try {
        if (opened.errors.length) throw new Failure(opened.errors[0]);
        for (const { line, words } of commands(await readFile(script, "utf8"), { web: true })) {
            transcript.push(`> ${line}`);
            const output = await step(opened.page, words);
            if (output) transcript.push(output.replace(/\n$/, ""));
            if (opened.errors.length) throw new Failure(`the page failed: ${opened.errors[0]}`);
            await pageChecks(opened.page);
        }
        console.log(`ok ${name}`);
        return true;
    } catch (error) {
        const failure = await report(opened, error instanceof Failure ? error.message : String(error?.stack ?? error));
        console.log(`\n${name} (${script})\n${transcript.join("\n")}\n${failure}\n`);
        return false;
    } finally {
        await close(opened);
    }
}

async function runChecks(colorScheme) {
    console.log(`\nchecks (${colorScheme})`);
    const opened = await open("?checks", colorScheme);
    try {
        if (opened.errors.length) throw new Failure(opened.errors[0]);
        await answer(opened.page, ["settle"]);
        const lines = await opened.page.evaluate(async () => (await globalThis.beuiStarted).checks());
        const chosen = lines
            .trim()
            .split("\n")
            .filter((line) => line.includes(filter));
        process.stdout.write(chosen.map((line) => `${line}\n`).join(""));
        if (opened.errors.length) throw new Failure(`the page failed: ${opened.errors[0]}`);
        if (chosen.some((line) => !line.startsWith("ok "))) {
            if (opened.log.length) console.log(`the page's console:\n${opened.log.join("\n")}`);
            return false;
        }
        return true;
    } catch (error) {
        console.log(await report(opened, error instanceof Failure ? error.message : String(error?.stack ?? error)));
        return false;
    } finally {
        await close(opened);
    }
}

let passed = true;
let ran = 0;
for (const script of scripts) {
    if (!basename(script, ".drive").includes(filter)) continue;
    ran += 1;
    passed = (await runScript(script)) && passed;
}
if (checks) {
    for (const colorScheme of ["light", "dark"]) {
        ran += 1;
        passed = (await runChecks(colorScheme)) && passed;
    }
}
await browser.close();
server.close();
await rm(temporary, { recursive: true, force: true });
if (ran === 0) {
    console.log(`no script or check has a name containing ${filter}`);
}
process.exit(passed ? 0 : 1);
