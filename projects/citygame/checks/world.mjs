// Checks of the city as it is planned and lived in, without a browser: builds the whole of it in
// Node, once, and runs each check given in the scope of the game's own scripts.
//
//   node world.mjs --game=DIR --three=three.cjs CHECK.js...
//
// A check is the body of a function that is given `ok(what, passed, seen)`. It sees every name the
// game declares at the top level.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, resolve } from "node:path";

const flag = (name) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const checks = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const game = resolve(flag("game"));
globalThis.THREE = createRequire(import.meta.url)(resolve(flag("three")));
globalThis.addEventListener = () => {};
globalThis.window = {};
const paper = new Proxy({ measureText: (t) => ({ width: t.length * 22 }) }, { get: (o, k) => (k in o ? o[k] : () => {}), set: () => true });
globalThis.document = { createElement: () => ({ getContext: () => paper }), addEventListener() {} };
globalThis.save = (file, text) => writeFileSync(`${game}/${file}`, text);
globalThis.bad = [];
globalThis.report = (check) => (what, passed, seen) => {
    console.log(`${passed ? "  ok  " : " FAIL "} ${check}: ${what}${seen === undefined ? "" : `  [${seen}]`}`);
    if (!passed) bad.push(`${check}: ${what}`);
};

// What the page has and Node lacks: names of props.js and game.js the other scripts use.
const before = `
const flo = (f, b) => f === b.g ? "G" : f === b.hi ? "R" : f < b.g ? "B" + (b.g - f) : String(f - b.g);
const game = {}, SCREENS = [], putScreen = (k, x, y, z, w, h) => TRYING || SCREENS.push({ k, x: wx(x, z), y: T.y + y, z: wz(x, z), r: T.r, w, h });
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
`;
// Made by tools/build.mjs with the help of this very script, so the first time there are none.
const tables = ["busy", "flow"];
const scripts = ["build", "space", "rooms", "layout", "upper", "skyway", "flow", "uses", "ways", "houses", "city", "place", "people", "walk", "busy", "lifts", "things", "economy", "access", "home"];
// The order boot() in game.js builds in, with the meshes thrown away.
const build = `
const MESH = [], keep = g => MESH.push({ p: g.p.slice(0, g.nv * 3), i: g.i.slice(0, g.ni) });
plan(); planBridges(); planHouses(); planNav(0); planNav(1); planUpHouses(); planUpNav(); planPylons(); planPass(); planCover(); planDistricts(); S = signSink(); C = [];
for (const b of B) { G = new Mesher(6e4); GLASS = new Mesher(6e3); DETAIL = new Mesher(6e4); shell(b); keep(G); keep(DETAIL); keep(GLASS); }
for (const p of [0, 1]) { G = new Mesher(6e4); DETAIL = new Mesher(6e4); deck(p); keep(DETAIL); at(PLAT[p].cx, 0, 0, 0, () => station(p)); R = 0; landmarks(p); keep(G); }
for (const u of UPS) { G = new Mesher(6e4); DETAIL = new Mesher(6e4); upperDeck(u); keep(DETAIL); keep(G); }
for (const h of HOUSES) { G = new Mesher(9e3); GLASS = new Mesher(200); const inside = new Mesher(9e3); buildHouse(h, inside); keep(G); keep(inside); keep(GLASS); }
G = new Mesher(6e4); track(); keep(G); for (const p of [0, 1]) { G = new Mesher(6e4); bridges(p); keep(G); } addStatic(C); C = [];
for (const p of [0, 1]) for (const u of [null, ...UPS.filter(u => u.p === p)]) { DETAIL = new Mesher(6e4); fitOut(p, u); keep(DETAIL); }
for (const p of [0, 1]) { crowd(p); DETAIL = new Mesher(6e4); signposts(p, GRIDS.find(g => g.p === p && !g.u)); keep(DETAIL); }
for (const c of C) c.item = 1; addStatic(C); { const c = C; game.TR = trainGeo(); C = c; }
`;
const name = (path) => basename(path, ".js");
const started = performance.now();
new Function(
    [
        before,
        ...scripts.map((s) => (tables.includes(s) && !existsSync(`${game}/${s}.js`) ? "" : readFileSync(`${game}/${s}.js`, "utf8"))),
        build,
        `console.log("city built in " + ((performance.now() - ${started}) / 1000).toFixed(1) + " s");`,
        ...checks.map((path) => `((ok) => {\n${readFileSync(path, "utf8")}\n})(report(${JSON.stringify(name(path))}));`),
    ].join("\n"),
)();
console.log(bad.length ? `${bad.length} failed` : "all passed");
process.exit(bad.length ? 1 : 0);
