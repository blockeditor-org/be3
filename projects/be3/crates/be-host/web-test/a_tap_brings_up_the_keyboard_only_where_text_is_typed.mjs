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
    const tap = (target) => touch(target, 0);
    // A finger put on `target`, moved up by `by` and lifted.
    const touch = async (target, by) => {
        await drive("wait", target);
        const [, x, y, width, height] = (await drive("find", target)).match(
            /at (-?[\d.]+),(-?[\d.]+) size ([\d.]+)x([\d.]+)/,
        );
        const point = { x: Number(x) + Number(width) / 2, y: Number(y) + Number(height) / 2 };
        // Each when it says, 16 ms apart, however slow the machine is: neither a long press nor, as
        // the finger rests before it is lifted, a fling.
        let timestamp = Date.now() / 1000;
        const send = (type, ...touchPoints) =>
            devtools.send("Input.dispatchTouchEvent", { type, touchPoints, timestamp: (timestamp += 0.016) });
        const sent = [send("touchStart", point)];
        for (let moved = 10; moved <= by; moved += 10) {
            sent.push(send("touchMove", { x: point.x, y: point.y - moved }));
        }
        for (let rest = 0; by > 0 && rest < 8; rest++) sent.push(send("touchMove", { x: point.x, y: point.y - by }));
        await Promise.all([...sent, send("touchEnd")]);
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
    const brings = (what, heard, before) => {
        if (heard.asked <= before.asked || heard.kept) {
            throw new Error(`${what} brings no keyboard: ${JSON.stringify(heard)}, after ${JSON.stringify(before)}`);
        }
    };
    const text = await tap("#text.surface");
    brings("a tap in the text", text, { asked: before });
    // What was typed there reaches it.
    await page.keyboard.type("words");
    await drive("wait", 'words');
    await drive("settle");
    const typed = await page.evaluate("globalThis.keyboards");
    if (typed !== text.asked) throw new Error(`typing asked for the keyboard ${typed - text.asked} times more`);
    // A keyboard closed meanwhile comes back with a tap in the text, and goes with one elsewhere.
    const again = await tap("#text.surface");
    brings("another tap in the text", again, text);
    // iOS's Done takes the focus from the page, which a finger that scrolls the text gives back:
    // no field asked anew.
    await page.evaluate("document.activeElement.blur()");
    await drive("settle");
    const scrolled = await touch("#text.surface", 40);
    expect("a scroll of the text after Done", scrolled, again.asked, true);
    const typing = await tap("#text.surface");
    brings("a tap in the text after Done", typing, again);
    // A prompt, or another window, takes the page's focus and the keyboard with it, which nobody
    // closed: it comes back with the focus, if it was up. That it was shows in the page's height.
    const awayAndBack = async (covered) => {
        await page.evaluate((covered) => {
            const height = visualViewport.height - covered;
            Object.defineProperty(visualViewport, "height", { configurable: true, get: () => height });
            document.hasFocus = () => false;
            document.activeElement.blur();
            window.dispatchEvent(new Event("blur"));
            delete visualViewport.height;
            delete document.hasFocus;
            window.dispatchEvent(new Event("focus"));
        }, covered);
        await drive("settle");
        return page.evaluate("globalThis.keyboards");
    };
    const unprompted = await awayAndBack(0);
    if (unprompted !== typing.asked) throw new Error("a keyboard that was down came up with the page's focus");
    const up = await tap("#text.surface");
    brings("a tap in the text after another window", up, typing);
    const returned = await awayAndBack(300);
    if (returned <= up.asked) throw new Error("the keyboard did not come back with the page's focus");
    typing.asked = returned;
    const elsewhere = await tap("#file-tree.unfiled.chevron");
    expect("a tap on a chevron after it", elsewhere, typing.asked, true);

    // A keyboard laid over the page, whose own height stays, leaves the page what it doesn't cover.
    const surface = () => page.evaluate(() => document.querySelector("#host").getBoundingClientRect().height);
    const whole = await surface();
    const cover = (covered, narrower) =>
        page.evaluate(({ covered, narrower }) => {
            delete visualViewport.height;
            delete visualViewport.width;
            const height = visualViewport.height - covered;
            const width = visualViewport.width - narrower;
            if (covered) Object.defineProperty(visualViewport, "height", { configurable: true, get: () => height });
            if (narrower) Object.defineProperty(visualViewport, "width", { configurable: true, get: () => width });
            visualViewport.dispatchEvent(new Event("resize"));
        }, { covered, narrower });
    // Another width under it is a phone's that was turned.
    for (const [covered, narrower] of [[300, 0], [250, 100], [0, 0]]) {
        await cover(covered, narrower);
        await drive("settle");
        const height = await surface();
        if (height !== whole - covered) {
            throw new Error(`under a keyboard of ${covered} the page is ${height} high, of ${whole}`);
        }
    }

    // A text of its own counts its taps from the first again: as many as the first text's asked
    // anew all the same.
    await press("#dock.files.pin.child.file-tree.new");
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await drive("type", "Other");
    await drive("key", "Enter");
    await drive("wait", 'TreeItem "Other"');
    let last = { asked: await page.evaluate("globalThis.keyboards") };
    for (let taps = 1; taps <= 4; taps++) {
        await page.evaluate("document.activeElement.blur()");
        await drive("settle");
        const other = await tap("#text.surface");
        brings(`tap ${taps} in another text after Done`, other, last);
        last = other;
    }
}
