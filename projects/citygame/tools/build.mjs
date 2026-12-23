// Puts the game together: copies a directory of its scripts to another and adds the two tables they cannot do without
// simulating days, busy.js and flow.js.
//
//   node build.mjs --game=DIR --three=three.cjs --world=world.mjs --out=DIR
//
// Lifts and shops follow what people did the day before, people follow lifts and shops, and so the tables never come to rest:
// from the third day on, one is as good as the next.
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DAYS = 3;
const flag = (name) => resolve(process.argv.find((a) => a.startsWith(`--${name}=`)).slice(name.length + 3));
const out = flag("out");
mkdirSync(out, { recursive: true });
cpSync(flag("game"), out, { recursive: true, dereference: true });
const day = join(dirname(fileURLToPath(import.meta.url)), "day.js");
for (let i = 0; i < DAYS; i++) {
    const { status } = spawnSync(process.execPath, [flag("world"), `--game=${out}`, `--three=${flag("three")}`, day], { stdio: ["ignore", "ignore", "inherit"] });
    if (status !== 0) process.exit(status || 1);
}
