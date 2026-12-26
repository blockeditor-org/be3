// People who walk together are watched on their way: side by side, or one behind the other, never far apart or through each other.
camera = { position: new THREE.Vector3() }; P.sit = null; started = false; clk = 0;
const EVERY = 14, gaps = [], speed = []; let n = 0, trips = 0, beside2 = 0, out = 0; const all = [...PEOPLE], odd = [];
for (const d of DATES) {
  if (d.came.length < 2 || ++n % EVERY) continue; PEOPLE.splice(0, PEOPLE.length, ...d.came); const c0 = d.came[0], m = d.came[1], S = d.S[d.who.indexOf(c0)];
  for (const q of S) { if (!q.joint) continue; trips++; let was = null, tick = 0; for (let t = q.t0 + .2; t < q.t1 - .1; t += 1 / 30) {
    clk = mod(t); game.time += 1 / 30; lapse = 1; const l = legs(c0, q).find(l => t < l.t1); if (!l || l.k !== "out") { was = null; continue; } along(l, t, POS); const [X, Y, Z] = POS; camera.position.set(X, Y + 1.6, Z); let a = null, b = null; crowdStep(1 / 30, (c, h, x, y, z) => { if (c === c0) a = [x, y, z]; if (c === m) b = [x, y, z]; }, X, Y + 1.6, Z);
    if (a && b) { const e = Math.hypot(a[0] - b[0], a[2] - b[2]); out++; if (e < 9) gaps.push(e); if (m.abreast.k > .7) beside2++; } if (b && was) { const v = Math.hypot(b[0] - was[0], b[2] - was[2]) * 30; speed.push(v); if (v > 6) odd.push(`${d.kind} at ${(t / HOUR).toFixed(2)}: ${v.toFixed(0)} m/s`); } was = b; } }
}
PEOPLE.splice(0, PEOPLE.length, ...all); const at = (L, p) => L.sort((a, b) => a - b)[(L.length - 1) * p | 0]; gaps.sort((a, b) => a - b);
ok("they keep together", at(gaps, .5) > .4 && at(gaps, .5) < .9 && at(gaps, .99) < 2.2, `${trips} ways, half within ${at(gaps, .5).toFixed(2)} m, 99 % within ${at(gaps, .99).toFixed(2)} m`);
ok("they do not walk through each other", at(gaps, .02) > .25, at(gaps, .02).toFixed(2) + " m"); ok("where there is room they walk side by side", beside2 / out > .4, (beside2 / out * 100).toFixed(0) + " %"); ok("nobody hurries to keep up", at(speed, .9) < 2 && at(speed, .995) < 3.6, `${at(speed, .9).toFixed(1)}, ${at(speed, .995).toFixed(1)} m/s`); ok("nobody jumps", odd.length <= 4, `${odd.length} ${odd.slice(0, 3)}`);
