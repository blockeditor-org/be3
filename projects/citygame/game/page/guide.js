// What a player sees of the way they asked for (player/route.js finds it): lights in the floor that lead on from where they stand,
// a plate where a lift or a train has to be taken, a ring round the button in the lift, and a line on their own map. All of it is
// off until R is pressed, and the signs, the slabs and the boards on the walls know nothing of it.
const GUIDEC = '#ffd05a', ledWay = { D: null, m: null, key: '' };
const liftFloor = b => { const l = guide.on && guide.R?.L[0]; return l && l.k === 'lift' && l.b === b ? l.f1 : guide.on && guide.R?.L[1]?.k === 'lift' && guide.R.L[1].b === b ? guide.R.L[1].f1 : null; };
/** What to do at the end of a stretch, in a word or two. */
const stepWord = (l, R) => l ? l.k === 'lift' ? [l.f1 > l.f0 ? 0 : 4, l.b.cage ? floorTag(l.f1) : flo(l.f1, l.b)] : [null, PLAT[l.to].name] : [null, R.goal.k === 'home' ? 'Home' : R.goal.name];
/** Lights in the floor for the next stretch. They keep their places while one walks along them, since they are counted from its end. */
function layLights() {
  const R = guide.R, l = guide.on && !bench && R?.L[0]; if (!l || l.k !== 'walk' || l.P.length < 2) { if (ledWay.m) ledWay.m.visible = false; return; }
  const D = ledWay.D ??= new Display(512, 288, 1.45), P9 = l.P, c = cumul(P9), all = c[c.length - 1], s = { p: [], u: [], e: [] }, put = (q, u) => { s.p.push(...q); s.u.push(...u); s.e.push(1.45); }, dot = [.5, 8 / 288];
  const spot = d => { let i = 1; while (i < P9.length - 1 && c[i] < d) i++; const a = P9[i - 1], b = P9[i], l9 = c[i] - c[i - 1] || 1, t = clamp((d - c[i - 1]) / l9, 0, 1), h = Math.hypot(b[0] - a[0], b[2] - a[2]) || 1e-6; return { x: lerp(a[0], b[0], t), y: lerp(a[1], b[1], t), z: lerp(a[2], b[2], t), u: (b[0] - a[0]) / h, v: (b[2] - a[2]) / h, k: (b[1] - a[1]) / h }; };
  // a chevron is two bars that meet at its point; on stairs it hangs just above the edges of the steps
  const quad = (o, Q) => { const w = Q.map(([a, b]) => [o.x + o.u * b - o.v * a, o.y + (Math.abs(o.k) > .05 ? .16 + o.k * b : .035), o.z + o.v * b + o.u * a]); for (const i of [0, 2, 1, 0, 3, 2]) put(w[i], dot); };
  for (let d = all - 1.9; d > .9; d -= 1.7) { if (d > 46) continue; const o = spot(d); quad(o, [[0, .22], [0, .06], [-.24, -.16], [-.24, 0]]); quad(o, [[0, .22], [.24, 0], [.24, -.16], [0, .06]]); }
  if (all < 60) { const o = spot(all - .55), W = .62, H9 = .34, y = o.y + .035, at9 = (a, b) => [o.x + o.u * b - o.v * a, y, o.z + o.v * b + o.u * a], A = at9(-W, -H9), B9 = at9(W, -H9), C9 = at9(W, H9), Z = at9(-W, H9); for (const [q, u] of [[A, [0, 32 / 288]], [B9, [1, 32 / 288]], [C9, [1, 1]], [A, [0, 32 / 288]], [C9, [1, 1]], [Z, [0, 1]]]) put(q, u); }
  const [arrow, word] = stepWord(R.L[1], R); D.draw(arrow + '|' + word, (x, w, h) => { x.fillStyle = GUIDEC; x.fillRect(0, 0, w, h); x.fillStyle = INK; x.fillRect(12, 12, w - 24, 232); x.fillStyle = GUIDEC; fit(x, word, 700, 150, arrow === null ? 440 : 280); const n = x.measureText(word).width, X = (w - n - (arrow === null ? 0 : 130)) / 2; if (arrow !== null) arrowSym(x, arrow, X + 55, 128, 52, GUIDEC); x.textBaseline = 'middle'; x.fillText(word, X + (arrow === null ? 0 : 130), 136); x.textBaseline = 'alphabetic'; });
  const g = signGeo(s); if (!ledWay.m) { ledWay.m = new THREE.Mesh(g, D.mat); ledWay.m.frustumCulled = false; scene.add(ledWay.m); } else { ledWay.m.geometry.dispose(); ledWay.m.geometry = g; } ledWay.m.visible = true;
}
/** The floor of the maps that a point belongs to. */
const sheetFloor = (p, [x, y, z]) => p !== GIANT.p && Math.abs(y - (deckH(x, z) ?? 1e9)) < 2.4 ? 0 : Math.round(y / FH);
/** The same for a picture: that of one tower goes by its storeys alone. */
const floorOn = (v, q) => v.b ? Math.round(q[1] / FH) : sheetFloor(v.p, q);
/** The way on the player's own map: bright on the floor the picture shows, faint where it runs on others. */
function drawWay(x, views, d) {
  const R = guide.on && guide.R; if (!R) return; const wide = !d, t = d ? 1 : .6; x.save(); x.lineJoin = x.lineCap = 'round';
  for (const v of views) {
    x.save(); if (v.rect) { x.beginPath(); x.rect(...v.rect); x.clip(); } const runs = [], at9 = (q, f) => v.atF ? v.atF(f, q[0], q[2]) : v.at(q[0], q[2]);
    for (const l of R.L) if (l.k === 'walk') { let run = null; for (const q of l.P) { if (platAt(q[0]) !== v.p) { run = null; continue; } const f = floorOn(v, q), on = wide || !!v.atF || f === v.f; if (!run || run.f !== f) { const last = run?.Q[run.Q.length - 1]; runs.push(run = { f, on, Q: last ? [last] : [] }); } run.Q.push(at9(q, v.atF ? STREETS.includes(f) ? f : streetAt(q[1]) : f)); } }
    const line = (L, c, w, dash) => { x.strokeStyle = c; x.lineWidth = w * t; x.setLineDash(dash); for (const r of L) { x.beginPath(); for (const q of r.Q) x.lineTo(...q); x.stroke(); } }; if (!v.b) line(runs.filter(r => !r.on), '#8a7431', 4, [2, 10]); const L = runs.filter(r => r.on); line(L, INK, 13, []); line(L, GUIDEC, 7, []);
    if (d && !v.atF) for (const l of R.L) if (l.k === 'lift' && l.b.p === v.p && (!v.b || v.b === l.b)) { const lo = f => floorOn(v, [l.b.x, f * FH, l.b.z]), [a, b] = [lo(l.f0), lo(l.f1)]; if (a !== v.f && b !== v.f) continue; const [X, Y] = v.at(...toW(l.b.F, LX, 1.6)), up = a === v.f ? l.f1 > l.f0 : l.f0 > l.f1, to = a === v.f ? l.f1 : l.f0; wayChip(x, X, Y - 4, up ? 0 : 4, l.b.cage ? floorTag(to) : flo(to, l.b)); }
    const E = R.L[R.L.length - 1], q = E.P?.[E.P.length - 1]; if (q && platAt(q[0]) === v.p && !guide.pin) { const f = floorOn(v, q); if (wide || v.atF || f === v.f) { const [X, Y] = at9(q, f); x.setLineDash([]); x.fillStyle = CORAL; x.strokeStyle = '#fff'; x.lineWidth = 5 * t; x.beginPath(); x.arc(X, Y, 13 * t, 0, 7); x.stroke(); x.fill(); x.fillStyle = '#fff'; x.beginPath(); x.arc(X, Y, 4.5 * t, 0, 7); x.fill(); } } x.restore();
  }
  if (wide) { const e = R.L.find(l => l.k === 'train'); if (e) { const a = views.find(v => v.p === (e.from ?? platAt(P.x))), b = views.find(v => v.p === e.to); if (a && b && a !== b) { const A = e.on ? a.at(clamp(P.x, PLAT[a.p].cx - 100, PLAT[a.p].cx + 100), 0) : a.at(stopX(a.p), 0), Z = b.at(stopX(b.p), 0); for (const [c, w] of [[INK, 13 * t], [GUIDEC, 7 * t]]) { x.setLineDash([]); x.strokeStyle = c; x.lineWidth = w; x.beginPath(); x.moveTo(...A); x.lineTo(...Z); x.stroke(); } } } }
  x.restore(); wayStrip(x, R, d ? d.pile ? 960 : 1130 : 1600);
}
function wayChip(x, X, Y, k, t) { x.save(); font(x, 700, 22); const w = x.measureText(t).width + 44; x.fillStyle = GUIDEC; x.strokeStyle = INK; x.lineWidth = 3; x.setLineDash([]); x.beginPath(); x.roundRect(X - w / 2, Y - 16, w, 32, 6); x.fill(); x.stroke(); arrowSym(x, k, X - w / 2 + 18, Y, 8, INK); x.fillStyle = INK; x.textAlign = 'left'; x.textBaseline = 'middle'; x.fillText(t, X - w / 2 + 33, Y + 2); x.restore(); }
/** Everything that has to be done on the way, in a row along the foot of the map. */
function wayStrip(x, R, W) {
  const S = []; for (const l of R.L) if (l.k === 'lift') S.push([l.f1 > l.f0 ? 0 : 4, `${l.b.cage ? l.b.name : adr(l.b)} to ${l.b.cage ? floorTag(l.f1) : flo(l.f1, l.b)}`]); else if (l.k === 'train') S.push([null, `train to ${PLAT[l.to].name}`]); S.push([null, R.goal.name[0].toUpperCase() + R.goal.name.slice(1)]);
  x.save(); x.setLineDash([]); x.fillStyle = INK; x.fillRect(0, 804, W, 56); x.textBaseline = 'middle'; x.textAlign = 'right'; x.fillStyle = '#c3ccd0'; font(x, 500, 27); const m = `${Math.max(10, Math.round(R.len / 10) * 10)} m`, end = W - 24 - x.measureText(m).width; x.fillText(m, W - 24, 834); x.textAlign = 'left';
  let h = 28; const wide9 = () => { font(x, 600, h); return S.reduce((s, [k, t]) => s + x.measureText(t).width + (k === null ? 0 : h) + h * 1.5, 0); }; while (h > 15 && wide9() > end - 40) h--; font(x, 600, h); let X = 24; S.forEach(([k, t], i) => { const last = i === S.length - 1; if (k !== null) { arrowSym(x, k, X + h * .4, 832, h * .4, GUIDEC); X += h; } x.fillStyle = last ? GUIDEC : '#fff'; font(x, 600, h); x.fillText(t, X, 834); X += x.measureText(t).width; if (!last) { arrowSym(x, 6, X + h * .75, 832, h * .26, '#7f8c92'); X += h * 1.5; } }); x.restore();
}
function stepGuide(dt) { if (stepRoute(dt)) { if (!guide.pin) booklet.pin = null; if (!guide.on && guide.R === null) mapT = 0; ledWay.n = (ledWay.n || 0) + 1; layLights(); } }
/** R: show the way, or stop. */
function guideKey() { const on = toggleGuide(); if (on && stepRoute(0) && !guide.R) say('No way from here to ' + goalNow().name + '. Go back to a street first.', 4); layLights(); ledWay.n = (ledWay.n || 0) + 1; mapT = 0; sound.tone(on ? 880 : 520, .08, .1); if (on) sound.tone(1175, .1, .1, .08); }
/** H on the open map: home is where one wants to go, or no longer. */
function pinHome() { if (!HOME) return; guide.home = !guide.home; guide.pin = booklet.pin = null; guide.due = 0; mapT = 0; sound.burst(900, .06, .12); }
/** A tap on the picture of a tower pins it, where there are no keys to do so. */
function tapTower(cx, cy) {
  const m = disp.sheet.children[1]; hand.updateMatrixWorld(true); handCam.updateMatrixWorld(); const ray = new THREE.Raycaster(); ray.setFromCamera(new THREE.Vector2(cx / innerWidth * 2 - 1, 1 - cy / innerHeight * 2), handCam); const h = ray.intersectObject(m)[0]; if (!h) return false;
  const q = m.worldToLocal(h.point.clone()), X = (q.x / .82 + .5) * 1600, Y = (.5 - q.y / .4408) * 860, d = pages()[booklet.page]; if (d?.pile || booklet.tower) return false; let best = null; for (const v of booklet.view) for (const b of B) if (b.p === v.p && v.inside(b.x, b.z)) { const [a, c] = v.at(b.x, b.z), e = Math.hypot(a - X, c - Y); if (e < Math.max(26, b.rad * v.s * .8) && (!best || e < best[0])) best = [e, b]; }
  if (!best) return false; guide.pin = booklet.pin = guide.pin === best[1] ? null : best[1]; guide.home = false; guide.due = 0; mapT = 0; sound.burst(900, .06, .12); return true;
}
