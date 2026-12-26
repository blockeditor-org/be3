// Builds the city once, on this machine, and writes down how everything stands afterwards, so that the page only has to read it:
// world.bin (what there is and who does what when), shapes.bin (what is drawn) and world.js (how to put it together again).
//
//   node bake.mjs --game=DIR --tables=DIR --three=three.cjs --out=DIR
//
// The scripts run as in a page, one after the other in one global scope. V8's inspector then lists what they declare, and from
// those names everything is reached. What was there before the city was built is only named; of that, only what has changed is written.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { Session } from "node:inspector";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { runInThisContext } from "node:vm";
import { deflateRawSync, inflateRawSync } from "node:zlib";
import { LAYERS, STUBS } from "../checks/layers.mjs";
import { seenFromAfar } from "./afar.mjs";
import { packShapes, shapesOf } from "./shapes.mjs";
import { packWorld } from "./graph.mjs";

const flag = (name) => resolve(process.argv.find((a) => a.startsWith(`--${name}=`)).slice(name.length + 3));
const game = flag("game"), tables = flag("tables"), out = flag("out"), t0 = performance.now(), here = dirname(fileURLToPath(import.meta.url));
globalThis.THREE = createRequire(import.meta.url)(flag("three"));
globalThis.window = globalThis;
globalThis.addEventListener = () => {};
const paper = new Proxy({ measureText: () => ({ width: 0 }) }, { get: (o, k) => (k in o ? o[k] : () => {}), set: () => true });
globalThis.document = { createElement: () => ({ getContext: () => paper }), addEventListener() {} };

const said = (what) => console.log(`${((performance.now() - t0) / 1000).toFixed(1)} s: ${what}`);
const session = new Session();
session.connect();
const names = () => { let r; session.post("Runtime.globalLexicalScopeNames", (e, q) => { r = q.names; }); return r; };
const run = (text, filename) => runInThisContext(text, { filename });
run(STUBS, "stubs");
const stubs = new Set(names());
for (const name of Object.values(LAYERS).flat()) run(readFileSync(name.startsWith("tables/") ? `${tables}/${name.slice(7)}.js` : `${game}/${name}.js`, "utf8"), name);
run("camera = null", "stubs");
const roots = names().filter((n) => !stubs.has(n)).sort(); // V8 lists them in no order to rely on
const fresh = packWorld.before(roots, run);
const meshes = [];
globalThis.addMesh = (g, material = "main", loose = false) => { const m = new THREE.Mesh(g); m.userData = { material, loose }; meshes.push(m); return m; };
const from = process.argv.some((a) => a.startsWith("--check=")) && flag("check"); // read it back instead, and see whether the same comes out again
if (from) {
    const read = (name) => { const b = inflateRawSync(readFileSync(join(from, name))); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); };
    run(readFileSync(join(from, "world.js"), "utf8"), "world.js"); for (const name of ["patch", "unpack", "store"]) run(readFileSync(`${game}/page/${name}.js`, "utf8"), name);
    globalThis.stored = { world: read("world.bin"), shapes: read("shapes.bin") }; said("read");
    run("stored.parts = unpackShapes(stored.shapes)", "check"); said("shapes unpacked"); run("stored.meshes = meshesOf(stored.parts, addMesh); openWorld(stored.world, i => stored.meshes.mesh[i], i => stored.meshes.geo[i]); PLANS.clear(); HOME.U = null;", "check");
} else run(readFileSync(join(here, "settle.js"), "utf8"), "settle");
said("the city stands");
const more = run("[game.TR.geo, game.TR.glass]").filter(Boolean), afar = from && !process.argv.includes("--afar") ? stored.parts.afar : await seenFromAfar(run, meshes, shapesOf(meshes, more)); said("what is seen from afar");
const shapes = packShapes(meshes, more, afar);
const { data, script, report } = packWorld.after(fresh, roots, run, shapes);
if (from && !process.argv.includes("--afar")) {
    let bad = 0;
    for (const [name, now] of [["world.bin", data], ["shapes.bin", shapes.data], ["world.js", Buffer.from(script)]]) { const was = name.endsWith(".js") ? Buffer.from(readFileSync(join(from, name), "utf8").replace(/\n    bytes: .*/, "")) : inflateRawSync(readFileSync(join(from, name))), same = Buffer.compare(was, now) === 0; if (!same) { bad++; let i = 0; while (was[i] === now[i]) i++; said(`${name} differs from byte ${i} of ${was.length}, ${now.length}: ${was.subarray(i - 60, i + 60).toString().replace(/[^ -~]/g, "·")} | ${now.subarray(i - 60, i + 60).toString().replace(/[^ -~]/g, "·")}`); } }
    said(bad ? `FAIL: ${bad} came out differently` : "read back and written again, all is the same"); process.exit(bad ? 1 : 0);
}
mkdirSync(out, { recursive: true });
const sizes = [], write = (name, bytes) => { const z = deflateRawSync(bytes, { level: 9 }); sizes.push(z.length); writeFileSync(join(out, name), z); said(`${name}: ${(bytes.length / 1048576).toFixed(1)} MB, packed ${(z.length / 1048576).toFixed(2)} MB`); };
write("world.bin", data);
write("shapes.bin", shapes.data);
writeFileSync(join(out, "world.js"), script.replace("const WORLD = {", () => `const WORLD = {\n    bytes: [${sizes}],`));
said(`world.js: ${(script.length / 1024).toFixed(0)} KB`);
if (process.argv.includes("--report")) console.log(report);
process.exit(0);
