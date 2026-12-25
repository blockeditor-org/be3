// Leafs through the booklet, page by page and floor by floor, and holds the plans of Warren against the ways people walk there.
export default async (page, ok) => {
    await page.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {}; toggleMap(); });
    const seen = await page.evaluate(() => {
        const all = new Set();
        for (let i = 0; i < pages().length; i++) { booklet.own = true; booklet.page = i; booklet.floor = 0; const d = pages()[i], L = d?.T ? floorsOf(d.p) : [0]; for (const f of L) { booklet.floor = f; drawMap(); all.add(booklet.base.toDataURL("image/jpeg", .5)); } }
        return { drawn: all.size, want: pages().reduce((s, d) => s + (d?.T ? floorsOf(d.p).length : 1), 0) };
    });
    ok("every page and floor has a picture of its own", seen.drawn === seen.want, `${seen.drawn} of ${seen.want}`);
    const opened = await page.evaluate(() => STREETS.map((f) => { const n = (f ? UPS.find((u) => u.p === GIANT.p && u.f === f).nav : NAV[GIANT.p].filter((n) => !n.up))[0]; P.x = n.x; P.z = n.z; P.y = n.y + .9; booklet.own = false; drawMap(); return [f, pages()[booklet.page]?.f]; }));
    ok("in Warren the booklet opens at the street one stands on", opened.every(([a, b]) => a === b), opened.join(" "));
    const lanes = await page.evaluate(() => STREETS.map((f) => {
        const c = Object.assign(document.createElement("canvas"), { width: 1130, height: 860 }), x = c.getContext("2d"), v = levelSheet(x, f, [0, 0, 1130, 860]); v.world(() => paintLevel(x, f)); const at2 = x.getImageData(0, 0, 1130, 860).data, N = f ? UPS.filter((u) => u.p === GIANT.p && u.f === f).flatMap((u) => u.nav) : NAV[GIANT.p].filter((n) => !n.up); let bad = 0, n = 0;
        for (const q of N) { const [X, Y] = v.at(q.x, q.z).map(Math.round), i = (Y * 1130 + X) * 4; n++; if (Math.min(at2[i], at2[i + 1], at2[i + 2]) < 170 && !crag().wells.some((w) => Math.abs((w[3] + w[5]) / 2 * M - q.x) < 6 && Math.abs((w[4] + w[6]) / 2 * M - q.z) < 6)) bad++; }
        return [f, n, bad];
    }));
    const doors = await page.evaluate(() => PS.map((p) => {
        const s = 4, W = 880, c = Object.assign(document.createElement("canvas"), { width: W, height: W }), x = c.getContext("2d"), cx = PLAT[p].cx; let n = 0, bad = 0;
        for (const f of floorsOf(p)) for (const b of B) { const g = shown(b, f); if (b.p !== p || !openAt(b, g) || !openings(b, g).length) continue; x.setTransform(1, 0, 0, 1, 0, 0); x.fillStyle = "#fff"; x.fillRect(0, 0, W, W); x.setTransform(s, 0, 0, s, W / 2 - cx * s, W / 2); paintTower(x, b, f); for (const d of openings(b, g)) { const o = d.join && b.grp?.find((q) => q.name === d.to); if (d.to === "Terrace" || o && !openAt(o, g)) continue; const [X, Z] = toW(b.F, d.x - Math.sin(d.a) * .3, d.z - Math.cos(d.a) * .3), q = x.getImageData(Math.round((X - cx) * s + W / 2), Math.round(Z * s + W / 2), 1, 1).data; n++; if (Math.min(q[0], q[1], q[2]) < 200) bad++; } }
        return [PLAT[p].name, n, bad];
    }));
    ok("every door to an open floor is a gap in its wall", doors.every(([, n, bad]) => n > 50 && !bad), doors.map(([p, n, bad]) => `${p}: ${bad} of ${n} shut`).join(", "));
    ok("every way people walk in Warren is a lane on its plan", lanes.every(([, n, bad]) => n > 20 && !bad), lanes.map(([f, n, bad]) => `${f}: ${bad} of ${n} missing`).join(", "));
};
