// The first frame after the page grows shows the workspace's backdrop beyond its last frame
// (projects/be3/guides/apps/runtime.md, Late answers). The host draws its own canvas at the new size in that
// frame, but the workspace's canvas, drawn by its app's worker, keeps its old frame at its old
// size until the app's frame of the new size arrives, always a later page frame since the page
// cannot wait on a worker. Beyond that old frame the host's canvas shows the view's backdrop
// (`Backdrop` in be-host's app_view.rs, filling the view's laid box), not the host's own clear
// colour and not a hole onto the page behind it.
//
// The workspace clears to the theme's background, and the host's canvas clears to transparent
// over the page's background of the same colour, so the test tells them apart by having every
// colour clear the page makes, with WebGL or with WebGPU where the browser offers it, clear to
// opaque magenta instead: without the backdrop, the gap reads magenta. The app canvases draw in
// their workers, which the init script does not reach, so they are unchanged. The test reads the
// one canvas the backdrop is drawn on, so what the others then show does not matter. This assumes
// the backdrop is drawn, not cleared to: a backdrop drawn as a clear would read magenta too.
//
// Under a root on the page (`test.root`, be-host's `:root-grown-web-host-test`), the host's
// canvas shows only the background, and the root draws its own surface in a canvas of #layers on
// the page's gpu shim, which the init script reaches, under its other surfaces and with the
// workspace's screen above it in #layers too: the test reads the root's own canvas instead, the
// lowest of its canvases shown, in the first frame it shows at the grown size.

const GROWN = { width: 1160, height: 700 };
const CLEARED = [255, 0, 255];

// Runs in the page before its scripts: keeps the host canvas's drawing buffer readable after the
// frame that drew it, and has every colour clear clear to opaque magenta instead.
function readableAndMagenta() {
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, options) {
        if (kind === "webgl2" || kind === "webgl") options = { ...options, preserveDrawingBuffer: true };
        return getContext.call(this, kind, options);
    };
    window.clears = 0;
    for (const Context of [window.WebGL2RenderingContext, window.WebGLRenderingContext]) {
        if (!Context) continue;
        const clearColor = Context.prototype.clearColor;
        Context.prototype.clearColor = function () {
            window.clears++;
            return clearColor.call(this, 1, 0, 1, 1);
        };
        const clearBufferfv = Context.prototype.clearBufferfv;
        if (clearBufferfv) {
            Context.prototype.clearBufferfv = function (buffer, drawBuffer, values, ...rest) {
                if (buffer === this.COLOR) {
                    window.clears++;
                    return clearBufferfv.call(this, buffer, drawBuffer, new Float32Array([1, 0, 1, 1]));
                }
                return clearBufferfv.call(this, buffer, drawBuffer, values, ...rest);
            };
        }
    }
    if (window.GPUCommandEncoder) {
        const beginRenderPass = GPUCommandEncoder.prototype.beginRenderPass;
        GPUCommandEncoder.prototype.beginRenderPass = function (descriptor) {
            const colorAttachments = [...(descriptor.colorAttachments ?? [])].map((attachment) => {
                if (attachment?.loadOp !== "clear") return attachment;
                window.clears++;
                return { ...attachment, clearValue: { r: 1, g: 0, b: 1, a: 1 } };
            });
            return beginRenderPass.call(this, { ...descriptor, colorAttachments });
        };
    }
}

