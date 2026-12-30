// A view the host shows again (a text's body and format bar, after a tab switch) shows its last
// frame until its app draws it anew, as natively (projects/be3/guides/apps/runtime.md, Layout and present
// commits): the page keeps a hidden view's canvas, with what the app's worker last drew into it,
// and shows that canvas again, rather than a fresh one that stays empty until the app answers.
//
// Then, with nothing left to do, the page runs no frames
// (projects/be3/guides/apps/runtime.md, Late answers and idle editors): over an idle spell it asks the browser
// for no animation frames and the runner runs none but the few the drive commands that measure it
// take. A page that drew nothing every frame would run hundreds.
//
// The idle part keeps the program's clock running and waits in real time on purpose: with the
// clock stopped, each step a `pause` takes is itself a frame, so the count would measure the
// pause rather than the page. Do not turn it into a stopped-clock pause.

// The idle spell, and the most frames it may take: far more than the commands that measure it run
// (3 to 9 seen, more of them on a busy machine), and far fewer than drawing every frame would.
const IDLE_MS = 6000;
const MOST_FRAMES = 30;

export default async function (test) {
    const { drive, page } = test;
    // Each press waits for its target first.
    const press = async (target, ...rest) => {
        await drive("wait", target);
        await drive("click", target, ...rest);
    };
    for (const name of ["One", "Two"]) {
        await press("#file-tree.new");
        await press('MenuItem "New in My files…"');
        // The picker's row that makes one.
        await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
        await drive("wait", 'TextInput "Name" value="Text"');
        await press('TextInput "Name" value="Text"');
        await drive("key", "ctrl+a");
        await drive("type", name);
        await drive("key", "Enter");
        await drive("wait", `TreeItem "${name}"`);
    }
    // Each step on the page's console, among what its canvases did (be-host's canvases.rs).
    const step = (what) => page.evaluate((what) => console.debug(`test: ${what}`), what);
    await drive("wait", 'Tab "Two" selected');
    await step("switching to One");
    await press('Tab "One"');
    await drive("wait", 'Tab "One" selected');
    await drive("wait", "#text.surface");
    await drive("settle");

    // The screens shown while One's tab is, marked; then every screen canvas that shows from the
    // switch back to One on, noted as it shows.
    const shown = (canvas) =>
        canvas.dataset.kind === "screen" && canvas.isConnected && getComputedStyle(canvas).display !== "none";
    const marked = await page.evaluate(`(() => {
        const shown = ${shown};
        const canvases = [...document.querySelectorAll("canvas")].filter(shown);
        for (const canvas of canvases) canvas.beforeTheSwitch = true;
        return canvases.length;
    })()`);
    if (marked === 0) throw new Error("One's tab shows no app screen");

    await step(`marked ${marked}; switching to Two`);
    await press('Tab "Two"');
    await drive("wait", 'Tab "Two" selected');
    await drive("settle");

    await page.evaluate(`(() => {
        const shown = ${shown};
        window.freshScreens = [];
        const note = () => {
            for (const canvas of document.querySelectorAll("canvas")) {
                if (shown(canvas) && !canvas.beforeTheSwitch && !canvas.afterTheSwitch) {
                    canvas.afterTheSwitch = true;
                    // What the page noted of how it came to show it (be-host's canvases.rs).
                    window.freshScreens.push({ style: canvas.getAttribute("style"), ...canvas.dataset });
                }
            }
        };
        for (const id of ["apps", "layers"]) {
            new MutationObserver(note).observe(document.getElementById(id), {
                childList: true,
                subtree: true,
                attributes: true,
                attributeFilter: ["style"],
            });
        }
    })()`);
    await step("switching back to One");
    await press('Tab "One"');
    await drive("wait", 'Tab "One" selected');
    await drive("wait", "#text.surface");
    await drive("settle");

    const fresh = await page.evaluate("window.freshScreens");
    if (fresh.length > 0) {
        const canvases = await page.evaluate(
            `[...document.querySelectorAll("canvas")].map((canvas) => ({ ...canvas.dataset, before: !!canvas.beforeTheSwitch, style: canvas.getAttribute("style") }))`,
        );
        throw new Error(
            `shown again, One's tab showed ${fresh.length} canvas(es) that were not its last frame, ` +
                `empty until its app drew them: ${JSON.stringify(fresh)}\nevery canvas: ${JSON.stringify(canvases)}`,
        );
    }
    const back = await page.evaluate(`(() => {
        const shown = ${shown};
        return [...document.querySelectorAll("canvas")].filter(shown).filter((canvas) => canvas.beforeTheSwitch).length;
    })()`);
    if (back !== marked) {
        throw new Error(`One's tab showed ${marked} screen(s) before the switch and ${back} of them after it`);
    }

    // The texts made above seal what they were given once they have been quiet a while (a type
    // module's seal after a quiet spell), which is work left to do, not an idle page: wait for it.
    await drive("synced");
    // A focused caret blinks for ten seconds after it last moved, asking for frames as it should
    // (CARET_BLINKS_FOR, 10.6 s, which a page cannot read); the spell starts after that. The
    // test waits it out rather than moving the keyboard off the text, so the idle spell is the
    // page as a person left it, with a text open and focused.
    await drive("pause", "11000");
    await page.evaluate(`(() => {
        window.animationFrames = 0;
        const request = window.requestAnimationFrame.bind(window);
        window.requestAnimationFrame = (callback) =>
            request((time) => {
                window.animationFrames++;
                return callback(time);
            });
    })()`);
    await drive("frames");
    await drive("pause", String(IDLE_MS));
    const ran = await drive("frames");
    const animationFrames = await page.evaluate("window.animationFrames");
    const runnerFrames = Number(/^window: (\d+) frames/m.exec(ran)?.[1]);
    if (!(animationFrames <= MOST_FRAMES && runnerFrames <= MOST_FRAMES)) {
        throw new Error(
            `idle for ${IDLE_MS} ms, the page ran ${animationFrames} animation frame(s) and its runner ` +
                `${runnerFrames} frame(s), more than ${MOST_FRAMES}:\n${ran}`,
        );
    }
}
