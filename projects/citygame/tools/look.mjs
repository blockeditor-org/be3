// Pictures of the game, for whoever works on it without a screen.
//
//   node look.mjs --game=DIR --three=three.min.js --out=DIR NAME::CODE...
//
// Each NAME::CODE runs CODE in the page and writes NAME.png. The code has the game's own names, and
//   lookFrom(x, y, z, tx, ty, tz)       stand at one place and look at another, in the world
//   lookIn(TOWER, [x, y, z], [x, y, z]) the same within a tower, by its name; y from its ground floor
//   hour(h)                            the time of day (13 to begin with)
// --game is a built game or, to skip the build, a directory that links to game/'s layers, its page/index.html and
// some built tables. --light traces the bounced light too, which takes minutes without a graphics card; without it the shade
// is lit evenly from all sides.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, resolve } from "node:path";

const flag = (name) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const views = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const [game, out] = [resolve(flag("game")), resolve(flag("out"))];
mkdirSync(out, { recursive: true });
const { chromium } = createRequire(import.meta.url)("playwright");
const server = createServer((request, response) => {
    const path = join(game, request.url === "/" ? "index.html" : new URL(request.url, "http://x").pathname);
    if (!existsSync(path)) return response.writeHead(404).end();
    response.writeHead(200, { "content-type": extname(path) === ".js" ? "text/javascript" : "text/html" }).end(readFileSync(path));
}).listen(0, "127.0.0.1");
const browser = await chromium.launch({ args: ["--no-sandbox", "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
page.on("pageerror", (e) => console.log("error:", e.stack.slice(0, 600)));
page.on("console", (m) => m.type() === "error" && console.log("error:", m.text().slice(0, 1200)));
await page.route("**/*", (route) => {
    const url = route.request().url();
    if (url.endsWith("/three.min.js")) return route.fulfill({ path: resolve(flag("three")), contentType: "text/javascript" });
    return url.startsWith("http://127.0.0.1") ? route.continue() : route.abort();
});
if (!process.argv.includes("--light")) await page.addInitScript(() => (window.GI_PASSES = 0));
await page.goto(`http://127.0.0.1:${server.address().port}/`);
await page.waitForFunction(() => !document.querySelector("#go").disabled, null, { timeout: 240000 });
await page.evaluate(() => {
    const draw = post.render;
    window.requestAnimationFrame = () => 0;
    started = true;
    document.querySelector("#title").style.display = "none";
    document.querySelector("#grab").style.opacity = 0;
    document.body.classList.add("on");
    window.hour = (h) => { clk = h * HOUR; U.uDay.value = dayT = DAYLIGHT(h); };
    window.lookFrom = (x, y, z, tx, ty, tz) => {
        game.free = true;
        started = false;
        Object.assign(P, { x, y, z });
        camera.position.set(x, y, z);
        camera.lookAt(tx, ty, tz);
    };
    window.lookIn = (name, from, to) => {
        const b = B.find((o) => o.name === name), at = ([x, y, z]) => { const [X, Z] = toW(b.F, x, z); return [X, b.g * FH + y, Z]; };
        lookFrom(...at(from), ...at(to));
    };
    // people, lights and what is near fall into place over a few frames, of which only the last is drawn
    window.settle = () => {
        post.render = () => {};
        for (let k = 0; k < 22; k++) frame(1 / 60);
        post.render = draw;
        shelfT.t = 0; // what was sent to the graphics card in frames nobody drew is lost
        shelfT.t = 0; // what lies on the shelves is sent only now and then, so send it with the frame that is drawn
        frame(1 / 60);
    };
    hour(13);
});
if (!process.argv.includes("--light"))
    await page.evaluate(() => {
        const even = (...c) => Object.assign(new THREE.DataTexture(new Float32Array(c), 1, 1, THREE.RGBAFormat, THREE.FloatType), { needsUpdate: true });
        U.uVA.value = even(0.09, 0.09, 0.09, 1);
        U.uWA.value = even(0, 0.5, 0, 0.3);
        U.uVB.value = even(0.02, 0.015, 0.01, 1);
        U.uWB.value = even(0, 0.5, 0, 0);
    });
for (const v of views) {
    const cut = v.indexOf("::"), name = v.slice(0, cut);
    const wrong = await page.evaluate((code) => { try { (0, eval)(code); settle(); return ""; } catch (e) { return e.stack; } }, v.slice(cut + 2));
    if (wrong) console.log(name, wrong);
    await page.screenshot({ path: join(out, `${name}.png`) });
}
await browser.close();
server.close();
