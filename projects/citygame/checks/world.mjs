// Runs checks of the game's scripts in Node, without a page: loads the layers they need, builds the city once, as the page
// does, and runs one check after another in the same scope, where each sees every name the game declares at the top level.
//
//   node world.mjs --game=DIR --tables=DIR --three=three.cjs --check=NAME:SCRIPT.js[:KEY=VALUE...]... [NAME]
//
// The scripts' directory names their layer: city, days, life or player; the layers before it come along. A check is given
// `ok(what, passed, seen)` and its values. Whatever belongs to the page alone does nothing here. Checks share one city,
// since building it costs more than most of them, so each leaves it as it was. What is said of each, and the last NAME, are
// as in page.mjs (projects/monorepo/buck/node/defs.bzl).
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, resolve } from "node:path";
import { LAYERS, STUBS } from "./layers.mjs";

const flag = (name) => resolve(process.argv.find((a) => a.startsWith(`--${name}=`)).slice(name.length + 3));
const wanted = process.argv.slice(2).find((a) => !a.startsWith("--")) || "";
const checks = process.argv.filter((a) => a.startsWith("--check=")).map((a) => a.slice(8).split(":")).map(([name, script, ...values]) => ({ name: `citygame::${name}`, script, values: Object.fromEntries(values.map((a) => a.split("="))) })).filter((c) => c.name.includes(wanted));
const game = flag("game"), tables = flag("tables"), layer = basename(dirname(resolve(checks[0].script)));

const names = Object.keys(LAYERS);
if (!names.includes(layer)) throw new Error(`${checks[0].script}: no layer is called ${layer}`);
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
let failed = 0;
globalThis.ok = (what, passed, seen) => {
    console.log(`${passed ? "  ok  " : " FAIL "} ${what}${seen === undefined ? "" : `  [${typeof seen === "string" ? seen : JSON.stringify(seen)}]`}`);
    if (!passed) failed++;
};
const alone = names.filter((name) => !scripts.some((s) => s.startsWith(name))).map((name) => ({ days: "let HOME = null, clk = 0;", player: "let camera = null;" })[name]).join("\n");
const started = performance.now(), texts = checks.map((c) => readFileSync(c.script, "utf8")), sees = texts.some((text) => /\bMESHES\b/.test(text));
const failures = [];
globalThis.run9 = (i, check) => {
    console.log(`test ${checks[i].name} ... `);
    failed = 0;
    globalThis.values = checks[i].values;
    const from = performance.now();
    try {
        check();
    } catch (e) {
        ok("the check ran to its end", false, e.stack.slice(0, 900));
    }
    console.log(`${failed ? `${failed} failed` : "all passed"} in ${((performance.now() - from) / 1000).toFixed(1)} s`);
    console.log(failed ? "FAILED" : "ok");
    if (failed) failures.push(checks[i].name);
};
console.log(`running ${checks.length} tests`);
new Function(
    [
        STUBS,
        alone,
        ...scripts.map(read),
        sees ? `const MESHES = []; for (const _ of raise((g, material = "main") => { const m = new THREE.Mesh(g); MESHES.push([m, material]); return m; })); C = [];\n${readFileSync(new URL("surfaces.js", import.meta.url), "utf8")}` : "{ const none = new THREE.BufferGeometry(); for (const _ of raise(() => new THREE.Mesh(none))); C = []; }",
        // everybody lives their day, as on the page, and what that leaves behind is put out
        ...(["life", "player"].includes(layer) ? ["census(); for (const p of PS) buildNet(p); seatSlots(); populate(); const STAYS = PEOPLE.map((c) => c.segs.length); settleTraces((g) => new THREE.Mesh(g));"] : []),
        ...(layer === "player" ? [readFileSync(new URL("walking.js", import.meta.url), "utf8")] : []),
        `console.log("city built in " + ((performance.now() - ${started}) / 1000).toFixed(1) + " s");`,
        ...texts.map((text, i) => `run9(${i}, () => {\n${text}\n});`),
    ].join("\n"),
)();
console.log(`${failures.length ? `failed: ${failures.join(", ")}` : "all passed"} in ${((performance.now() - started) / 1000).toFixed(0)} s, ${(process.resourceUsage().maxRSS / 1024) | 0} MB`);
process.exit(failures.length ? 1 : 0);
