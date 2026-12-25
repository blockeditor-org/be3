// Runs the game's scripts in Node, without a page: loads the layers a script needs, builds the city as the page does
// and runs the script in the same scope, where it sees every name the game declares at the top level.
//
//   node world.mjs --game=DIR --tables=DIR --three=three.cjs SCRIPT.js [KEY=VALUE...]
//
// The script's directory names its layer: city, days, life or player; the layers before it come along. A check is given
// `ok(what, passed, seen)` and its values. Whatever belongs to the page alone does nothing here.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, resolve } from "node:path";

const flag = (name) => resolve(process.argv.find((a) => a.startsWith(`--${name}=`)).slice(name.length + 3));
const [script, ...args] = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const game = flag("game"), tables = flag("tables"), layer = basename(dirname(resolve(script)));
const label = [basename(script, ".js"), ...args].join(" ");

// In the order index.html loads them.
const LAYERS = {
    city: ["city/build", "city/windows", "city/space", "city/rooms", "city/fit", "city/dwell", "city/work", "city/layout", "city/crag", "city/giant", "city/upper", "city/skyway", "tables/flow", "city/uses", "city/ways", "city/signnet", "city/fingerposts", "city/rise", "city/houses", "city/homes", "city/city", "city/plans", "city/public", "city/place", "city/sites", "city/market", "city/bath", "city/vaults", "city/undercroft", "city/wicker", "city/backs", "city/library", "city/square", "city/slip", "city/cages", "city/belts", "city/under", "city/under-build", "city/raise"],
    days: ["days/people", "days/rails", "days/ties", "days/under-days", "tables/busy", "days/lifts", "days/economy", "days/home", "days/power", "days/materials", "days/mills", "days/visits", "days/works", "days/stores"],
    life: ["life/looks", "life/gestures", "life/belongings", "life/walk", "life/together", "life/things", "life/hands", "life/chores", "life/machines", "life/stores", "life/works", "life/access"],
    player: ["player/player", "player/bodies", "player/live", "player/shut", "player/cars", "player/route", "player/spacewalk", "player/carry", "player/fixtures"],
};
const names = Object.keys(LAYERS);
if (!names.includes(layer)) throw new Error(`${script}: no layer is called ${layer}`);
const scripts = names.slice(0, names.indexOf(layer) + 1).flatMap((name) => LAYERS[name]);
/** The tables are what tools/tables.mjs makes with the help of this very file, so the first time there are none. */
const read = (name) => {
    const path = name.startsWith("tables/") ? `${tables}/${name.slice(7)}.js` : `${game}/${name}.js`;
    return name.startsWith("tables/") && !existsSync(path) ? "" : readFileSync(path, "utf8");
};

globalThis.THREE = createRequire(import.meta.url)(flag("three"));
globalThis.window = globalThis;
globalThis.addEventListener = () => {};
const paper = new Proxy({ measureText: (t) => ({ width: t.length * 22 }) }, { get: (o, k) => (k in o ? o[k] : () => {}), set: () => true });
globalThis.document = { createElement: () => ({ getContext: () => paper }), addEventListener() {} };
globalThis.save = (file, text) => writeFileSync(`${tables}/${file}`, text);
globalThis.values = Object.fromEntries(args.map((a) => a.split("=")));
let failed = 0;
globalThis.ok = (what, passed, seen) => {
    console.log(`${passed ? "  ok  " : " FAIL "} ${label}: ${what}${seen === undefined ? "" : `  [${typeof seen === "string" ? seen : JSON.stringify(seen)}]`}`);
    if (!passed) failed++;
};
// What the page has and the other layers call.
const page = `
const nothing = () => {}, bench = null, say = nothing, news = nothing, sound = new Proxy({}, { get: () => nothing });
class Display { draw() {} mesh() { return new THREE.Object3D(); } }
const disp = {}, $ = () => ({ style: {} });
`;
const alone = names.filter((name) => !scripts.some((s) => s.startsWith(name))).map((name) => ({ days: "let HOME = null, clk = 0;", player: "let camera = null;" })[name]).join("\n");
const started = performance.now(), text = readFileSync(script, "utf8"), sees = /\bMESHES\b/.test(text);
new Function(
    [
        page,
        alone,
        ...scripts.map(read),
        sees ? `const MESHES = []; for (const _ of raise((g, material = "main") => { const m = new THREE.Mesh(g); MESHES.push([m, material]); return m; })); C = [];\n${readFileSync(new URL("surfaces.js", import.meta.url), "utf8")}` : "{ const none = new THREE.BufferGeometry(); for (const _ of raise(() => new THREE.Mesh(none))); C = []; }",
        ...(layer === "player" ? [readFileSync(new URL("walking.js", import.meta.url), "utf8")] : []),
        `console.log("city built in " + ((performance.now() - ${started}) / 1000).toFixed(1) + " s");`,
        `{\n${text}\n}`,
    ].join("\n"),
)();
console.log(`${failed ? `${failed} failed` : "all passed"} in ${((performance.now() - started) / 1000).toFixed(0)} s, ${(process.resourceUsage().maxRSS / 1024) | 0} MB`);
process.exit(failed ? 1 : 0);
