// A block shown as a tile in Large icons shows what its editor draws, which only that app's worker
// has on its gpu (projects/be3/guides/blocks/host.md, "Thumbnails"): while it is open here a
// picture of its preview view, handed from its worker to the files' worker, and once closed the
// thumbnail read back of it once and kept, with no editor drawing it, on a page opened again too.
// The picture follows the block while it is dragged, when its editor presents faster than its
// pictures are handed over, and an app that stops owing one leaves the page waiting for nothing.

const TILE = 'ListBoxOption "Canvas"';

export default async function (test) {
    const { drive } = test;
    const press = async (target, ...rest) => {
        await drive("wait", target);
        await drive("click", target, ...rest);
    };
    const place = async (target) => {
        const [x, y, width, height] = (await drive("find", target)).match(/-?\d+(\.\d+)?/g).map(Number);
        return { x, y, width, height };
    };
    // The page's pixels in `clip`, as a person sees them: rows of RGBA.
    const pixels = async (clip) => {
        const png = await test.page.screenshot({ clip, scale: "css" });
        return test.page.evaluate(async (png) => {
            const bytes = Uint8Array.from(atob(png), (letter) => letter.charCodeAt(0));
            const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
            const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
            context.drawImage(bitmap, 0, 0);
            const { data } = context.getImageData(0, 0, bitmap.width, bitmap.height);
            const seen = [];
            for (let at = 0; at < data.length; at += 4) seen.push([data[at], data[at + 1], data[at + 2]]);
            return seen;
        }, png.toString("base64"));
    };

    await press("#file-tree.tools.pin.file-tree.new");
    // The picker's row that makes one.
    await press("#picker.new.506689a0-b393-49d9-baab-eb6c7c41f449/main");
    await drive("wait", 'TextInput "Name" value="Canvas"');
    await press('TextInput "Name" value="Canvas"');
    await drive("key", "Enter");
    await drive("wait", "#infinite-canvas.canvas");
    // My files and the canvas beside one another.
    await press('Tab "My files"', "right");
    await press('MenuItem "Split with next tab"');
    await drive("wait", "#infinite-canvas.canvas");
    await drive("settle");
    const stage = await place("#infinite-canvas.canvas");
    const at = (x, y) => [Math.round(stage.x + stage.width * x), Math.round(stage.y + stage.height * y)];
    await press("#infinite-canvas.dock.tool.Rectangle");
    await drive("drag", at(0.2, 0.3).join(","), at(0.6, 0.6).join(","));
    await drive("wait", "GenericContainer #infinite-canvas.entity.");

    // The rectangle's outline, as dark as nothing else in the tile above its name.
    const shown = async (when) => {
        await drive("wait", TILE);
        await test.until(async () => {
            const { x, y, width } = await place(TILE);
            await drive("settle");
            const picture = await pixels({ x, y, width, height: 88 });
            return picture.filter((pixel) => Math.max(...pixel) < 96).length > 50;
        }, `the tile to show the rectangle ${when}`);
    };
    // `running` lists the apps that stopped too.
    const noneRuns = async (when) => {
        let running;
        await test
            .until(async () => !/infinite-canvas .* in \d/.test((running = await drive("running"))), "no canvas editor to run")
            .catch((error) => {
                throw new Error(`${error.message} ${when}:\n${running}`);
            });
    };

    const display = async (name) => {
        // Of two panes side by side in a tab, each has a menu of this name: My files is first.
        const shown = /(#dock(?:\.editors)?\.menu) at (\S+) size (\d+)x(\d+)/.exec(await drive("tree"));
        const [, menu, at, width, height] = shown;
        const [x, y] = at.split(",").map(Number);
        await drive("click", `${x + width / 2},${y + height / 2}`);
        await press(`${menu}.file-tree.view`);
        await press(`${menu}.child.file-tree.display.${name}`);
    };
    await display("large-icons");
    await shown("while it is open");

    // The rectangle resized by its corner, moving with no pause and never let go: the tile shows
    // it anew again and again.
    const { mouse } = test.page;
    const tile = await place(TILE);
    await mouse.move(...at(0.6, 0.6));
    await mouse.down();
    let dragged = true;
    const dragging = (async () => {
        for (let step = 0; dragged; step++) {
            await mouse.move(...at(0.6 + 0.2 * Math.abs(Math.sin(step / 20)), 0.6));
        }
    })();
    const seen = new Set();
    await test.until(async () => {
        const picture = await pixels({ x: tile.x, y: tile.y, width: tile.width, height: 88 });
        return seen.add(JSON.stringify(picture)).size > 4;
    }, "the tile to follow the rectangle as it is dragged");
    dragged = false;
    await dragging;
    await mouse.move(...at(0.6, 0.6));
    await mouse.up();
    await shown("once it is dragged");

    // The app stops as it answers for its picture, which never comes: the page settles, and
    // the app, which the root starts again, shows as before.
    for (const worker of test.page.workers()) {
        await worker.evaluate(() => {
            const receive = self.onmessage;
            self.onmessage = (event) => {
                if (event.data?.kind === "picture") {
                    event.data.port.postMessage = () => {
                        throw new Error("stopped by the test");
                    };
                }
                receive(event);
            };
        });
    }
    const stopped = test.page.waitForEvent("console", (line) =>
        line.text().includes("be3.infinite-canvas stopped: stopped by the test"),
    );
    await drive("--no-settle", "drag", at(0.6, 0.6).join(","), at(0.6, 0.7).join(","));
    await stopped;
    await drive("settle");
    await drive("wait", "#infinite-canvas.canvas");
    await display("compact-tree");
    await display("large-icons");
    await shown("once its app was started again");

    await press('Tab "Canvas"');
    await press('Button "Close document"');
    await drive("wait", "not", "#infinite-canvas.canvas");
    // A preview drawn live stays so while it is placed: placed again, it is a thumbnail's.
    await display("compact-tree");
    await display("large-icons");
    await shown("once it is closed");
    await noneRuns("once it is closed");

    await drive("synced");
    await test.close();
    await test.openPage("", TILE);
    await shown("on a page opened again");
    await noneRuns("on a page opened again");
}
