// Runs the checks on this machine, a few at a time, and says which failed.
//
//   node projects/citygame/checks/run.mjs [WORD...] [--quick] --three=DIR
//
// WORDs pick the checks whose names contain one of them; without any, all run.
// --quick runs the first part of those that have parts. DIR holds three's
// three.cjs and three.min.js (npm's three/build). The game is put together first (tools/build.mjs), which takes a while:
// --game=DIR names one that already is. ./scripts/verify runs the same checks on the build server.
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const three = process.argv.find((a) => a.startsWith("--three="))?.slice(8);
if (!three) throw new Error("--three=DIR names the directory of three.cjs and three.min.js");
const made = process.argv.find((a) => a.startsWith("--game="))?.slice(7);
const game = made || mkdtempSync(join(tmpdir(), "city-"));
if (!made && spawnSync(process.execPath, [join(here, "../tools/build.mjs"), `--game=${join(here, "../game")}`, `--three=${join(three, "three.cjs")}`, `--world=${join(here, "world.mjs")}`, `--out=${game}`], { stdio: "inherit" }).status !== 0) process.exit(1);
const words = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const all = JSON.parse(readFileSync(join(here, "../checks.json"), "utf8")).filter((c) => !words.length || words.some((w) => c.name.includes(w))).filter((c) => !process.argv.includes("--quick") || !c.args || c.name.endsWith("-0"));
const queue = [...all];
const failed = [];
const started = performance.now();
const one = (c) =>
    new Promise((done) => {
        const page = c.file.startsWith("page/");
        const child = spawn(process.execPath, [join(here, page ? "page.mjs" : "world.mjs"), `--game=${game}`, `--three=${join(three, page ? "three.min.js" : "three.cjs")}`, join(here, c.file), ...(c.args || [])]);
        let said = "";
        child.stdout.on("data", (d) => (said += d));
        child.stderr.on("data", (d) => (said += d));
        const begun = performance.now();
        child.on("close", (code) => {
            const bad = code !== 0;
            if (bad) failed.push(c.name);
            const seconds = ((performance.now() - begun) / 1000).toFixed(0);
            console.log(`${bad ? "FAIL" : "ok  "} ${c.name}, ${seconds} s${bad ? `\n${said}` : ""}`);
            done();
        });
    });
const worker = async () => {
    while (queue.length) await one(queue.shift());
};
// Each builds the whole city: one per core but one, and no more than memory is good for.
await Promise.all(Array.from({ length: Math.max(1, Math.min(8, availableParallelism() - 1)) }, worker));
if (!made) rmSync(game, { recursive: true, force: true });
console.log(`${failed.length ? `failed: ${failed.join(", ")}` : `all ${all.length} passed`}, ${((performance.now() - started) / 1000).toFixed(0)} s`);
process.exit(failed.length ? 1 : 0);
