// Checks of the game itself, in Chromium: serves it, waits until the city stands and runs one check.
//
//   node page.mjs --game=DIR --three=three.min.js CHECK.js [KEY=VALUE...]
//
// A check exports a function that is given the page, `ok(what, passed, seen)` and the values. BE3_CHROME
// names another Chromium than Playwright's own.
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { basename, extname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const flag = (name) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const rest = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const game = resolve(flag("game"));
const values = Object.fromEntries(rest.slice(1).map((a) => a.split("=")));
const label = basename(rest[0], ".js") + (rest.length > 1 ? ` ${rest.slice(1).join(" ")}` : "");
const { chromium } = createRequire(import.meta.url)("playwright");
const server = createServer((request, response) => {
    const path = join(game, request.url === "/" ? "index.html" : new URL(request.url, "http://x").pathname);
    if (!existsSync(path)) return response.writeHead(404).end();
    response.writeHead(200, { "content-type": extname(path) === ".js" ? "text/javascript" : "text/html" }).end(readFileSync(path));
}).listen(0, "127.0.0.1");

let failed = 0;
const ok = (what, passed, seen) => {
    console.log(`${passed ? "  ok  " : " FAIL "} ${label}: ${what}${seen === undefined ? "" : `  [${typeof seen === "string" ? seen : JSON.stringify(seen)}]`}`);
    if (!passed) failed++;
};
const check = await import(pathToFileURL(resolve(rest[0])).href);
const temporary = mkdtempSync("/tmp/city-");
const browser = await chromium.launch({
    ...(process.env.BE3_CHROME ? { executablePath: process.env.BE3_CHROME } : {}),
    args: ["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--js-flags=--expose-gc --max-old-space-size=2200", "--enable-precise-memory-info", ...(check.flags ?? [])],
    env: { ...process.env, TMPDIR: temporary },
});
const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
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
if (check.draws) { await page.setViewportSize({ width: check.draws[0], height: check.draws[1] }); await page.addInitScript(() => { window.GI_PASSES = 1; const ask = window.matchMedia.bind(window); window.matchMedia = (q) => (q === "(pointer:coarse)" ? { matches: true } : ask(q)); }); } // as on a phone: that is much less to draw
else await page.addInitScript(() => {
    window.GI_PASSES = 0;
    for (const k of ["drawElements", "drawArrays", "drawElementsInstanced", "drawArraysInstanced", "bufferData", "bufferSubData"]) WebGL2RenderingContext.prototype[k] = () => {};
    const ext = WebGL2RenderingContext.prototype.getExtension;
    WebGL2RenderingContext.prototype.getExtension = function (n) { const e = ext.call(this, n); if (n === "WEBGL_multi_draw" && e) for (const k in e) if (typeof e[k] === "function") e[k] = () => {}; return e; };
});
const started = performance.now();
try {
    await page.goto(`http://127.0.0.1:${server.address().port}/`, { timeout: 120000 });
    await page.waitForFunction(() => !document.querySelector("#go").disabled, null, { timeout: 120000 });
    console.log(`city built in ${((performance.now() - started) / 1000).toFixed(1)} s`);
    await check.default(page, ok, values);
} catch (e) {
    ok("the check ran to its end", false, e.stack.slice(0, 900));
}
await browser.close();
server.close();
rmSync(temporary, { recursive: true, force: true });
console.log(`${failed ? `${failed} failed` : "all passed"} in ${((performance.now() - started) / 1000).toFixed(0)} s`);
process.exit(failed ? 1 : 0);
