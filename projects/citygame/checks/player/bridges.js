// Over every skybridge, and through every roofed alley both ways: every third of them, from `part` on.
const bad = [];
let n = 0, all = 0; const mine = () => all++ % 3 === +values.part;
const W = mkFrame(0, 0, 0), out = (A, k) => [A.x - Math.sin(A.n) * k, A.z - Math.cos(A.n) * k];
for (const q of BRIDGES) { if (!mine()) continue; n++; const [x, z] = out(q.A, .9); H.put(x, q.A.f * FH, z); const over = H.go(W, ...q.a, 200, .2) && H.go(W, ...q.b, 900, .2) && H.go(W, ...out(q.Z, .9), 200, .2); if (!over || Math.abs(P.y - q.Z.f * FH) > .35) bad.push([q.style, q.n, q.Z.b.name, q.Z.f]); }
for (const c of PASS) for (const L of [c.S, [...c.S].reverse()]) { if (!mine()) continue; n++; const mid = q => { const k = (q.r - q.l) / 2; return [q.x + c.uz * k, q.z - c.ux * k]; }, [x, z] = mid(L[0]); H.put(x, c.y, z, 5); if (!L.slice(1).every(q => H.go(W, ...mid(q), 90, .35))) bad.push([c.name]); }
ok("every bridge and alley can be walked", all > 100 && n > 33 && !bad.length, `${n} of ${all} ways ${JSON.stringify(bad.slice(0, 8))}`);
