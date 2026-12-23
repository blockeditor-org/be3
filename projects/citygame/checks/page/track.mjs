// Keeps the train's way clear of everything that was built.
export default async (page, ok) => {
    const hits = await page.evaluate(() => {
        const hits = new Set(), seen = new Set();
        for (const L of HASH.values()) for (const b of L) {
            if (seen.has(b)) continue; seen.add(b); const w = worldBox(b); if (w[4] < 12.3 || w[1] > 15.2 || w[5] < -3.45 || w[2] > 3.45 || w[3] < -273 || w[0] > 273) continue; const F = b[6] || F_WORLD;
            search: for (let x = Math.max(w[0], -273); x <= Math.min(w[3], 273); x += .25) for (const s of [-1, 1]) for (let q = .4; q <= 3.4; q += .3) { const [X, Z] = toL(F, x, q * s); if (X > b[0] && X < b[3] && Z > b[2] && Z < b[5]) { const h = HOUSES.find(h => h.F === F), t = B.find(t => t.F === F); hits.add(h ? "house " + h.id : t ? t.name : b.slice(0, 6).map(v => +v.toFixed(1)).join(" ")); break search; } }
        }
        for (const h of HOUSES) if (h.y < 17 && h.y + h.n * h.fh + 3 > 11.5 && outline(h.fp, .4).some(c => Math.abs(c[1]) < 4.2 && Math.abs(c[0]) < 274)) hits.add("house " + h.id);
        for (const b of B) if (outline(footAt(b, 3), .4).some(c => Math.abs(c[1]) < 4.2 && Math.abs(c[0]) < 250)) hits.add(b.name);
        for (const u of UPS) if (u.h > 8 && u.h < 18 && outline(u.loop, .5).some(c => Math.abs(c[1]) < 4.2 && Math.abs(c[0]) < 274)) hits.add(u.name);
        return [...hits];
    });
    ok("nothing stands in the train's way", !hits.length, hits.slice(0, 8));
};
