// The first frame after the page grows shows the workspace's backdrop beyond its last frame
// (projects/be3/guides/apps/runtime.md, Late answers). The root answers that frame at the new
// size, but the workspace's canvas, drawn by its app's worker, keeps its old frame at its old size
// until the app's frame of the new size arrives, always a later page frame since the page cannot
// wait on a worker. Beyond that old frame shows the fill of the root's lowest layer, an element of
// #layers under every canvas: the view's backdrop, not a hole onto the page behind it.
//
// The page's own background is of the same colour, so the test looks at the fill itself.

const GROWN = { width: 1160, height: 700 };

export default async function (test) {
    const { drive, page } = test;
    await drive("settle");
    // Settled, the workspace has drawn its screen: wait for its canvas to show, rather than for
    // a length of time. It is the largest app screen shown, which fills the page.
    const before = await test.until(
        () =>
            page.evaluate(() => {
                const screens = [...document.querySelectorAll("#layers canvas[data-kind=screen]")]
                    .filter((canvas) => getComputedStyle(canvas).display !== "none")
                    .map((canvas) => ({ canvas, rect: canvas.getBoundingClientRect() }))
                    .sort((a, b) => b.rect.width * b.rect.height - a.rect.width * a.rect.height);
                if (!screens[0]?.rect.width) return null;
                screens[0].canvas.isTheWorkspace = true;
                const { right, bottom } = screens[0].rect;
                return { right, bottom };
            }),
        "the workspace's screen to show",
    );
    if (before.right > GROWN.width - 100 || before.bottom > GROWN.height - 50) {
        throw new Error(`the workspace's canvas, at ${JSON.stringify(before)}, leaves no room to grow into`);
    }

    // The fill takes the grown size as the root answers a frame of it: each animation frame looks
    // for the first in which it has, and where the workspace's canvas is then.
    const seen = page.evaluate(
        (grown) =>
            new Promise((resolve) => {
                const look = () => {
                    const fill = [...document.querySelectorAll("#layers [data-kind=fill]")].sort(
                        (a, b) => Number(getComputedStyle(a).zIndex) - Number(getComputedStyle(b).zIndex),
                    )[0];
                    const box = fill?.getBoundingClientRect();
                    if (!box || Math.round(box.right) !== grown.width || Math.round(box.bottom) !== grown.height) {
                        requestAnimationFrame(look);
                        return;
                    }
                    const workspace = [...document.querySelectorAll("#layers canvas")].find(
                        (canvas) => canvas.isTheWorkspace,
                    );
                    const shown = workspace?.getBoundingClientRect();
                    resolve({
                        workspace: shown && { right: shown.right, bottom: shown.bottom },
                        fill: { left: box.left, top: box.top, color: getComputedStyle(fill).backgroundColor },
                        background: getComputedStyle(document.body).backgroundColor,
                    });
                };
                requestAnimationFrame(look);
            }),
        GROWN,
    );
    // The first look is waiting once a frame has passed.
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => resolve())));
    await page.setViewportSize(GROWN);
    const first = await seen;
    const said = JSON.stringify(first);
    console.log(`the first frame after the page grew: ${said}`);
    if (!first.workspace || first.workspace.right > before.right || first.workspace.bottom > before.bottom) {
        throw new Error(`the workspace's canvas was not at its old size in that frame, so there is no gap: ${said}`);
    }
    // The workspace's backdrop: the theme's background, the colour the host tells the page.
    if (first.fill.left !== 0 || first.fill.top !== 0 || first.fill.color !== first.background) {
        throw new Error(`beyond the workspace's old frame the first frame after the page grew showed no backdrop: ${said}`);
    }
}
