// The maps of Warren. It is one building, and what one gets lost in there is not which tower but which of six streets one is on. So
// every street has a plan of its own, drawn from the bays it was carved in (game/city/crag.js): lanes, walls and doors exactly
// where they are. A cut through the whole building beside it says how high that street lies, and the first page has all six in a pile.
const HALLS = { village: 'Cottages', garden: 'Garden', market: 'Market', well: 'Hall' };
/** Rooms behind the walls of the lanes that somebody would look for; the rest is pumps, fans and brooms. */
const sought = n => !['pump', 'fan', 'waste', 'switch', 'clean', 'linen'].includes(n.kind);
const backsOn = f => BACKS.filter(n => n.f === f && sought(n)).sort((a, b) => a.name < b.name ? -1 : 1);
const streetAt = y => floorAt(GIANT.p, y);
const streetName = f => f ? WALKS[GIANT.p][LEVELS[GIANT.p].indexOf(f)] : 'Ground Street';
/** The blocks as they are on floor f: [tower, u0, v0, u1, v1] */
const blocksOn = f => BLOCKS9[f] ??= crag().blocks.filter(q => q.hi > f && q.floors[f]).map(q => { const b = B.find(b => b.p === GIANT.p && b.name === PLAT[GIANT.p].names[q.id]); return [b, ...q.floors[f]]; }), BLOCKS9 = [];
const bayRect = (x, [u0, v0, u1, v1], e = 0) => { x.beginPath(); x.rect((u0 - .5) * M + e, (v0 - .5) * M + e, (u1 - u0 + 1) * M - 2 * e, (v1 - v0 + 1) * M - 2 * e); };
class LevelSheet extends Sheet {
  constructor(x, f, rect, cx, cz, s, yaw = 0) { super(x, GIANT.p, rect, cx, cz, s, yaw); this.f = f; }
  /** The size of a rectangle of bays on the paper, and its middle. */
  box([u0, v0, u1, v1]) { const [X, Y] = this.at((u0 + u1) / 2 * M, (v0 + v1) / 2 * M), w = (u1 - u0 + 1) * M * this.s, h = (v1 - v0 + 1) * M * this.s, t = Math.abs(this.n) > .7; return [X, Y, t ? h : w, t ? w : h]; }
  draw(o = {}) { for (const _ of this.slowly(o)); }
  *slowly(o = {}) {
    const { x, f, s } = this; let k9 = 0; x.save(); x.beginPath(); x.rect(...this.rect); x.clip(); this.world(() => paintPlan(x, GIANT.p, f, Math.max(WALLW, 1.3 / s), null, o.wide)); this.marks = []; this.hereAt(); yield; for (const [b] of blocksOn(f)) { towerTag(this, b, f, false, o.wide); if (k9++ % 3 === 2) yield; }
    if (f === 3) { const q = CAVES.find(c => c[0] === 'station').slice(3); stationTag(this, ...this.at((o.here === undefined ? 0 : o.here > 0 ? q[0] : q[2]) * M * .7, 0), o.wide); } if (o.wide) { x.restore(); return; } x.textAlign = 'center'; x.textBaseline = 'middle';
    const word = (t, X, Y, size, c, turn) => { x.save(); x.translate(X, Y); if (turn) x.rotate(-HPI); x.fillStyle = c; font(x, 700, size); x.fillText(t, 0, 1); x.restore(); };
    if (f < BOOKROOM[2]) { const [X, Y, w, h] = this.box(BOOKROOM.slice(3)); word('Books', X, Y, 19, '#2f4f45', h > w); }
    // the name of a hall stands where no house does
    for (const h of HOUSES) if (h.p === GIANT.p && Math.round(h.y / FH) === f) { const Q = h.fp.map(q => this.at(...q)), u = Q.map(q => q[0]), v = Q.map(q => q[1]); this.mark(Math.min(...u), Math.min(...v), Math.max(...u) - Math.min(...u), Math.max(...v) - Math.min(...v), 2); }
    for (const c of CAVES) if (HALLS[c[0]] && f >= c[1] && f < c[2]) { yield; x.textAlign = 'center'; x.textBaseline = 'middle'; const t = f > c[1] ? `Open to ${floorTag(c[1])}` : HALLS[c[0]], [X, Y, w, h] = this.box(c.slice(3)), Q = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => [X + a * w / 2, Y + b * h / 2]); font(x, 700, 24); const n = x.measureText(t).width + 4, A = placeIn(this, Q, n, 26), Z = placeIn(this, Q, 26, n), turn = !A || Z && Z[0] > A[0] + 6, q = turn ? Z : A; if (!q || q[0] < -90) continue; this.mark(...turn ? [q[1] - 13, q[2] - n / 2, 26, n] : [q[1] - n / 2, q[2] - 13, n, 26], 3); word(t, q[1], q[2], 24, f > c[1] ? MAPC.soft : INK, turn); }
    backsOn(f).forEach((n, i) => { const [X, Y] = this.at(...toW(n.F, (n.in[0] + n.in[2]) / 2, (n.in[1] + n.in[3]) / 2)); word(String.fromCharCode(65 + i), X, Y, 17, '#7a4a1c'); });
    for (const w of crag().wells) if (w[1] === f || w[2] === f) { const up = w[1] === f; floorBadge(this, ...this.box(w.slice(3, 7)).slice(0, 2), up, up ? w[2] : w[1]); }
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
  for (let f = low; f < top; f++) { let was = null, from = 0; const F = crag().floors[Math.max(0, f)]; for (let u = -CU; u <= CU + 1; u++) { let c = null; if (u <= CU) for (let v = CV; v >= -CV && !c; v--) { const i = bayAt(u, v), o = F.own[i]; if (f < 0) { const q = crag().blocks.find(q => q.lo <= f && Math.abs(q.u - u) < 3 && Math.abs(q.v - v) < 3); if (q) c = '#c3ccca'; } else if (o >= 0) c = mixHex(blocksOn(f).find(q => q[0].name === PLAT[GIANT.p].names[o])[0].dist.c, MAPC.land, .45); else if (F.rock[i]) c = PLANC.mass; } if (c !== was) { if (was) { x.fillStyle = was; x.fillRect(U(from - .5), y9(f + 1), (u - from) * k + .4, h + .4); } was = c; from = u; } } }
  x.strokeStyle = MAPC.station; x.lineWidth = Math.max(4, h * .55); x.beginPath(); x.moveTo(X, y9(3.45)); x.lineTo(X + W, y9(3.45)); x.stroke();
  const L = STREETS.map(f => { const w = crag().floors[f].way; let a = CU, b = -CU; for (let i = 0; i < CN; i++) if (w[i]) { a = Math.min(a, bayU(i)); b = Math.max(b, bayU(i)); } return [f, a, b]; }), r = 15; for (const [f, a, b] of L) { x.fillStyle = f === here ? PLANC.here : '#fff'; x.strokeStyle = INK; x.lineWidth = f === here ? 3 : 1.5; x.beginPath(); x.rect(U(a - .5), y9(f + .95), (b - a + 1) * k, h * .8); x.fill(); x.stroke(); }
  x.strokeStyle = PLANC.wall; x.lineWidth = 4; for (const w of crag().wells) { const m = (w[3] + w[5]) / 2, d = w[3] * .37 % 1 > .5 ? 1 : -1; x.beginPath(); x.moveTo(U(m - d * 1.5), y9(w[1] + .5)); x.lineTo(U(m + d * 1.5), y9(w[2] + .5)); x.stroke(); }
  // the numbers stand on alternate sides, since the lower streets lie close together
  x.textAlign = 'center'; x.textBaseline = 'middle'; L.forEach(([f, a, b], i) => { const s = i & 1 ? 1 : -1, y = y9(f + .55), e = U(s > 0 ? b + .5 : a - .5), t = s > 0 ? X + W - tag / 2 : X + tag / 2, on = f === here; x.strokeStyle = INK; x.lineWidth = 1.5; x.beginPath(); x.moveTo(e, y); x.lineTo(t, y); x.stroke(); x.fillStyle = on ? PLANC.here : INK; x.beginPath(); x.roundRect(t - tag / 2, y - r - 2, tag, r * 2 + 4, 7); x.fill(); font(x, 700, 27); x.fillStyle = on ? INK : '#fff'; x.fillText(f || 'G', t, y + 2); });
  if (at2 !== null) cutDot(x, [X, Y, W, H], at2, here * FH); x.restore();
}
/** Head of a page or a slab: the number of the floor as large as the lift has it, and the name of the street. */
function levelHead(x, f, X, W, H, sub) { x.fillStyle = INK; x.fillRect(X, 0, W, H); x.fillStyle = PLANC.here; x.beginPath(); x.roundRect(X + 24, H * .16, H * .78, H * .68, 12); x.fill(); x.fillStyle = INK; x.textAlign = 'center'; font(x, 700, H * .58); x.fillText(f || 'G', X + 24 + H * .39, H * .71); x.textAlign = 'left'; x.fillStyle = '#fff'; fit(x, streetName(f), 700, Math.round(H * .42), W - H - 60); x.fillText(streetName(f), X + H * .78 + 46, H * .54); fit(x, sub, 500, Math.round(H * .2), W - H - 60); x.fillText(sub, X + H * .78 + 48, H * .81); }
/** What the colours, letters and signs on a plan mean. Returns where it ends. */
function levelKey(x, f, X, y, W) {
  DIST[GIANT.p].forEach((d, i) => { const a = X + (i % 3) * W / 3, b = y + (i / 3 | 0) * 48; x.fillStyle = d.c; x.beginPath(); x.roundRect(a, b, W / 3 - 8, 40, 9); x.fill(); symbol(x, d.name, a + 24, b + 20, 13); x.fillStyle = '#fff'; font(x, 700, 27); x.fillText(d.name, a + 46, b + 30); }); y += 112;
  const L = backsOn(f).map((n, i) => [String.fromCharCode(65 + i), n.name]); if (f < BOOKROOM[2] && bookDoors(f).length) L.push(['', 'The Book Well']); const half = Math.ceil(L.length / 2); L.forEach(([k, t], i) => { const a = X + (i / half | 0) * W / 2, b = y + i % half * 37 + 14; x.textAlign = 'center'; x.fillStyle = k ? '#7a4a1c' : '#2f4f45'; x.beginPath(); if (k) x.arc(a + 14, b, 14, 0, 7); else x.rect(a + 1, b - 12, 26, 24); x.fill(); x.fillStyle = '#fff'; font(x, 700, 22); x.fillText(k, a + 14, b + 7); x.textAlign = 'left'; x.fillStyle = INK; fit(x, t, 500, 25, W / 2 - 46); x.fillText(t, a + 38, b + 9); }); return y + half * 37 + 8;
}
const partNote = f => PARTS[f] ? `${PARTS[f][0]} and ${PARTS[f][1]}, not joined here` : 'Warren';
/** A page of the booklet for one street. */
function levelPage(x, f, foot, yaw = 0, at2 = null) { const X = 1130, W = 1600 - X, S2 = levelSheet(x, f, [0, 0, X, 860], yaw); S2.draw({ here: at2 ?? undefined }); x.fillStyle = '#fff'; x.fillRect(X, 0, W, 860); levelHead(x, f, X, W, 130, partNote(f)); const cut = [X + 20, 142, W - 40, 306]; drawCut(x, cut, f, at2); S2.cut = (y, a, h) => cutDot(y, cut, a, h); { const y = levelKey(x, f, X + 24, 462, W - 40); openKey(x, X + 26, y + 24); } foot(X + 24, 806); return S2; }
/** The page before them: the six streets above one another, and who is where. */
function pilePage(x) {
  const n = STREETS.length, s = 4.9, sy = .98, lean = -.5, X0 = 480, gap = 127, base = 742, at4 = (i, X, Z) => [X0 + 14 + X * s + Z * lean * sy * 2, base - i * gap + Z * sy]; x.fillStyle = MAPC.ink; font(x, 700, 60); x.fillText('Warren', 34, 72); x.fillStyle = MAPC.soft; font(x, 500, 27); ['Six streets,', 'one above', 'the other'].forEach((t, i) => x.fillText(t, 36, 112 + i * 32));
  x.save(); x.beginPath(); x.rect(0, 0, 970, 860); x.clip();
  STREETS.forEach((f, i) => { const y = base - i * gap; x.save(); x.translate(X0 + 14, y); x.transform(s, 0, lean * sy * 2, sy, 0, 0); x.save(); x.translate(1, 7); x.globalAlpha = .28; x.fillStyle = INK; for (const q of bayRects((u, v, k) => crag().floors[f].held[k])) { bayRect(x, q); x.fill(); } x.restore(); paintPlan(x, GIANT.p, f, .6); x.restore(); if (i + 1 < n) { x.strokeStyle = PLANC.wall; x.lineWidth = 3.5; x.setLineDash([3, 5]); for (const w of crag().wells) if (w[1] === f) { const c = [(w[3] + w[5]) / 2 * M, (w[4] + w[6]) / 2 * M]; x.beginPath(); x.moveTo(...at4(i, ...c)); x.lineTo(...at4(i + 1, ...c)); x.stroke(); } x.setLineDash([]); } });
  x.restore();
  STREETS.forEach((f, i) => { const y = base - i * gap - 8, X = 985; x.fillStyle = INK; x.beginPath(); x.roundRect(X, y - 32, 66, 52, 10); x.fill(); x.fillStyle = '#fff'; x.textAlign = 'center'; font(x, 700, 40); x.fillText(f || 'G', X + 33, y + 9); x.textAlign = 'left'; x.fillStyle = INK; font(x, 700, 30); x.fillText(streetName(f), X + 80, y - 6); const H9 = [f === 3 && 'Station', ...CAVES.filter(c => c[1] === f && HALLS[c[0]]).map(c => HALLS[c[0]]), f < BOOKROOM[2] && bookDoors(f).length && 'Book Well'].filter(Boolean).join(', '); x.fillStyle = f === 3 ? MAPC.station : MAPC.soft; fit(x, H9 || ' ', 500, 25, 230); x.fillText(H9, X + 80, y + 23); });
  let y = 40; for (const d of DIST[GIANT.p]) { x.fillStyle = d.c; x.beginPath(); x.roundRect(1330, y - 28, 246, 38, 8); x.fill(); symbol(x, d.name, 1352, y - 9, 12); x.fillStyle = '#fff'; font(x, 700, 26); x.fillText(d.name, 1374, y); y += 34; for (const b of d.T) { x.fillStyle = d.c; font(x, 700, 22); x.textAlign = 'right'; x.fillText(b.no, 1350, y); x.textAlign = 'left'; x.fillStyle = INK; fit(x, b.name, 500, 22, 210); x.fillText(b.name, 1362, y); y += 24.5; } y += 14; }
  return { p: GIANT.p, inside: () => true, at: (X, Z) => at4(STREETS.indexOf(streetAt(P.y)), X, Z), atF: (f, X, Z) => at4(STREETS.indexOf(f), X, Z) };
}
