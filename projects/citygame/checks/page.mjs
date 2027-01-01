// Checks of the game itself, in Chromium: serves it and, for one check after another, opens it in a browser of its own,
// waits until the city stands and runs the check.
//
//   node page.mjs --game=DIR --three=three.min.js --check=NAME:FILE[:KEY=VALUE...]... [NAME]
//
// A check exports a function that is given the page, `ok(what, passed, seen)` and the values. With a NAME, only the checks
// whose names contain it run. It says what became of each as libtest does, which is what gives each its own time limit
// (projects/monorepo/buck/node/defs.bzl), and sets none itself. BE3_CHROME names another Chromium than Playwright's own.
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const flag = (name) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const wanted = process.argv.slice(2).find((a) => !a.startsWith("--")) || "";
const checks = process.argv.filter((a) => a.startsWith("--check=")).map((a) => a.slice(8).split(":")).map(([name, file, ...values]) => ({ name: `citygame::${name}`, file, values })).filter((c) => c.name.includes(wanted));
const game = resolve(flag("game"));
const { chromium } = createRequire(import.meta.url)("playwright");
const server = createServer((request, response) => {
    const path = join(game, request.url === "/" ? "index.html" : new URL(request.url, "http://x").pathname);
    if (!existsSync(path)) return response.writeHead(404).end();
    response.writeHead(200, { "content-type": extname(path) === ".js" ? "text/javascript" : "text/html" }).end(readFileSync(path));
}).listen(0, "127.0.0.1");

/** Opens the game in a browser of its own, runs the check in it and says how many of its claims failed. */
async function run({ file, values }) {
    let failed = 0;
    const ok = (what, passed, seen) => {
        console.log(`${passed ? "  ok  " : " FAIL "} ${what}${seen === undefined ? "" : `  [${typeof seen === "string" ? seen : JSON.stringify(seen)}]`}`);
        if (!passed) failed++;
    };
    const temporary = mkdtempSync("/tmp/city-");
    const browser = await chromium.launch({
        ...(process.env.BE3_CHROME ? { executablePath: process.env.BE3_CHROME } : {}),
        args: ["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--js-flags=--expose-gc --max-old-space-size=2200", "--enable-precise-memory-info"],
        env: { ...process.env, TMPDIR: temporary },
    });
    const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
    page.setDefaultTimeout(0);
    page.on("pageerror", (e) => ok("no script errors", false, e.stack.slice(0, 600)));
    // The game catches what fails in a step of a frame and says so here; menu.mjs breaks one on purpose.
    page.on("console", (m) => m.type() === "error" && /TypeError|ReferenceError|failed to build|citygame: .* failed/.test(m.text()) && !m.text().includes("broken on purpose") && ok("no script errors", false, m.text().slice(0, 600)));
    await page.route("**/*", (route) => {
        const url = route.request().url();
        if (url.endsWith("/three.min.js")) return route.fulfill({ path: resolve(flag("three")), contentType: "text/javascript" });
        return url.startsWith("http://127.0.0.1") ? route.continue() : route.abort();
    });
    // Drawing the city without a graphics card takes most of a machine, so nothing is drawn, no light baked, and the meshes are kept from
    // the graphics process, which would hold gigabytes of copies. Only a check that looks at the picture says so, and how large it is: `export const draws = [width, height]`.
    const check = await import(pathToFileURL(resolve(file)).href);
    if (check.draws) { await page.setViewportSize({ width: check.draws[0], height: check.draws[1] }); await page.addInitScript(() => { window.GI_PASSES = 1; const ask = window.matchMedia.bind(window); window.matchMedia = (q) => (q === "(pointer:coarse)" ? { matches: true } : ask(q)); }); } // as on a phone: that is much less to draw
    else await page.addInitScript(() => {
        window.GI_PASSES = 0;
        for (const k of ["drawElements", "drawArrays", "drawElementsInstanced", "drawArraysInstanced", "bufferData", "bufferSubData"]) WebGL2RenderingContext.prototype[k] = () => {};
        const ext = WebGL2RenderingContext.prototype.getExtension;
        WebGL2RenderingContext.prototype.getExtension = function (n) { const e = ext.call(this, n); if (n === "WEBGL_multi_draw" && e) for (const k in e) if (typeof e[k] === "function") e[k] = () => {}; return e; };
    });
    const started = performance.now();
    try {
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        await page.waitForFunction(() => !document.querySelector("#go").disabled);
        console.log(`city built in ${((performance.now() - started) / 1000).toFixed(1)} s`);
        await check.default(page, ok, Object.fromEntries(values.map((a) => a.split("="))));
    } catch (e) {
        ok("the check ran to its end", false, e.stack.slice(0, 900));
    }
    await browser.close();
    rmSync(temporary, { recursive: true, force: true });
    console.log(`${failed ? `${failed} failed` : "all passed"} in ${((performance.now() - started) / 1000).toFixed(0)} s`);
    return failed;
}

const failures = [];
console.log(`running ${checks.length} tests`);
for (const check of checks) {
    console.log(`test ${check.name} ... `);
    const failed = await run(check);
    console.log(failed ? "FAILED" : "ok");
    if (failed) failures.push(check.name);
}
server.close();
console.log(failures.length ? `failed: ${failures.join(", ")}` : "all passed");
process.exit(failures.length ? 1 : 0);
