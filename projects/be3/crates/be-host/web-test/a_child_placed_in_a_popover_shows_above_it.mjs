// A child an app places above its own popover shows over it on the web too: the Debug view of
// a canvas previews the canvas's first block, a text, in the text's own editor. Natively this is
// projects/be3/crates/be-host-tests' test of the same name; here the child's canvas must stack above the
// popover's overlay canvas in #layers, not behind the host's canvas in #apps.
export default async function (test) {
    const { drive } = test;
    // Each press waits for its target first.
    const press = async (target, ...rest) => {
        await drive("wait", target);
        await drive("click", target, ...rest);
    };
    await press('TreeItem "My files" > Button "New here"');
    // The picker's row that makes one.
    await press("#picker.new.506689a0-b393-49d9-baab-eb6c7c41f449/main");
    await drive("wait", 'Pane "Canvas"');
    // In a browser the field's focus is the page's, which a click gives it.
    await drive("wait", 'TextInput "Name" value="Canvas"');
    await press('TextInput "Name" value="Canvas"');
    await drive("key", "Enter");
    await drive("wait", "not", 'TextInput "Name" value="Canvas"');
    await drive("wait", 'TreeItem "Canvas"');
    await press("#infinite-canvas.dock.block");
    // The picker's row that makes one.
    await press("#picker.new.91d2f36d-eb23-4a74-b38b-2c866d3343db/main");
    await drive("wait", 'Link "Text" #infinite-canvas.entity.');
    const tree = await drive("tree");
    const close = tree
        .split("\n")
        .slice(tree.split("\n").findIndex((line) => line.includes('Tab "Canvas"')))
        .flatMap((line) => line.trim().split(/\s+/))
        .find((word) => word.startsWith("#dock.tab.") && word.endsWith(".close"));
    await press(close);
    await drive("wait", "not", 'Tab "Canvas"');
    // The files' own row, not the one of what was closed.
    await press('#file-tree.files > TreeItem "Canvas" description="1 item"', "right");
    await press("#file-tree.more");
    await press("#file-tree.open-with");
    await press("#file-tree.open-with.777b1dfa-5369-402e-b22d-7eb56877ad4d");
    await drive("wait", "#block-debug.preview");
    await press("#block-debug.preview");
    await drive("wait", "#block-debug.preview.child");
    await drive("wait", 'Pane "Text"');
    await drive("pause", "500");

    // The child's screen stacks in #layers above the popover's overlay, as the host places them
    // from its last frame: waited for, with what the page held last on failure.
    const stacking = () => {
        const shown = (kind) =>
            [...document.querySelectorAll(`#layers canvas[data-kind="${kind}"]`)]
                .filter((canvas) => getComputedStyle(canvas).visibility !== "hidden")
                .map((canvas) => Number(getComputedStyle(canvas).zIndex) || 0);
        const screens = shown("screen");
        const overlays = shown("overlay");
        const above = screens.length > 0 && overlays.length > 0 && Math.max(...screens) > Math.max(...overlays);
        return { above, screens, overlays };
    };
    try {
        await test.page.waitForFunction(`(${stacking})().above`, null, { timeout: 30000 });
    } catch {
        const last = await test.page.evaluate(`(${stacking})()`);
        throw new Error(`the child's screen did not stack above the popover: ${JSON.stringify(last)}`);
    }
}
