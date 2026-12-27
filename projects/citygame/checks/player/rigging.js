// The hanging quarters: nobody falls off it. From every edge of every deck, landing, the bridge and the café a player walks outwards
// for a while, straight and slantwise, and is still on something that belongs to the quarter afterwards. Whoever gets over a railing
// all the same is brought back before they reach the bottom of the bubble.
const Q = values.place === "weirs" ? WEIR : RIG, F = Q.site.F, half = +(values.part ?? 0), fell = []; let tries = 0;
const push = (u, z, y, a) => {
    tries++; H.in(F, u, z, y, 4); const [x, w] = toW(F, u + Math.sin(a) * 9, z + Math.cos(a) * 9); P.yaw = Math.atan2(-(x - P.x), -(w - P.z)); H.keys({ KeyW: 1 }); let low = P.y;
    for (let i = 0; i < 100; i++) { const before = P.y; frame(1 / 60); if (P.vy < -5) { fell.push([u, z, y, a].map((v) => +v.toFixed(1))); break; } low = Math.min(before, P.y); }
    H.keys({});
};
const edges = [...Q.floors.map((q) => [...q.slice(0, 4), Q.Y[q[4]]]), ...Q.landings, ...Q.bridge ? [[Q.bridge.x - 0.9, Q.bridge.z0, Q.bridge.x + 0.9, Q.bridge.z1, null]] : []]; let n = 0;
for (const [x0, z0, x1, z1, y] of edges) {
    const at = (u, z, a) => { if (n++ % 2 !== half) return; for (const d of [-0.6, 0.6]) push(u, z, y ?? rigSag(z), a + d); };
    for (let u = x0 + 0.5; u < x1 - 0.3; u += 1.6) { at(u, z0 + 0.6, Math.PI); at(u, z1 - 0.6, 0); }
    for (let z = z0 + 0.5; z < z1 - 0.3; z += 1.6) { at(x0 + 0.6, z, -Math.PI / 2); at(x1 - 0.6, z, Math.PI / 2); }
}
if (Q.cafe) for (let i = half; i < 24; i += 2) { const a = (i / 12) * Math.PI, c = Q.cafe; push(c.x + Math.sin(a) * (c.r - 0.9), c.z + Math.cos(a) * (c.r - 0.9), Q.Y[3], a); }
ok("nobody falls off a deck of " + Q.site.name, tries > 150 && !fell.length, `${tries} walks towards the edge, ${fell.length} falls ${JSON.stringify(fell.slice(0, 12))}`);
Q === RIG ? H.in(F, 45, -10, -30, 0) : H.in(F, 17, 0, -36, 0); for (let i = 0; i < 300 && !game.saving; i++) frame(1 / 60);
ok("and whoever does is fetched back before they reach the bottom of the air", game.saving && P.y > -56, `at ${P.y.toFixed(1)} m`);
