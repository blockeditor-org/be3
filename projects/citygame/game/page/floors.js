// The board beside the lift on every floor: a section through the tower. The floors with a way out are tall
// rows with a small plan, turned the way you look at it, and what every door leads to. The others are a line with a name.
const FW = 1280, FH2 = Math.round(FW * FLOORS.h / FLOORS.w), floorBoards = [];
let floorsT = -1;
/** One name on its colour; returns how wide it is. */
function pill(x, t, X, y, h, bg) { font(x, 700, h * .68); const s = h * .62, w = textW(x, t, s) + h * .5; x.fillStyle = bg; x.beginPath(); x.roundRect(X, y - h / 2, w, h, h * .22); x.fill(); x.fillStyle = '#fff'; x.textBaseline = 'middle'; textAt(x, t, X + h * .25, y + 2, '#fff', s); x.textBaseline = 'alphabetic'; return w; }
/** Plan of a floor in a square of side n: the lift and the stairs in the middle and a dot in its colour at every door. */
function floorPlan(x, b, f, out, X, Y, n, here) {
  const P = pts(b, Math.min(f, b.hi - 1)), R = Math.max(...P.map(q => Math.max(Math.abs(q[0]), Math.abs(q[1])))), s = n / 2 / (R + .6), at2 = (u, v) => [X + n / 2 - u * s, Y + n / 2 - v * s], poly = Q => { x.beginPath(); for (const q of Q) x.lineTo(...at2(...q)); x.closePath(); };
  // the same drawing as on the maps: open floor, private rooms, the lift, and walls between the doors
  const g = Math.min(f, b.hi - 1), t = floorType(b, g), open = openAt(b, g), k = b.dist; poly(P); x.fillStyle = tint(k.c, open ? here ? .92 : .86 : .45); x.fill(); x.lineJoin = 'miter';
  if (open && t[0] === 'priv' && LEVEL[t[1]] !== 'open') for (const u of units(b, g)) { const s9 = u.r ? -1 : 1, W = P.map(q => [s9 * q[0], s9 * q[1]]), add = (a, c, z) => { const Q = clipTo(W, a, c, z); if (Q.length < 3) return; poly(Q.map(q => [s9 * q[0], s9 * q[1]])); x.fillStyle = tint(k.c, .45); x.fill(); }; add(u.ends[0] ? -99 : u.xa, u.ends[1] ? 99 : u.xb, u.z0); if (u.back) add(u.back.xa, u.back.xb, u.back.z0); }
  const W9 = new Path2D(); addWalls(W9, P.map(q => at2(...q)), out.flatMap(e => e.doors).map(d => [...at2(d.x, d.z), Math.max(1.9 * s, n * .1)])); x.strokeStyle = PLANC.wall; x.lineWidth = 3; x.stroke(W9); poly([[-CW, 1.1], [coreEnd(b), 1.1], [coreEnd(b), 4.1], [-CW, 4.1]]); x.fillStyle = PLANC.wall; x.fill();
  for (const e of out) for (const d of e.doors) { const [u, v] = at2(d.x, d.z); x.fillStyle = exitBg(e); x.beginPath(); x.arc(u, v, Math.max(6, n * .062), 0, 7); x.fill(); } if (here) { const [u, v] = at2(LIFTX, 0); x.fillStyle = '#ffd05a'; x.strokeStyle = INK; x.lineWidth = 3; x.beginPath(); x.arc(u, v, n * .06, 0, 7); x.fill(); x.stroke(); }
}
const exitBg = e => e.T ? e.T.dist.c : e.to === 'Street' ? INK : e.to === 'Terrace' ? MAPC.soft : e.to === 'Trains' ? MAPC.station : MAPC.sky;
function drawFloors(D, b, now) {
  D.draw(b.id + ',' + now, x => {
    x.fillStyle = PAPER; x.fillRect(0, 0, FW, FH2); x.fillStyle = b.dist.c; x.fillRect(0, 0, FW, 92); symbol(x, b.dist.name, 60, 46, 32); x.fillStyle = '#fff'; font(x, 700, 62); x.fillText(adr(b), 112, 67); const w0 = x.measureText(adr(b)).width; fit(x, b.name, 500, 48, FW - w0 - 190); x.fillText(b.name, 148 + w0, 64);
    const L = []; for (const r of floorRows(b)) { if (r.out) L.push(r); else if (L[L.length - 1]?.run) L[L.length - 1].run.push(r); else L.push({ run: [r] }); } // plain floors in between stand side by side when there are many
    const count = L.reduce((n, r) => n + (r.run?.length || 0), 0), cols = count > 7 ? 2 : 1, lines = L.reduce((n, r) => n + (r.run ? Math.ceil(r.run.length / cols) : 0), 0), tall = L.filter(r => r.out), room = FH2 - 104, h0 = clamp((room - tall.length * 150) / Math.max(1, lines), 30, 50); let y = 98, g = 76;
    // a line for every way out: arrows, where it goes, and what is reached best through that very door
    for (const r of tall) r.E = r.out.flatMap(e => { const K = [...new Set(e.doors.map(d => d.k))], Q = K.map(k => ({ e, k: [k], C: e.to === 'Terrace' ? [] : beyondDoor(b, now, r.f, e.doors.filter(d => d.k === k), e.T) })), full = Q.filter(q => q.C.length), rest = Q.filter(q => !q.C.length).flatMap(q => q.k); if (!full.length) return [{ e, k: rest, C: [] }]; full[0].k.push(...rest); return full; });
    const X = 372, lay = (r, g) => { const k = g * .8, o = []; for (const q of r.E) { let u = X + Math.min(4, q.k.length) * k * .95 + 8; const l = [q, []], u0 = X + k * .95 + 8; o.push(l); font(x, 700, k * .68); const t = q.e.T ? adrS(q.e.T) : q.e.to; l[1].push([t, u, k, exitBg(q.e)]); u += textW(x, t, k * .62) + k * .5 + 10; for (const [t, c] of q.C) { font(x, 700, k * .85 * .68); const w = textW(x, t, k * .85 * .62) + k * .43; if (u + w > FW - (r.f === now && o.length === 1 ? 250 : 36) && u > u0) { o.push([null, []]); u = u0; } o[o.length - 1][1].push([t, u, k * .85, c.bg]); u += w + 6; } } return o; };
    // every row gets the height it needs, and what is left over is shared out
    const least = n => Math.max(84, n * g + 16), sum = () => tall.reduce((n, r) => n + least((r.Z = lay(r, g)).length), 0); while (sum() > room - lines * h0 && g > 24) g -= 2; const spare = clamp((room - lines * h0 - sum()) / tall.length, 0, 170);
    for (const r of L) {
      if (r.run) { const n = Math.ceil(r.run.length / cols); r.run.forEach((q, i) => { const X = (i / n | 0) * 620, Y = y + i % n * h0 + h0 * .75; if (now >= Math.min(q.f, q.to) && now <= Math.max(q.f, q.to)) { x.fillStyle = '#ffd05a'; x.beginPath(); x.roundRect(X + 24, Y - h0 * .74, 588, h0 * .98, 8); x.fill(); } font(x, 700, h0 * .72); x.fillStyle = MAPC.soft; x.textAlign = 'right'; x.fillText(q.f === q.to ? flo(q.f, b) : flo(q.f, b) + '–' + flo(q.to, b), X + 142, Y); x.textAlign = 'left'; x.fillStyle = q.open ? INK : MAPC.soft; fit(x, q.name, q.open ? 700 : 500, Math.round(h0 * .72), 440); x.fillText(q.name, X + 166, Y); }); y += n * h0; continue; }
      const here = r.f === now, no = flo(r.f, b);
      const h1 = least(r.Z.length) + spare, h = h1 - 8, m = y + 4, n = Math.min(h - 14, 176); x.fillStyle = here ? '#ffe39a' : '#e4ebe8'; x.beginPath(); x.roundRect(12, m, FW - 24, h, 14); x.fill(); x.fillStyle = r.f === b.g ? INK : MAPC.sky; x.beginPath(); x.roundRect(12, m, 144, h, 14); x.fill();
      x.textAlign = 'center'; x.fillStyle = '#fff'; const big = Math.min(110, h * .56); font(x, 700, big); x.fillText(no, 84, m + h * .5 + big * .18); fit(x, r.name, 500, Math.min(28, h * .22), 132); x.fillText(r.name, 84, m + h - 12); x.textAlign = 'left'; floorPlan(x, b, r.f, r.out, 170 + (176 - n) / 2, m + (h - n) / 2, n, here);
      r.Z.forEach(([q, C], i) => { const v = m + h / 2 + (i - (r.Z.length - 1) / 2) * g, k = g * .8; if (q) q.k.slice(0, 4).forEach((a, n) => arrowSym(x, a, X + k * .42 + n * k * .95, v, k * .38, INK)); for (const [t, u, s, bg] of C) pill(x, t, u, v, s, bg); });
      if (here) { font(x, 700, 30); const t = 'You are here', w = x.measureText(t).width + 26; x.fillStyle = INK; x.beginPath(); x.roundRect(FW - w - 24, m + 10, w, 42, 8); x.fill(); x.fillStyle = '#ffd05a'; x.fillText(t, FW - w - 11, m + 41); }
      y += h1;
    }
  });
}
/** A handful of boards moves along with the player to the lifts nearest by. */
function hangFloors() {
  if (floorsT > game.time && floorsT < game.time + 1) return; floorsT = game.time + .3; const L = []; for (const h of live.values()) if (h.b && h.f < h.b.hi && h.pl !== null) L.push([Math.hypot(camera.position.x - h.b.x, camera.position.z - h.b.z) + Math.abs(camera.position.y - h.f * FH - 1.6) * 4, h.b, h.f]);
  L.sort((a, b) => a[0] - b[0]); L.length = Math.min(L.length, 4); const free = floorBoards.filter(q => !L.some(l => l[1] === q.b && l[2] === q.f)); for (const q of free) q.m.visible = false;
  for (const [, b, f] of L) { let q = floorBoards.find(q => q.b === b && q.f === f); if (!q) { q = free.pop(); if (!q) { const D = new Display(FW, FH2, .85); q = { D, m: D.mesh(FLOORS.w, FLOORS.h) }; scene.add(q.m); floorBoards.push(q); } q.b = b; q.f = f; const [x, z] = toW(b.F, FLOORS.x, 1.005); q.m.position.set(x, f * FH + FLOORS.y, z); q.m.rotation.y = b.a + Math.PI; drawFloors(q.D, b, f); } q.m.visible = true; }
}
