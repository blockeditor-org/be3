// A browser may ask the person whether the page may read the clipboard, in a prompt that takes the
// page's focus, and answers the read as the prompt goes: what it brings waits for the focus, and
// lands where it was asked for. A press since, which may have moved the keyboard, ends the paste.
// No browser here shows such a prompt, so the test answers the reads and takes the focus itself.
export default async function (test) {
    const { drive, page } = test;
    const press = async (target, ...rest) => {
        await drive("wait", target);
        await drive("click", target, ...rest);
    };
    await press('TreeItem "My files" > Button "New here"');
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'TextInput "Name" value="Text" focused');
    await drive("key", "Enter");
    await drive("wait", "not", 'TextInput "Name" value="Text"');
    await press("#text.surface");
    await page.evaluate(() => {
        globalThis.reads = [];
        Clipboard.prototype.readText = () => new Promise((answer) => globalThis.reads.push(answer));
    });
    await page.keyboard.type("one ");
    await drive("wait", "one");
    // The text's own menu reads the clipboard. The click it answers with ends once what it asked for
    // was read, or ended.
    const asks = async () => {
        await press("#text.surface", "right");
        await drive("wait", 'MenuItem "Paste"');
        const paste = { ended: false };
        paste.end = drive("click", 'MenuItem "Paste"').then(() => (paste.ended = true));
        await test.until(() => page.evaluate(() => globalThis.reads.length > 0), "the paste to read the clipboard");
        return paste;
    };
    const frames = () =>
        page.evaluate(async () => {
            for (let frame = 0; frame < 10; frame++) await new Promise((drawn) => requestAnimationFrame(drawn));
        });
    const answer = (text) => page.evaluate((text) => globalThis.reads.shift()(text), text);
    const leave = () =>
        page.evaluate(() => {
            globalThis.typing = document.activeElement;
            document.hasFocus = () => false;
            globalThis.typing.blur();
            window.dispatchEvent(new Event("blur"));
        });
    const comeBack = () => {
        delete document.hasFocus;
        window.dispatchEvent(new Event("focus"));
        globalThis.typing.focus();
    };

    const kept = await asks();
    await leave();
    await answer("two ");
    await frames();
    if (kept.ended) throw new Error("a paste ended while the page had no focus");
    await page.evaluate(comeBack);
    await kept.end;
    await drive("wait", "one two");

    // A browser that tells the page of no focus it gave back holds up no later paste.
    await leave();
    await page.evaluate(() => {
        delete document.hasFocus;
        globalThis.typing.focus();
    });
    const missed = await asks();
    await answer("and ");
    await missed.end;
    await drive("wait", "one two and");

    const lost = await asks();
    await leave();
    await answer("three ");
    await frames();
    // Back by a press, which the page hears with its focus.
    await page.evaluate(`(${comeBack})(); document.elementFromPoint(300, 300).dispatchEvent(
        new PointerEvent("pointerdown", { bubbles: true, pointerId: 1, pointerType: "mouse", button: 0, clientX: 300, clientY: 300 }));`);
    await lost.end;
    await drive("settle");
    const tree = await drive("tree");
    if (tree.includes("three")) throw new Error(`a paste landed after a press: ${tree}`);
}
