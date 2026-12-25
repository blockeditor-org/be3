// The maps of Warren. It is one building, and what one gets lost in there is not which tower but which of six streets one is on. So
// every street has a plan of its own, drawn from the bays it was carved in (game/city/crag.js): lanes, walls and doors exactly
// where they are. A cut through the whole building beside it says how high that street lies, and the first page has all six in a pile.
const PLANC = { lane: '#ffffff', wall: '#f8f4ea', rock: '#b9c1bf', rockline: '#a7b0ae', edge: '#7f8d8b', hall: '#f6e7c4', garden: '#cfe3bd', open: '#cddfe3', back: '#e9d2b4', stair: '#2c4a58', here: '#ffd05a' };
const HALLS = { village: 'Cottages', garden: 'Garden', market: 'Market', well: 'Hall' };
/** Rooms behind the walls of the lanes that somebody would look for; the rest is pumps, fans and brooms. */
const sought = n => !['pump', 'fan', 'waste', 'switch', 'clean', 'linen'].includes(n.kind);
const backsOn = f => BACKS.filter(n => n.f === f && sought(n)).sort((a, b) => a.name < b.name ? -1 : 1);
const streetAt = y => floorAt(GIANT.p, y);
const streetName = f => f ? WALKS[GIANT.p][LEVELS[GIANT.p].indexOf(f)] : 'Ground Street';
/** The blocks as they are on floor f: [tower, u0, v0, u1, v1, has a door to the street there?] */
const blocksOn = f => BLOCKS9[f] ??= crag().blocks.filter(q => q.hi > f && q.floors[f]).map(q => { const b = B.find(b => b.p === GIANT.p && b.name === PLAT[GIANT.p].names[q.id]); return [b, ...q.floors[f], (b.doors[f] || []).some(d => d.to === 'Street' || d.to.includes(' Street'))]; }), BLOCKS9 = [];
const bayRect = (x, [u0, v0, u1, v1], e = 0) => { x.beginPath(); x.rect((u0 - .5) * M + e, (v0 - .5) * M + e, (u1 - u0 + 1) * M - 2 * e, (v1 - v0 + 1) * M - 2 * e); };
/** One floor in metres, without a word on it. `ink` fades what is not the matter at hand. */
function paintLevel(x, f) {
  const { way, rock, own } = crag().floors[f], C = crag(), fill = (is, c, e = 0) => { x.fillStyle = c; for (const q of bayRects(is)) { bayRect(x, q, -e); x.fill(); } }, any = (u, v, i) => way[i] || rock[i] || own[i] >= 0 || inBooks(f, u, v) || f === 3 && /tunnel|station/.test(C.cave(u, v, f)?.[0]);
  fill(any, PLANC.edge, .45); fill(any, PLANC.wall, .06);
  { x.save(); x.beginPath(); for (const [u0, v0, u1, v1] of bayRects((u, v, i) => rock[i])) x.rect((u0 - .5) * M - .05, (v0 - .5) * M - .05, (u1 - u0 + 1) * M + .1, (v1 - v0 + 1) * M + .1); x.fillStyle = PLANC.rock; x.fill(); x.clip(); x.strokeStyle = PLANC.rockline; x.lineWidth = .3; x.beginPath(); for (let a = -160; a < 160; a += 1.7) { x.moveTo(a, -70); x.lineTo(a + 140, 70); } x.stroke(); x.restore(); }
  fill((u, v, i) => way[i] > 0, PLANC.lane, .03);
  for (const c of CAVES) if (HALLS[c[0]] && f >= c[1] && f < c[2]) fill((u, v, i) => C.cave(u, v, f) === c && (f > c[1] || way[i] > 0), f > c[1] ? PLANC.open : c[0] === 'garden' ? PLANC.garden : PLANC.hall, -.2);
  for (const n of BACKS) if (n.f === f) { x.fillStyle = sought(n) ? PLANC.back : '#cfd5d3'; for (const [u, v] of n.bays) { bayRect(x, [u, v, u, v], .02); x.fill(); } }
  if (f === 3) { x.fillStyle = MAPC.station; bayRect(x, [-CU - 9, 0, CU + 9, 0], -.4); x.fill(); const [, , , u0, v0, u1, v1] = CAVES.find(c => c[0] === 'station'); bayRect(x, [u0, v0, u1, v1], .3); x.fill(); x.fillStyle = PLANC.lane; for (const g of GATES[GIANT.p]) x.fillRect(g.x - 1.3, Math.sign(g.z) * ((v1 + .5) * M - 1.5), 2.6, Math.sign(g.z) * 1.8); }
  for (const [b, u0, v0, u1, v1, door] of blocksOn(f)) { x.fillStyle = door ? b.dist.c : mixHex(b.dist.c, MAPC.land, .5); bayRect(x, [u0, v0, u1, v1], .28); x.fill(); }
  if (f < BOOKROOM[2]) { x.fillStyle = SITES.find(s => s.p === GIANT.p)?.bg || '#2f4f45'; bayRect(x, BOOKROOM.slice(3), .28); x.fill(); x.fillStyle = PLANC.lane; for (const [u, v] of bookDoors(f)) { const [, , , a, b, c, d] = BOOKROOM, U = clamp(u, a, c), V = clamp(v, b, d), du = u - U, dv = v - V; x.fillRect((U + du * .5) * M - (du ? 1.2 : .9), (V + dv * .5) * M - (dv ? 1.2 : .9), du ? 2.4 : 1.8, dv ? 2.4 : 1.8); } }
  // where one gets in: a bite out of the block, as wide as the door
  x.fillStyle = PLANC.lane; for (const [b] of blocksOn(f)) for (const d of openings(b, f)) { if (d.join && !d.sky || !/Street/.test(d.to)) continue; const at4 = (u, w) => toW(b.F, d.x + Math.cos(d.a) * u + Math.sin(d.a) * w, d.z - Math.sin(d.a) * u + Math.cos(d.a) * w); x.beginPath(); for (const q of [[-1, .5], [1, .5], [1, -.5], [0, -1.7], [-1, -.5]]) x.lineTo(...at4(...q)); x.closePath(); x.fill(); }
  for (const w of C.wells) if (w[1] === f || w[2] === f) { bayRect(x, w.slice(3, 7), .15); x.fillStyle = '#dfe7e9'; x.fill(); x.strokeStyle = PLANC.stair; x.lineWidth = .34; const v = !(w.k & 1), a = v ? w[4] : w[3], n = 4 * M; for (let t = .45; t < n; t += 1.05) { const p = (a - .5) * M + t; x.beginPath(); if (v) { x.moveTo((w[3] - .5) * M + .35, p); x.lineTo((w[5] + .5) * M - .35, p); } else { x.moveTo(p, (w[4] - .5) * M + .35); x.lineTo(p, (w[6] + .5) * M - .35); } x.stroke(); } }
}
class LevelSheet extends Sheet {
  constructor(x, f, rect, cx, cz, s, yaw = 0) { super(x, GIANT.p, rect, cx, cz, s, yaw); this.f = f; }
  /** The size of a rectangle of bays on the paper, and its middle. */
  box([u0, v0, u1, v1]) { const [X, Y] = this.at((u0 + u1) / 2 * M, (v0 + v1) / 2 * M), w = (u1 - u0 + 1) * M * this.s, h = (v1 - v0 + 1) * M * this.s, t = Math.abs(this.n) > .7; return [X, Y, t ? h : w, t ? w : h]; }
  draw(o = {}) {
    const { x, f, s } = this, k9 = clamp(s / 7, .5, 1.5); x.save(); x.beginPath(); x.rect(...this.rect); x.clip(); this.world(() => paintLevel(x, f)); x.textAlign = 'center'; x.textBaseline = 'middle';
    const word = (t, X, Y, w, size, c, turn) => { x.save(); x.translate(X, Y); if (turn) x.rotate(-HPI); x.fillStyle = c; fit(x, t, 700, size, w); x.fillText(t, 0, 2); x.restore(); }, along = (q, t, size, c, pad = 14) => { const [X, Y, w, h] = this.box(q), turn = h > w * 1.25; word(t, X, Y, (turn ? h : w) - pad, size, c, turn); };
    if (f === 3) along((([u0, v0, u1, v1], X) => X === undefined ? [u0, v0, u1, v1] : X > 0 ? [u0, v0, -3, v1] : [3, v0, u1, v1])(CAVES.find(c => c[0] === 'station').slice(3), o.here), 'Station', o.wide ? 24 : 44 * k9, '#fff');
    for (const [b, u0, v0, u1, v1, door] of blocksOn(f)) {
      const [X, Y, w, h] = this.box([u0, v0, u1, v1]), t = floorType(b, f), use = !o.wide && door && t[0] === 'pub' && t[1] !== 'lobby' ? typeName(t) : '', n = o.wide ? 26 : Math.min(54 * k9, h * .55, w * .4), y = Y - (use ? n * .3 : 0), c = door ? '#fff' : '#ffffffd0'; if (o.wide) { word(String(b.no), X, Y, 99, n, c); continue; }
      symbol(x, b.dist.name, X - n * .5, y, n * .36, c); word(String(b.no), X + n * .42, y, 99, n, c); if (use && h > n * 1.7) word(use, X, y + n * .82, w - 14, 25 * k9, c);
    }
    if (o.wide) { x.restore(); x.textBaseline = 'alphabetic'; x.textAlign = 'left'; return; }
    if (f < BOOKROOM[2]) along(BOOKROOM.slice(3), 'Books', 24 * k9, '#fff', 8);
    for (const c of CAVES) if (HALLS[c[0]] && f >= c[1] && f < c[2]) along(c.slice(3), f > c[1] ? `open down to ${c[1]}` : HALLS[c[0]], 32 * k9, f > c[1] ? MAPC.soft : INK);
    backsOn(f).forEach((n, i) => { const U = n.bays.map(q => q[0]), V = n.bays.map(q => q[1]), [X, Y] = this.box([Math.min(...U), Math.min(...V), Math.max(...U), Math.max(...V)]), r = 14 * k9; x.fillStyle = '#7a4a1c'; x.beginPath(); x.arc(X, Y, r, 0, 7); x.fill(); word(String.fromCharCode(97 + i), X, Y, 99, 22 * k9, '#fff'); });
    for (const w of crag().wells) if (w[1] === f || w[2] === f) { const up = w[1] === f, t = up ? w[2] : w[1], [X, Y] = this.box(w.slice(3, 7)); floorBadge(x, X, Y, 17 * k9, up, t); }
    x.restore(); x.textBaseline = 'alphabetic'; x.textAlign = 'left';
  }
}
/** The whole of a street, as large as the paper allows. */
function levelSheet(x, f, rect, yaw = 0) { const t = Math.abs(Math.sin(yaw)) > .7, w = (CU * 2 + 2) * M, h = (CV * 2 + 1) * M; return new LevelSheet(x, f, rect, 0, 0, Math.min(rect[2] / (t ? h : w), rect[3] / (t ? w : h)), yaw); }
const cutFrame = ([X, Y, W, H]) => { const top = Math.max(...crag().blocks.map(b => b.hi)), low = -6, tag = 58, k = Math.min((W - tag * 2) / CW2, 9), h = H / (top - low); return { top, low, tag, k, h, y9: f => Y + H - (f - low) * h, U: u => X + W / 2 + u * k }; };
/** The yellow dot of somebody at x and height y on such a cut. */
function cutDot(x, rect, X, y) { const { y9, U } = cutFrame(rect); x.fillStyle = PLANC.here; x.strokeStyle = INK; x.lineWidth = 4; x.beginPath(); x.arc(U(X / M), y9(y / FH + .5), 10, 0, 7); x.fill(); x.stroke(); }
/** Warren from the side, cut open along its streets: the one at hand is yellow, and `at` is where on it somebody stands. */
function drawCut(x, [X, Y, W, H], here, at2 = null) {
  const { top, low, tag, k, h, y9, U } = cutFrame([X, Y, W, H]); x.save();
  for (let f = low; f < top; f++) { let was = null, from = 0; const F = crag().floors[Math.max(0, f)]; for (let u = -CU; u <= CU + 1; u++) { let c = null; if (u <= CU) for (let v = CV; v >= -CV && !c; v--) { const i = bayAt(u, v), o = F.own[i]; if (f < 0) { const q = crag().blocks.find(q => q.lo <= f && Math.abs(q.u - u) < 3 && Math.abs(q.v - v) < 3); if (q) c = '#c3ccca'; } else if (o >= 0) c = mixHex(blocksOn(f).find(q => q[0].name === PLAT[GIANT.p].names[o])[0].dist.c, MAPC.land, .45); else if (F.rock[i]) c = PLANC.rock; } if (c !== was) { if (was) { x.fillStyle = was; x.fillRect(U(from - .5), y9(f + 1), (u - from) * k + .4, h + .4); } was = c; from = u; } } }
  x.strokeStyle = MAPC.station; x.lineWidth = Math.max(4, h * .55); x.beginPath(); x.moveTo(X, y9(3.45)); x.lineTo(X + W, y9(3.45)); x.stroke();
  const L = STREETS.map(f => { const w = crag().floors[f].way; let a = CU, b = -CU; for (let i = 0; i < CN; i++) if (w[i]) { a = Math.min(a, bayU(i)); b = Math.max(b, bayU(i)); } return [f, a, b]; }), r = 15; for (const [f, a, b] of L) { x.fillStyle = f === here ? PLANC.here : '#fff'; x.strokeStyle = INK; x.lineWidth = f === here ? 3 : 1.5; x.beginPath(); x.rect(U(a - .5), y9(f + .95), (b - a + 1) * k, h * .8); x.fill(); x.stroke(); }
  x.strokeStyle = PLANC.stair; x.lineWidth = 4; for (const w of crag().wells) { const m = (w[3] + w[5]) / 2, d = w[3] * .37 % 1 > .5 ? 1 : -1; x.beginPath(); x.moveTo(U(m - d * 1.5), y9(w[1] + .5)); x.lineTo(U(m + d * 1.5), y9(w[2] + .5)); x.stroke(); }
  // the numbers stand on alternate sides, since the lower streets lie close together
  x.textAlign = 'center'; x.textBaseline = 'middle'; L.forEach(([f, a, b], i) => { const s = i & 1 ? 1 : -1, y = y9(f + .55), e = U(s > 0 ? b + .5 : a - .5), t = s > 0 ? X + W - tag / 2 : X + tag / 2, on = f === here; x.strokeStyle = INK; x.lineWidth = 1.5; x.beginPath(); x.moveTo(e, y); x.lineTo(t, y); x.stroke(); x.fillStyle = on ? PLANC.here : INK; x.beginPath(); x.roundRect(t - tag / 2, y - r - 2, tag, r * 2 + 4, 7); x.fill(); font(x, 700, 27); x.fillStyle = on ? INK : '#fff'; x.fillText(f || 'G', t, y + 2); });
  if (at2 !== null) cutDot(x, [X, Y, W, H], at2, here * FH); x.restore();
}
/** Head of a page or a slab: the number of the floor as large as the lift has it, and the name of the street. */
function levelHead(x, f, X, W, H, sub) { x.fillStyle = INK; x.fillRect(X, 0, W, H); x.fillStyle = PLANC.here; x.beginPath(); x.roundRect(X + 24, H * .16, H * .78, H * .68, 12); x.fill(); x.fillStyle = INK; x.textAlign = 'center'; font(x, 700, H * .58); x.fillText(f || 'G', X + 24 + H * .39, H * .71); x.textAlign = 'left'; x.fillStyle = '#fff'; fit(x, streetName(f), 700, Math.round(H * .42), W - H - 60); x.fillText(streetName(f), X + H * .78 + 46, H * .54); fit(x, sub, 500, Math.round(H * .2), W - H - 60); x.fillText(sub, X + H * .78 + 48, H * .81); }
/** What the colours, letters and signs on a plan mean. Returns where it ends. */
function levelKey(x, f, X, y, W) {
  DIST[GIANT.p].forEach((d, i) => { const a = X + (i % 3) * W / 3, b = y + (i / 3 | 0) * 48; x.fillStyle = d.c; x.beginPath(); x.roundRect(a, b, W / 3 - 8, 40, 9); x.fill(); symbol(x, d.name, a + 24, b + 20, 13); x.fillStyle = '#fff'; font(x, 700, 27); x.fillText(d.name, a + 46, b + 30); }); y += 112;
  const L = backsOn(f).map((n, i) => [String.fromCharCode(97 + i), n.name]); if (f < BOOKROOM[2] && bookDoors(f).length) L.push(['', 'The Book Well']); const half = Math.ceil(L.length / 2); L.forEach(([k, t], i) => { const a = X + (i / half | 0) * W / 2, b = y + i % half * 37 + 14; x.textAlign = 'center'; x.fillStyle = k ? '#7a4a1c' : '#2f4f45'; x.beginPath(); if (k) x.arc(a + 14, b, 14, 0, 7); else x.rect(a + 1, b - 12, 26, 24); x.fill(); x.fillStyle = '#fff'; font(x, 700, 22); x.fillText(k, a + 14, b + 7); x.textAlign = 'left'; x.fillStyle = INK; fit(x, t, 500, 25, W / 2 - 46); x.fillText(t, a + 38, b + 9); }); return y + half * 37 + 8;
}
const partNote = f => PARTS[f] ? `${PARTS[f][0]} and ${PARTS[f][1]}, not joined here` : 'Warren';
/** A page of the booklet for one street. */
function levelPage(x, f, foot, yaw = 0, at2 = null) { const X = 1130, W = 1600 - X, S2 = levelSheet(x, f, [0, 0, X, 860], yaw); S2.draw({ here: at2 ?? undefined }); x.fillStyle = '#fff'; x.fillRect(X, 0, W, 860); levelHead(x, f, X, W, 130, partNote(f)); const cut = [X + 20, 146, W - 40, 330]; drawCut(x, cut, f, at2); S2.cut = (y, a, h) => cutDot(y, cut, a, h); { const y = levelKey(x, f, X + 24, 496, W - 40); if (blocksOn(f).some(q => !q[5])) { x.fillStyle = MAPC.soft; font(x, 500, 25); x.fillText('Pale: no door on this floor', X + 26, y + 24); } } foot(X + 24, 806); return S2; }
/** The page before them: the six streets above one another, and who is where. */
function pilePage(x) {
  const n = STREETS.length, s = 4.9, sy = .98, lean = -.5, X0 = 480, gap = 127, base = 742, at4 = (i, X, Z) => [X0 + 14 + X * s + Z * lean * sy * 2, base - i * gap + Z * sy]; x.fillStyle = MAPC.ink; font(x, 700, 60); x.fillText('Warren', 34, 72); x.fillStyle = MAPC.soft; font(x, 500, 27); ['Six streets,', 'one above', 'the other'].forEach((t, i) => x.fillText(t, 36, 112 + i * 32));
  STREETS.forEach((f, i) => { const y = base - i * gap; x.save(); x.translate(X0 + 14, y); x.transform(s, 0, lean * sy * 2, sy, 0, 0); x.save(); x.translate(1, 7); x.globalAlpha = .28; x.fillStyle = INK; for (const q of bayRects((u, v, k) => crag().floors[f].held[k])) { bayRect(x, q); x.fill(); } x.restore(); paintLevel(x, f); x.restore(); if (i + 1 < n) { x.strokeStyle = PLANC.stair; x.lineWidth = 3.5; x.setLineDash([3, 5]); for (const w of crag().wells) if (w[1] === f) { const c = [(w[3] + w[5]) / 2 * M, (w[4] + w[6]) / 2 * M]; x.beginPath(); x.moveTo(...at4(i, ...c)); x.lineTo(...at4(i + 1, ...c)); x.stroke(); } x.setLineDash([]); } });
  STREETS.forEach((f, i) => { const y = base - i * gap - 8, X = 985; x.fillStyle = INK; x.beginPath(); x.roundRect(X, y - 32, 66, 52, 10); x.fill(); x.fillStyle = '#fff'; x.textAlign = 'center'; font(x, 700, 40); x.fillText(f || 'G', X + 33, y + 9); x.textAlign = 'left'; x.fillStyle = INK; font(x, 700, 30); x.fillText(streetName(f), X + 80, y - 6); const H9 = [f === 3 && 'Station', ...CAVES.filter(c => c[1] === f && HALLS[c[0]]).map(c => HALLS[c[0]]), f < BOOKROOM[2] && bookDoors(f).length && 'Book Well'].filter(Boolean).join(', '); x.fillStyle = f === 3 ? MAPC.station : MAPC.soft; fit(x, H9 || ' ', 500, 25, 230); x.fillText(H9, X + 80, y + 23); });
  let y = 40; for (const d of DIST[GIANT.p]) { x.fillStyle = d.c; x.beginPath(); x.roundRect(1330, y - 28, 246, 38, 8); x.fill(); symbol(x, d.name, 1352, y - 9, 12); x.fillStyle = '#fff'; font(x, 700, 26); x.fillText(d.name, 1374, y); y += 34; for (const b of d.T) { x.fillStyle = d.c; font(x, 700, 22); x.textAlign = 'right'; x.fillText(b.no, 1350, y); x.textAlign = 'left'; x.fillStyle = INK; fit(x, b.name, 500, 22, 210); x.fillText(b.name, 1362, y); y += 24.5; } y += 14; }
  return { p: GIANT.p, inside: () => true, at: (X, Z) => at4(STREETS.indexOf(streetAt(P.y)), X, Z) };
}
