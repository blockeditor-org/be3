// Leafs through the booklet, page by page and floor by floor.
export default async (page, ok) => {
    await page.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {}; toggleMap(); });
    const seen = await page.evaluate(async () => {
        // The browser frees what a canvas used only between tasks, as it would between frames.
        const rest = () => new Promise((done) => setTimeout(done));
        // One that is kept in memory: Chrome 153 takes over a second to read a canvas of this size back from the graphics process.
        booklet.base = Object.assign(document.createElement("canvas"), { width: 3200, height: 1720 });
        booklet.base.getContext("2d", { willReadFrequently: true });
        booklet.key = "";
        disp.map.x = Object.assign(document.createElement("canvas"), { width: 3200, height: 1720 }).getContext("2d", { willReadFrequently: true });
        const all = new Set(), c = Object.assign(document.createElement("canvas"), { width: 200, height: 108 }), x = c.getContext("2d", { willReadFrequently: true });
        for (let i = 0; i < pages().length; i++) { booklet.own = true; booklet.tower = null; booklet.page = i; const d = pages()[i]; for (const f of d?.T ? floorsOf(d.p) : [0]) { booklet.floor = f; drawMap(); x.drawImage(booklet.base, 0, 0, 200, 108); let h = 0n; for (const v of new Uint32Array(x.getImageData(0, 0, 200, 108).data.buffer)) h = ((h ^ BigInt(v)) * 1099511628211n) & 0xffffffffffffffffn; all.add(h); await rest(); } }
        return { drawn: all.size, want: pages().reduce((s, d) => s + (d?.T ? floorsOf(d.p).length : 1), 0) };
    });
    ok("every page and floor has a picture of its own", seen.drawn === seen.want, `${seen.drawn} of ${seen.want}`);
    const opened = await page.evaluate(async () => { const o = []; for (const f of STREETS) { await new Promise((done) => setTimeout(done)); const n = (f ? UPS.find((u) => u.p === GIANT.p && u.f === f).nav : NAV[GIANT.p].filter((n) => !n.up))[0]; P.x = n.x; P.z = n.z; P.y = n.y + .9; booklet.own = false; drawMap(); o.push([f, pages()[booklet.page]?.f]); } return o; });
    const inside = await page.evaluate(async () => {
        const wrong = [], kinds = new Set();
        let n = 0;
        for (const b of B) for (let f = b.lo; f <= b.hi; f++) {
            const k = floorType(b, f).join() + (openAt(b, f) ? 1 : 0), far = !openAt(b, f) && n % 29 === 0;
            n++;
            if (kinds.has(k) && !far) continue;
            kinds.add(k);
            [P.x, P.z] = toW(b.F, LX, 0);
            Object.assign(P, { y: f * FH + 0.05, in: b, house: null, train: null });
            booklet.own = false;
            drawMap();
            const v = booklet.view[0], shows = v.b ? v.b === b && v.f === f : openAt(b, f) && v.f === (v.p === GIANT.p || f !== b.g ? f : 0);
            if (!shows || !v.inside(P.x, P.z)) wrong.push(`${adr(b)} ${f}`);
            await new Promise((done) => setTimeout(done));
        }
        P.in = null;
        return { n: kinds.size, wrong };
    });
    ok("whoever is in a tower sees the floor they are on", inside.n > 30 && !inside.wrong.length, `${inside.n} kinds of floor, wrong for ${inside.wrong.slice(0, 8).join(", ")}`);
    ok("in Warren the booklet opens at the street one stands on", opened.every(([a, b]) => a === b), opened.join(" "));
};
