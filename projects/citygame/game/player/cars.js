// The cars of the lifts and what tells one where they are: the car itself, the doors it brings along, and the panel beside
// every landing. How far the doors of a car stand open is what the timetable says (days/lifts.js); those of the landing follow
// the same number, so the two pairs move as one, and a car never moves with a way out.
const LEAF9 = .65, SLIDE9 = .56, LEAFZ = -1.385; // half a doorway, how far a leaf goes, and where it runs: between the car's front and the wall of the shaft
/** The cars, their origin the middle of the floor in the shaft: 0 the closed one inside towers, 1 the glass one outdoors. Each is [car, left leaf, right leaf, panes of a leaf]. */
function carShapes() {
  const st = 0xd9dcdc, wood = 0xc79a68, lr = newRoom(-1.14, 0, -1.4, 1.14, 2.5, 1.34, 0xfff2dc, 1), make = fn => { G = new Mesher(600); C = []; fn(); return G.geo(); };
  const closed = make(() => { R = lr; box(-1.1, -.08, -1.38, 1.1, .05, 1.3, 0x8a5a38, 3); box(-1.17, 2.5, -1.39, 1.17, 2.6, 1.37, 0xf4efe4); box(-.8, 2.47, -.8, .8, 2.5, .8, 0xfff2dc, 6); box(-1.1, 0, 1.3, 1.1, 2.5, 1.355, wood, 3); for (const s of [-1, 1]) box(Math.min(s * 1.1, s * 1.16), 0, -1.335, Math.max(s * 1.1, s * 1.16), 2.5, 1.36, wood, 3); box(-1.11, .7, -1.14, -1.074, 2.14, .3, 0x3a4048, 11); box(1.04, .95, -1, 1.08, 1, 1.2, 0xe0b04c, 11);
    for (const s of [-1, 1]) box(Math.min(s * LEAF9, s * 1.1), .05, -1.33, Math.max(s * LEAF9, s * 1.1), 2.5, -1.29, st, 11); box(-LEAF9, 2.22, -1.33, LEAF9, 2.5, -1.29, st, 11); box(-.24, 2.27, -1.292, .24, 2.45, -1.284, 0x14181c, 11); });
  const plain = [.03, 0].map((l, i) => make(() => { R = lr; box(-LEAF9 / 2 - l, .06, -.02, LEAF9 / 2 + .03 * i, 2.26, .02, st, 11); /* a little wider than its half, so that no light comes past it */ }));
  const open = make(() => { cageCar(0); for (const s of [-1, 1]) { const a = Math.min(s * LEAF9, s * 1.05), b = Math.max(s * LEAF9, s * 1.05); box(a, .05, -1.262, b, .95, -1.238, 0xb9c6ca, 11); box(a, .95, -1.28, b, 1.01, -1.22, 0xe0b04c, 11); } box(-.24, 2.27, -1.292, .24, 2.45, -1.22, 0x14181c, 11); });
  const h = LEAF9 / 2, frame = make(() => { R = 0; box(-h, .06, -.012, h, .95, .012, 0xb9c6ca, 11); box(-h, .95, -.02, h, 1, .02, 0xf4f6f6, 11); box(-h, 2.2, -.02, h, 2.25, .02, 0xf4f6f6, 11); for (const s of [-1, 1]) box(Math.min(s * h, s * (h - .035)), 1, -.02, Math.max(s * h, s * (h - .035)), 2.2, .02, 0xf4f6f6, 11); });
  const pane9 = make(() => { box(-h + .035, 1, -.006, h - .035, 2.2, .006, 0xdff0ff, 40, 0, 16); }); return [[closed, ...plain, null], [open, frame, frame, pane9]];
}
/** A car with its two leaves. mine: the one the player is at, which moves without a seam through storeys that are drawn higher than they are. */
function newCar(mine) {
  const m = new THREE.Mesh(game.carShape[0][0], mine ? MAT.rigid : MAT.main); m.leaves = [-1, 1].map(s => { const l = new THREE.Mesh(game.carShape[0][1], m.material), g = new THREE.Mesh(game.carShape[1][3], mine ? MAT.glassRigid : MAT.glass); l.position.set(s * LEAF9 / 2, 0, LEAFZ); l.pane = g; l.add(g); m.add(l); return l; });
  m.traverse(o => o.frustumCulled = false); m.visible = false; scene.add(m); return m;
}
/** Puts a car of tower b at height y, its doors open so far. */
function setCar(m, b, y, open) {
  const [x, z] = toW(b.F, 2.8 + b.dx, 2.6), K = game.carShape[b.cage ? 1 : 0], e = open * open * (3 - 2 * open); m.visible = true; m.geometry = K[0]; m.position.set(x, y, z); m.rotation.y = b.a; m.leaves.forEach((l, i) => { l.geometry = K[1 + i]; l.pane.visible = !!K[3]; l.position.x = (i ? 1 : -1) * (LEAF9 / 2 + e * SLIDE9); });
}
function makeCars() { game.carShape = carShapes(); carMesh = newCar(true); game.cars = Array.from({ length: 8 }, () => newCar()); game.glassCars = Array.from({ length: 10 }, () => newCar()); }

