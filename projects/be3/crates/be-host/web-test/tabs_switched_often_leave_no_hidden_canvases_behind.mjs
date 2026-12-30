// A canvas whose layer leaves the root's list stays
// hidden only while its app still holds the surface (`Root::holds_app_surface`), and leaves the
// page once the app's worker reports letting it go (app.js's `released`). A text shown again
// comes back on new surfaces, so switching between two texts' tabs again and again would leave
// a hidden canvas for every surface each showing had, were the releases not heard; heard, the
// page holds no more hidden ones after many switches than after each tab showed a second time.

const FIRST_SWITCHES = 4;
const SWITCHES = 12;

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
    const held = [];
    for (let switched = 1; switched <= SWITCHES; switched++) {
        const name = switched % 2 === 1 ? "One" : "Two";
        await press(`Tab "${name}"`);
        await drive("wait", `Tab "${name}" selected`);
        await drive("wait", "#text.surface");
        await drive("settle");
        held.push(
            await page.evaluate(() => {
                const screens = [...document.querySelectorAll("#layers canvas[data-kind=screen]")];
                const shown = screens.filter((canvas) => getComputedStyle(canvas).display !== "none").length;
                return { shown, hidden: screens.length - shown };
            }),
        );
    }
    const said = JSON.stringify(held);
    if (held.some(({ shown }) => shown === 0)) throw new Error(`the page shows no app screen: ${said}`);
    const first = Math.max(...held.slice(0, FIRST_SWITCHES).map(({ hidden }) => hidden));
    if (held.slice(-2).some(({ hidden }) => hidden > first)) {
        throw new Error(`the page holds ever more hidden screen canvases as tabs are switched: ${said}`);
    }
    console.log(`the screen canvases after each switch: ${said}`);
}
