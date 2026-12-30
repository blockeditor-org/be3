// A browser brings up its on-screen keyboard for the hidden textarea as it is focused, once the
// page was ever touched, unless `inputmode` says none. No browser here has such a keyboard, so what
// the test hears is what brings one up: the textarea focused without that. The taps are real
// touches, through DevTools.
export default async function (test) {
    const { drive, page } = test;
    const devtools = await page.context().newCDPSession(page);
    const area = "document.activeElement?.tagName === 'TEXTAREA' ? document.activeElement : undefined";
    await page.evaluate(() => {
        globalThis.keyboards = 0;
        const { focus } = HTMLElement.prototype;
        HTMLElement.prototype.focus = function (...options) {
            if (this.tagName === "TEXTAREA" && this.getAttribute("inputmode") !== "none") {
                globalThis.keyboards += 1;
            }
            return focus.apply(this, options);
        };
    });
    const tap = async (target) => {
        await drive("wait", target);
        const [, x, y, width, height] = (await drive("find", target)).match(
            /at (-?[\d.]+),(-?[\d.]+) size ([\d.]+)x([\d.]+)/,
        );
        const point = { x: Number(x) + Number(width) / 2, y: Number(y) + Number(height) / 2 };
        await devtools.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [point] });
        await devtools.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
        await drive("settle");
        return page.evaluate(`({
            asked: globalThis.keyboards,
            kept: (${area})?.getAttribute("inputmode") === "none",
        })`);
    };
    const expect = (what, heard, asked, kept) => {
        if (heard.asked !== asked || heard.kept !== kept) {
            throw new Error(`${what}: ${JSON.stringify(heard)}, not ${JSON.stringify({ asked, kept })}`);
        }
    };

    const press = async (target) => {
        await drive("wait", target);
        await drive("click", target);
    };
    await press("#dock.files.pin.child.file-tree.new");
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await drive("key", "Enter");
    await drive("wait", "not", 'TextInput "Name" value="Text"');
    await drive("settle");
    const before = await page.evaluate("globalThis.keyboards");

    expect("a tap on a chevron", await tap("#file-tree.unfiled.chevron"), before, true);
    expect("another", await tap("#file-tree.unfiled.chevron"), before, true);
    const text = await tap("#text.surface");
    if (text.asked <= before || text.kept) {
        throw new Error(`a tap in the text: ${JSON.stringify(text)}`);
    }
    // What was typed there reaches it.
    await page.keyboard.type("words");
    await drive("wait", 'words');
    // A keyboard closed meanwhile comes back with a tap in the text, and goes with one elsewhere.
    const again = await tap("#text.surface");
    if (again.asked <= text.asked || again.kept) {
        throw new Error(`another tap in the text: ${JSON.stringify(again)}`);
    }
    expect("a tap on a chevron after it", await tap("#file-tree.unfiled.chevron"), again.asked, true);
}