// ---------- the panel beside the doors: where the car is and when it comes
// There is one at every landing. What hangs there belongs to the landing and not to the player, so it is lit wherever one can
// see it from; only as many as there are screens for, the nearest first. The dark plate behind it is part of the wall.
const LANDS = { n: 12, far: 26, at: new Map(), free: null, t: 0, turn: 0 };
/** Where the panel of car k at floor f hangs. */
const landingAt = (k, f) => { const [x, z] = toW(k.F, 3.78 + k.dx, 1.02); return [x, f * FH + 1.42, z]; };
/** The landings around the eye, nearest first: [metres, car, floor]. */
function landingsNear(c = camera.position) {
  const L = [], add = (k, f) => { const [x, y, z] = landingAt(k, f), d = Math.hypot(x - c.x, y - c.y, z - c.z), n = [x - Math.sin(k.a), z - Math.cos(k.a)]; if (d < LANDS.far && (c.x - x) * (n[0] - x) + (c.z - z) * (n[1] - z) > -.3) L.push([d, k, f]); }, f0 = Math.round((c.y - 1.42) / FH);
  for (const b of B) if (Math.hypot(b.x - c.x, b.z - c.z) < LANDS.far + 8) for (let f = Math.max(b.lo, f0 - 1); f <= Math.min(b.hi, f0 + 1); f++) if (live.get(b.id * 64 + f + 16)?.mesh.visible) for (const k of carsOf(b)) add(k, f);
  for (const b of CAGES) if (Math.hypot(b.x - c.x, b.z - c.z) < LANDS.far + 8) for (const f of landings(b)) add(b, f); return L.sort((p, q) => p[0] - q[0]).slice(0, LANDS.n);
}
/** What it says there: [floor of the car, arrow, words, lamp]. */
function landingSays(k, f) {
  if (liftOut(k)) return ['–', '', 'Out of service', false];
  const s = carAt(k), moving = s.f === null, at2 = s.f ?? Math.round(s.y), i = k.ride?.L.length ? null : lastStop(k, clk), stop = n => i === null ? k.ride?.L[n] : stopNo(k, i + n); let e = null, way = 0; const stands = !moving && at2 === f && s.open > .2;
  for (let n = 0; n < 40; n++) { const q = stop(n); if (!q || q.a > clk + 60 && !q.me && !q.seen && e) break; if (!e && q.f === f && (q.a > clk || !n && stands)) e = q; if (!way && q.a > clk && q.f !== f) way = Math.sign(q.f - f); if (e && way) break; }
  const here = e && stands, called = e && (e.me || e.seen || e.a - clk < 60), sec = e ? Math.max(0, Math.ceil(e.a - clk)) : 0;
  return [flo(clamp(Math.round(s.y), k.lo, k.hi), k), moving ? s.v > 0 ? '▲' : '▼' : '', here ? way > 0 ? 'Going up' : way < 0 ? 'Going down' : 'Step in' : called ? sec > 99 ? 'Coming' : `Here in ${sec} s` : 'Stand here to call', !!(called || here)];
}
function drawLandings(dt) {
  LANDS.free ??= Array.from({ length: LANDS.n }, () => { const D = new Display(360, 520, 1.1), m = new THREE.Group(), q = D.mesh(.46, .665); q.position.z = .012; m.add(q); m.visible = false; scene.add(m); return { D, m }; });
  LANDS.t -= dt; if (LANDS.t < 0) { LANDS.t = .15; const on = new Map(landingsNear().map(q => [(q[1].cage ? 1e5 : 0) + q[1].id * 256 + (q[1].dx ? 128 : 0) + q[2] + 16, q])); for (const [key, l] of LANDS.at) if (!on.has(key)) { l.m.visible = false; LANDS.at.delete(key); LANDS.free.push(l); } for (const [key, [d, k, f]] of on) { let l = LANDS.at.get(key); if (!l) { l = LANDS.free.pop(); LANDS.at.set(key, l); l.m.position.set(...landingAt(k, f)); l.m.rotation.y = k.a + Math.PI; l.m.visible = true; l.new = 1; } Object.assign(l, { d, k, f }); } }
  // the one in front of the player keeps up with every frame, the others take turns
  let n = 0; LANDS.turn++; for (const l of LANDS.at.values()) if (l.new || l.d < 5 || n++ === LANDS.turn % LANDS.n) { l.new = 0; const [now, dir, txt, lit] = l.says = landingSays(l.k, l.f); l.D.draw([now, dir, txt].join(), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.textAlign = 'center'; x.fillStyle = PAPER; font(x, 500, 34); x.fillText('Lift is at', w / 2, 60); x.fillStyle = '#ffb35a'; font(x, 700, 150); x.fillText(now, w / 2, 205); font(x, 700, 60); x.fillText(dir, w / 2, 285); x.beginPath(); x.arc(w / 2, 375, 40, 0, 7); x.fillStyle = lit ? '#ffb35a' : '#39424c'; x.fill(); x.fillStyle = PAPER; fit(x, txt, 600, 44, w - 30); x.fillText(txt, w / 2, 480); x.textAlign = 'left'; }); }
}