export default async function (test) {
    await test.context.addInitScript(readableAndMagenta);
    await test.page.close();
    await test.openPage();
    const { drive, page } = test;
    // Where the workspace's screen shows, and the canvas whose frame shows beyond it.
    const where = test.root === undefined ? { screens: "#apps", drawn: "#host" } : { screens: "#layers", drawn: "root" };
    await drive("settle");
    // Settled, the workspace has drawn its screen: wait for its canvas to show, rather than for
    // a length of time.
    await page.waitForFunction(
        (where) =>
            [...document.querySelectorAll(`${where.screens} canvas[data-kind=screen]`)].some(
                (canvas) => getComputedStyle(canvas).display !== "none" && canvas.getBoundingClientRect().width > 0,
            ),
        where,
    );

    // The workspace's canvas: the largest app screen shown, which fills the page.
    const before = await page.evaluate((where) => {
        const screens = [...document.querySelectorAll(`${where.screens} canvas[data-kind=screen]`)]
            .filter((canvas) => getComputedStyle(canvas).display !== "none")
            .map((canvas) => ({ canvas, rect: canvas.getBoundingClientRect() }))
            .sort((a, b) => b.rect.width * b.rect.height - a.rect.width * a.rect.height);
        if (screens.length === 0) return null;
        screens[0].canvas.isTheWorkspace = true;
        const { left, top, right, bottom } = screens[0].rect;
        return { left, top, right, bottom, clears: window.clears };
    }, where);
    if (before === null) throw new Error("the page shows no app screen");
    if (before.clears === 0) {
        throw new Error("the page made no colour clear, so the test cannot tell its clear colour");
    }
    if (before.right > GROWN.width - 100 || before.bottom > GROWN.height - 50) {
        throw new Error(`the workspace's canvas, at ${JSON.stringify(before)}, leaves no room to grow into`);
    }

    // In the ResizeObserver report of the grown size, the host's canvas holds the first frame of
    // that size (the resize's animation frame ran before it): read it there, with where the
    // workspace's canvas is then. A new observer reports its starting size first, so the report
    // is picked by size. The root's canvas takes the grown size once the root drew a frame of it,
    // which the page shows from a later frame than the resize's: under a root, each animation
    // frame looks for the first in which it has.
    const seen = page.evaluate(
        ({ grown, before, where }) =>
            new Promise((resolve) => {
                const read = (drawn) => {
                    const workspace = [...document.querySelectorAll(`${where.screens} canvas`)].find(
                        (canvas) => canvas.isTheWorkspace,
                    );
                    const shown = workspace?.getBoundingClientRect();
                    const box = drawn.getBoundingClientRect();
                    const scale = drawn.width / box.width;
                    const copy = document.createElement("canvas");
                    copy.width = drawn.width;
                    copy.height = drawn.height;
                    const context = copy.getContext("2d");
                    context.drawImage(drawn, 0, 0);
                    const pixel = (x, y) =>
                        [...context.getImageData(Math.round((x - box.left) * scale), Math.round((y - box.top) * scale), 1, 1).data];
                    const right = { x: before.right + 100, y: (before.top + before.bottom) / 2 };
                    const below = { x: (before.left + before.right) / 2, y: before.bottom + 50 };
                    resolve({
                        host: [drawn.width, drawn.height],
                        workspace: shown && { right: shown.right, bottom: shown.bottom },
                        right: { ...right, pixel: pixel(right.x, right.y) },
                        below: { ...below, pixel: pixel(below.x, below.y) },
                        background: document.body.style.background,
                    });
                };
                if (where.drawn === "root") {
                    // The root's own canvas: the lowest it shows, under its other surfaces.
                    const look = () => {
                        const drawn = [...document.querySelectorAll("#layers canvas[data-kind=root]")]
                            .filter((canvas) => getComputedStyle(canvas).display !== "none")
                            .sort((a, b) => Number(getComputedStyle(a).zIndex) - Number(getComputedStyle(b).zIndex))[0];
                        const scale = window.devicePixelRatio;
                        if (drawn?.width === Math.round(grown.width * scale) && drawn.height === Math.round(grown.height * scale)) {
                            read(drawn);
                        } else {
                            requestAnimationFrame(look);
                        }
                    };
                    requestAnimationFrame(look);
                    return;
                }
                const host = document.getElementById("host");
                const observer = new ResizeObserver((entries) => {
                    const entry = entries.find(
                        (entry) =>
                            Math.round(entry.contentRect.width) === grown.width &&
                            Math.round(entry.contentRect.height) === grown.height,
                    );
                    if (!entry) return;
                    observer.disconnect();
                    read(host);
                });
                observer.observe(host);
            }),
        { grown: GROWN, before, where },
    );
    // The observer is listening once its starting report has come, which the page answers after.
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => resolve())));
    await page.setViewportSize(GROWN);
    const first = await seen;
    console.log(`the first frame after the page grew: ${JSON.stringify(first)}`);

    const drawn = where.drawn === "root" ? "root's" : "host's";
    const scale = first.host[0] / GROWN.width;
    if (first.host[0] !== Math.round(GROWN.width * scale) || first.host[1] !== Math.round(GROWN.height * scale)) {
        throw new Error(`the ${drawn} canvas was not drawn at the grown size in the first frame: ${JSON.stringify(first)}`);
    }
    if (!first.workspace || first.workspace.right > before.right || first.workspace.bottom > before.bottom) {
        throw new Error(
            `the workspace's canvas was not at its old size in the first frame, so there is no gap to check: ${JSON.stringify(first)}`,
        );
    }
    // The workspace's backdrop: the theme's background, the colour the host tells the page.
    const backdrop = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(first.background)?.slice(1, 4).map(Number);
    if (!backdrop) throw new Error(`the page's background is not a colour: ${first.background}`);
    for (const [where, { pixel }] of Object.entries({ right: first.right, below: first.below })) {
        const what =
            pixel[3] < 255
                ? `a hole in the ${drawn} canvas`
                : pixel.slice(0, 3).every((value, index) => Math.abs(value - CLEARED[index]) <= 2)
                  ? `the ${drawn} clear colour`
                  : null;
        const matches = pixel.slice(0, 3).every((value, index) => Math.abs(value - backdrop[index]) <= 2);
        if (what !== null || !matches) {
            throw new Error(
                `${where} of the workspace's old frame, the first frame after the page grew showed ` +
                    `${what ?? `rgba(${pixel})`} rather than the workspace's backdrop, rgb(${backdrop}): ${JSON.stringify(first)}`,
            );
        }
    }
}
