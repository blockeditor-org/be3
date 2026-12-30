// be-root on the web: the root runs on the page and shows the signed-in workspace, its tree
// reaches drive, and the page shows its frame in elements of its own in #layers over the host's
// canvas: the fill under everything, and the screens of the apps it embeds (the workspace's files
// among them), which their workers draw. A surface of the root's own has a canvas only while it
// shows something. drive's `paint`
// reads the frame as the root and its apps painted it, placed where its layers show them. Then,
// with nothing left to do, the page under the root runs no frames: the host asks the root for
// none while nothing wants one. Last, a file chooser the browser does not open is told of.
//
// The idle part keeps the program's clock running and waits in real time on purpose, as the
// shown-again script's does: with the clock stopped, each step a `pause` takes is itself a frame.
export default async function (test) {
    // The harness opened the page and found the workspace's files in the root's tree.
    const { drive, page } = test;

    // Once the root's fill covers the page and an app's screen shows something at its middle.
    await test.until(
        () =>
            page.evaluate(() => {
                const fill = document.querySelector("#layers [data-kind=fill]")?.getBoundingClientRect();
                if (!fill || Math.round(fill.right) !== innerWidth || Math.round(fill.bottom) !== innerHeight) return false;
                for (const canvas of document.querySelectorAll("#layers canvas[data-kind=screen]")) {
                    const { width, height } = canvas;
                    if (width === 0 || height === 0) continue;
                    const reader = new OffscreenCanvas(width, height).getContext("2d");
                    reader.drawImage(canvas, 0, 0);
                    const [, , , alpha] = reader.getImageData(width >> 1, height >> 1, 1, 1).data;
                    if (alpha !== 0) return true;
                }
                return false;
            }),
        "the root's fill and an app's screen to show",
    );

    // The window's painting holds the root's own surfaces and the workspace's screens, with their
    // text, where a painting of the host's canvas alone, which shows only the background, is a
    // few dozen bytes.
    const painting = await drive("paint", "root.paint");
    console.log(`the window's painting is ${painting.length} bytes`);
    if (painting.length < PAINTED_AT_LEAST) {
        throw new Error(`the window's painting is ${painting.length} bytes, too few to hold the root's frame`);
    }

    // Idle on an empty workspace, the page asks the browser for no animation frames and its
    // runner runs none but the few the drive commands that measure it take, where a page drawing
    // every frame would run hundreds. Idle means in step too: the block stack's instance, which
    // the page steps, has done what signing in started (`synced`).
    await drive("settle");
    await drive("synced");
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
    if (!(animationFrames <= MEASURING_FRAMES && runnerFrames <= MEASURING_FRAMES)) {
        throw new Error(
            `idle for ${IDLE_MS} ms under the root, the page ran ${animationFrames} animation frame(s) and its ` +
                `runner ${runnerFrames} frame(s), more than the ${MEASURING_FRAMES} measuring it takes:\n${ran}`,
        );
    }

    // A browser whose last press is used up opens no file chooser and tells the page nothing: the
    // picker says so rather than waiting for one. A call of the page's counts as a press, so here
    // the browser is made to say that none is left.
    await test.page.evaluate(() =>
        Object.defineProperty(navigator, "userActivation", { value: { isActive: false } }),
    );
    await drive("click", "#file-tree.new");
    await drive("click", 'MenuItem "New in My files…"');
    await drive("wait", "#picker.new.every");
    await drive("click", "#picker.new.every");
    await drive("click", 'ListBoxOption "Image"');
    await drive("wait", "The browser opens a file chooser only right after a press");
}

// What the window's painting of the root's frame holds at least, in bytes: its glyphs alone are
// kilobytes.
const PAINTED_AT_LEAST = 2000;

// The idle spell, and the frames the commands that measure it take (as the shown-again script's).
const IDLE_MS = 6000;
const MEASURING_FRAMES = 8;
