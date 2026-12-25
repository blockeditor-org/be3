// Leafs through the booklet, page by page and floor by floor.
export default async (page, ok) => {
    await page.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {}; toggleMap(); });
    const seen = await page.evaluate(async () => {
        // The browser frees what a canvas used only between tasks, as it would between frames.
        const rest = () => new Promise((done) => setTimeout(done));
        const all = new Set(), c = Object.assign(document.createElement("canvas"), { width: 200, height: 108 }), x = c.getContext("2d", { willReadFrequently: true });
        for (let i = 0; i < pages().length; i++) { booklet.own = true; booklet.page = i; const d = pages()[i]; for (const f of d?.T ? floorsOf(d.p) : [0]) { booklet.floor = f; drawMap(); x.drawImage(booklet.base, 0, 0, 200, 108); let h = 0n; for (const v of new Uint32Array(x.getImageData(0, 0, 200, 108).data.buffer)) h = ((h ^ BigInt(v)) * 1099511628211n) & 0xffffffffffffffffn; all.add(h); await rest(); } }
        return { drawn: all.size, want: pages().reduce((s, d) => s + (d?.T ? floorsOf(d.p).length : 1), 0) };
    });
    ok("every page and floor has a picture of its own", seen.drawn === seen.want, `${seen.drawn} of ${seen.want}`);
    const opened = await page.evaluate(async () => { const o = []; for (const f of STREETS) { await new Promise((done) => setTimeout(done)); const n = (f ? UPS.find((u) => u.p === GIANT.p && u.f === f).nav : NAV[GIANT.p].filter((n) => !n.up))[0]; P.x = n.x; P.z = n.z; P.y = n.y + .9; booklet.own = false; drawMap(); o.push([f, pages()[booklet.page]?.f]); } return o; });
    ok("in Warren the booklet opens at the street one stands on", opened.every(([a, b]) => a === b), opened.join(" "));
};
