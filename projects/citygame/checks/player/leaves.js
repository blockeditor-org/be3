// Every door in an outer wall stands there from wherever one looks at it: either the floor behind it draws it, or the one that
// stands in for it does. And the panel beside a lift hangs there for whoever can see it, not only for whoever stands at it.
clk = 13 * HOUR; game.eager = true; game.crowd = false; camera = new THREE.PerspectiveCamera(72, 1.6, 0.09, 2600); camera.rotation.order = "YXZ"; started = true;
const look = (x, y, z, n = 1) => { P.x = x; P.y = y; P.z = z; camera.position.set(x, y + 1.62, z); camera.updateMatrixWorld(); for (let i = 0; i < n; i++) { game.time += 1 / 60; stream(); } };
const shown = () => { const o = new Set(), M4 = doorMesh.instanceMatrix.array, S = STILL9.mesh.instanceMatrix.array, add = (A, n) => { for (let i = 0; i < n; i++) if (A[i * 16 + 5]) o.add(`${Math.round(A[i * 16 + 12] * 2)} ${Math.round(A[i * 16 + 13] * 4)} ${Math.round(A[i * 16 + 14] * 2)}`); }; add(M4, doorMesh.count); add(S, STILL9.mesh.count); return o; };
const seen = (o, d) => { const X = Math.round(d.x * 2), Y = Math.round(d.y * 4), Z = Math.round(d.z * 2); for (let a = -2; a < 3; a++) for (let b = -2; b < 3; b++) if (o.has(`${X + a} ${Y} ${Z + b}`)) return true; return false; };
const outer = [...placeOf.values()].flatMap((pl) => (pl.outer || []).map((q) => q.d)), hosts = [...placeOf.values()].filter((pl) => pl.outer?.length);
let most = 0, spots = 0, unbuilt = 0, least = 1e9; const gone = [], twice = [];
for (const b of B) for (const f of [b.g, Math.round((b.g + b.hi) / 2)]) {
    if ((b.id * 2 + (f > b.g)) % 9) continue;
    const [x, z] = toW(b.F, 2.8, 0); spots++; look(x, f * FH + 0.05, z, 9);
    for (let k = 0; k < 4; k++) { camera.rotation.set(0, k * HPI, 0); camera.updateMatrixWorld(); game.doorsLost = 0; doorsAndPeople(1 / 60); most = Math.max(most, doorMesh.count + game.doorsLost); }
    // what is wanted and never comes: floors for whose rooms there is no light left
    for (const q of B) if (Math.hypot(q.x - x, q.z - z) < q.rad + 35) for (let g = Math.max(q.lo, f - 8); g <= Math.min(q.hi, f + 8); g++) if (chunkDist(q, g) < 34 && !live.get(q.id * 64 + g + 16)?.mesh.visible) unbuilt++; least = Math.min(least, freeRooms.length);
    // every floor draws its own doors or none of them, whichever way one looks
    for (const pl of hosts) { const h = live.get(pl.b.id * 64 + pl.f + 16), own = !!h && h.mesh.visible, still = STILL9.L.find((q) => q.D === pl.outer); if (own === still.on) twice.push([pl.b.name, pl.f, own]); }
    let o = null; for (const y of [0.1, 3.2]) { camera.rotation.set(0, y, 0); camera.updateMatrixWorld(); doorsAndPeople(1 / 60); const s = shown(); o ? s.forEach((k) => o.add(k)) : o = s; } for (const d of outer) if (!seen(o, d)) gone.push([+d.x.toFixed(1), d.y, +d.z.toFixed(1), Math.round(Math.hypot(d.x - x, d.y - f * FH, d.z - z))]);
}
ok("every outside door is there from everywhere", spots > 20 && outer.length > 500 && !gone.length, `${outer.length} doors from ${spots} places, missing ${gone.length} ${JSON.stringify(gone.slice(0, 5))}`);
ok("no door is there twice", !twice.length, `${twice.length} ${JSON.stringify(twice.slice(0, 5))}`);
ok("there is room for all the doors that move", most < DOORS * 0.9, `${most} of ${DOORS}`);
ok("every floor near by gets furnished", !unbuilt, `${unbuilt} not, at least ${least} room lights free`);

// Walk away from a landing and to and fro in front of it: its panel stays while one can still read it.
let checked = 0; const dark = [];
for (const k of [...B.filter((b, i) => i % 6 === 0), ...CAGES]) {
    const f = k.cage ? k.lo : k.g, [x, y, z] = landingAt(k, f), clearTo = (q) => k.cage || inPoly(pts(k, f), ...toL(k.F, ...q));
    for (const q of [1, 2.5, 4, 6]) for (const u of [-0.5, 0, 0.5]) { const a = k.a + Math.PI + u, at2 = [x + Math.sin(a) * q, z + Math.cos(a) * q]; if (!clearTo(at2)) continue; checked++; look(at2[0], f * FH + 0.05, at2[1], 3); doorsAndPeople(0.2); if (![...LANDS.at.values()].some((l) => l.k === k && l.f === f && l.m.visible && l.says)) dark.push([k.name, f, q, u]); }
}
ok("the panel at the lift is lit as long as one can read it", checked > 100 && !dark.length, `${checked} places, dark ${dark.length} ${JSON.stringify(dark.slice(0, 5))}`);
