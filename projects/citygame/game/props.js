// In-world displays: the parcel tag in your hand, the paper map, lift panels, departure boards. No screen overlay.
const SCREENS = []; // {k, ...} placed while the city is built, turned into meshes at boot
const putScreen = (k, x, y, z, w, h) => TRYING || SCREENS.push({ k, x: wx(x, z), y: T.y + y, z: wz(x, z), r: T.r, w, h });
const INK = '#14181c', PAPER = '#f7f3ea', TEAL = '#0d5456', CORAL = '#e8553a';
class Display {
  constructor(w, h, em = 1) { const c = this.c = document.createElement('canvas'); c.width = w; c.height = h; this.x = c.getContext('2d'); this.w = w; this.h = h; this.em = em; this.key = ''; const t = this.t = new THREE.CanvasTexture(c); t.anisotropy = 8; this.mat = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: SVS, fragmentShader: SFS, uniforms: { ...U, uT: { value: t } } }); }
  mesh(w, h) { const s = { p: [], u: [], e: [] }; for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) { s.p.push((a - .5) * w, (b - .5) * h, 0); s.u.push(a, b); s.e.push(this.em); } return new THREE.Mesh(signGeo(s), this.mat); }
  /** Redraw only when the key changes. */
  draw(key, fn) { if (key === this.key) return; this.key = key; const x = this.x; x.setTransform(1, 0, 0, 1, 0, 0); x.textBaseline = 'alphabetic'; x.textAlign = 'left'; fn(x, this.w, this.h); this.t.needsUpdate = true; }
}
const font = (x, w, s) => x.font = `${w} ${s}px Jost,Futura,sans-serif`;
function fit(x, t, w, s, max) { do font(x, w, s--); while (x.measureText(t).width > max && s > 12); }
const disp = {}; let hand, handScene, handCam, note = '', noteT = 0, heldMap = 0;
function say(t, s = 5) { note = t; noteT = s; $('#sr').textContent = t; }
const flo = (f, b) => f === b.g ? 'G' : f === b.hi ? attic(b) ? 'A' : 'R' : f < b.g ? 'B' + (b.g - f) : String(f - b.g);

function initProps() {
  disp.tag = new Display(640, 440, .9); disp.map = new Display(1600, 860, .85); disp.lift = new Display(1088, 1088, 1); disp.clock = new Display(512, 256, 1.1); disp.board = [0, 1].map(() => new Display(1024, 256, 1.1)); disp.train = [0, 1].map(() => new Display(768, 160, 1.1));
  for (const s of SCREENS) { const d = s.k === 'map' || s.k === 'plan' ? drawBoardMap(s) : s.k === 'clock' ? disp.clock : s.k === 'books' ? disp.books ??= new Display(1600, 860, .85) : disp.board[s.k], m = d.mesh(s.w, s.h); m.position.set(s.x, s.y, s.z); m.rotation.y = s.r * Math.PI / 2; scene.add(m); }
  for (const t of trains) for (const s of [-1, 1]) { const m = disp.train[t.k].mesh(2.0, .42); m.position.set(s * 23.42, 2.2, 0); m.rotation.y = -s * Math.PI / 2; t.g.add(m); }
  const pm = disp.liftMesh = disp.lift.mesh(1.36, 1.36); pm.position.set(-1.062, 1.42, -.42); pm.rotation.y = Math.PI / 2; carMesh.add(pm);
  // hands: parcel with an electronic address tag, or the folded-out map
  handScene = new THREE.Scene(); handCam = new THREE.PerspectiveCamera(70, 1, .03, 4); hand = new THREE.Group(); hand.matrixAutoUpdate = false; handScene.add(hand);
  const mk = fn => { const m = G = new Mesher(900); C = []; R = 0; T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }; fn(); const o = new THREE.Mesh(m.geo(), MAT.main); o.frustumCulled = false; return o; };
  const arm = (x, s) => { cyl(x, -.17, .03, .042, .036, .2, 0x2f7f7c, 0, 12); blob(x, .035, .0, .042, 0xc98f6c, 0, 1.05); for (let i = 0; i < 4; i++) box(x - s * .005 - .012, .0 + i * .021 - .035, -.03, x - s * .005 + .012 , .0 + i * .021 - .018, .038, 0xc98f6c, 0); };
  const parcel = disp.parcel = new THREE.Group(); parcel.add(mk(() => { box(-.2, -.13, -.26, .2, .15, 0, 0xc79a68, 0); box(-.202, -.132, -.16, .202, .152, -.11, 0xe8553a, 0); box(-.187, -.118, 0, .187, .138, .008, 0x23282e, 11); arm(.215, 1); arm(-.215, -1); })); const tg = disp.tag.mesh(.356, .2448); tg.position.set(0, .01, .011); parcel.add(tg);
  const map = disp.sheet = new THREE.Group(); map.add(mk(() => { box(-.42, -.226, -.006, .42, .226, 0, 0xf7f3ea, 0); arm(.43, 1); arm(-.43, -1); })); const ms = disp.map.mesh(.82, .4408); ms.position.z = .004; map.add(ms); hand.add(parcel, map); disp.skin = [parcel.children[0], map.children[0]]; disp.dip = 1;
}
function drawTag() {
  const j = game.job, fuel = P.fuel < .98 ? Math.ceil(P.fuel * 24) : 99, n = noteT > 0 ? note : '';
  disp.tag.draw([j.b.id, j.f, j.u.letter, fuel, n, game.done, clockText()].join('|'), (x, w, h) => {
    x.fillStyle = PAPER; x.fillRect(0, 0, w, h); x.fillStyle = CORAL; x.fillRect(0, 0, w, 48); x.fillStyle = '#fff'; font(x, 600, 28); x.fillText(`Deliver parcel ${game.done + 1} to`, 24, 34); x.textAlign = 'right'; x.fillText(clockText(), w - 24, 34); x.textAlign = 'left';
    const D2 = j.b.dist; x.fillStyle = D2.c; x.fillRect(0, 48, w, 150); symbol(x, D2.name, 88, 123, 54); x.fillStyle = '#fff'; font(x, 700, 112); x.fillText(adr(j.b), 164, 162); x.fillStyle = INK; const l = `Floor ${flo(j.f, j.b)}, ${j.word} ${flo(j.f, j.b)}${j.u.letter}`; fit(x, l, 700, 60, w - 48); x.fillText(l, 24, 268); fit(x, j.b.name, 500, 48, w - 48); x.fillText(j.b.name, 24, 332); font(x, 500, 42); x.fillStyle = '#4a5559'; x.fillText(PLAT[j.b.p].name + ' platform', 24, 388);
    if (n) { x.fillStyle = TEAL; x.fillRect(0, 48, w, h - 48); x.fillStyle = '#fff'; font(x, 600, 46); let y = 110, s = ''; for (const q of n.split(' ')) { if (x.measureText(s + ' ' + q).width > w - 48) { x.fillText(s, 24, y); y += 56; s = q; } else s = s ? s + ' ' + q : q; } x.fillText(s, 24, y); }
    if (fuel < 99) { x.fillStyle = '#14181c33'; x.fillRect(0, h - 26, w, 26); x.fillStyle = '#ffd05a'; x.fillRect(0, h - 26, w * fuel / 24, 26); }
  });
}
/** Standing at the right locker hands the parcel over. */
function atLocker() { const j = game.job; if (!P.train && P.in === j.b && Math.round(P.y / FH) === j.f && Math.hypot(P.x - j.x, P.z - j.z) < 1.4 && Math.abs(P.y - j.y) < 1) deliver(); }
// ---------- lift panel: aim at a button (or tap it) and press
const liftRows = b => { const n = b.hi - b.lo + 1, cols = n > 13 ? 2 : 1, per = Math.ceil(n / cols), rh = Math.min(74, 920 / per), cw = 1040 / cols; return { n, cols, per, rh, cw, cell: f => { const i = b.hi - f; return [24 + (i / per | 0) * cw, 150 + (i % per) * rh]; } }; };
let hover = null;
function aim(nx = 0, ny = 0) { // floor under the crosshair or under a tap, in normalised device coordinates
  if (!lift.riding || game.map) return null; const m = disp.liftMesh; carMesh.updateMatrixWorld(true); camera.updateMatrixWorld(); /* the car has moved since the last picture */ const o = camera.position.clone(), d = new THREE.Vector3(nx, ny, .5).unproject(camera).sub(o).normalize(), inv = m.matrixWorld.clone().invert(); o.applyMatrix4(inv); d.transformDirection(inv); if (d.z >= -.01) return null;
  const t = -o.z / d.z, px = (o.x + d.x * t) / 1.36 + .5, py = .5 - (o.y + d.y * t) / 1.36; if (t > 3 || t < 0 || px < 0 || px > 1 || py < 0 || py > 1) return null; const L = liftRows(lift.b), X = px * 1088, Y = py * 1088, c = Math.floor((X - 24) / L.cw), r = Math.floor((Y - 150) / L.rh); if (c < 0 || c >= L.cols || r < 0 || r >= L.per) return null; const f = lift.b.hi - (c * L.per + r); return f < lift.b.lo ? null : f;
}
function drawLift() {
  const b = lift.b; if (!b || !carMesh.visible) return; const j = game.job, now = clamp(Math.round(lift.y / FH), b.lo, b.hi), LIT = litFloors();
  disp.lift.draw([b.id, now, lift.moving, lift.to, hover, j.b.id, j.f, ...LIT].join('|'), (x, w, h) => {
    x.fillStyle = '#2a3035'; x.fillRect(0, 0, w, h); x.fillStyle = '#0b0e10'; x.fillRect(24, 20, w - 48, 108); x.fillStyle = PAPER; fit(x, adr(b), 700, 64, 330); x.fillStyle = b.dist.c; { const w0 = x.measureText(adr(b)).width; x.beginPath(); x.roundRect(36, 30, w0 + 116, 88, 12); x.fill(); symbol(x, b.dist.name, 84, 74, 32); x.fillStyle = '#fff'; x.fillText(adr(b), 130, 97); x.fillStyle = PAPER; fit(x, b.name, 500, 38, 740 - w0 - 170); x.fillText(b.name, w0 + 172, 88); } x.fillStyle = '#ffb35a'; font(x, 700, 82); x.textAlign = 'right'; x.fillText((lift.moving ? lift.to > now ? '▲ ' : lift.to < now ? '▼ ' : '' : '') + flo(now, b), w - 48, 104); x.textAlign = 'left';
    const L = liftRows(b), r = L.rh; for (let f = b.lo; f <= b.hi; f++) {
      const [X, Y] = L.cell(f), dest = j.b === b && j.f === f, lit = LIT.has(f), hot = hover === f; if (hot) { x.fillStyle = '#4a555d'; x.fillRect(X, Y + 1, L.cw - 8, r - 2); }
      x.beginPath(); x.arc(X + 40, Y + r / 2, r * .44, 0, 7); x.fillStyle = lit ? '#ffb35a' : hot ? '#fff' : dest ? CORAL : '#d5d9d8'; x.fill(); x.fillStyle = dest && !lit && !hot ? '#fff' : INK; font(x, 700, r * .5); x.textAlign = 'center'; x.fillText(flo(f, b), X + 40, Y + r * .68); x.textAlign = 'left';
      const lv = levelOf(b, f); if (lv !== 'open') { const k = r * .012, u = X + L.cw - 36, v = Y + r * .52; x.strokeStyle = x.fillStyle = lv === 'home' ? '#8fb8c0' : '#e07a50'; x.lineWidth = 5 * k; x.fillRect(u - 12 * k, v - 4 * k, 24 * k, 20 * k); x.beginPath(); x.arc(u, v - 5 * k, 7.5 * k, Math.PI, 0); x.stroke(); } const t = typeName(floorType(b, f)) + (dest ? ' (parcel)' : linkWord(b, f)); x.fillStyle = f === now ? '#ffb35a' : PAPER; fit(x, t, 500, Math.min(38, r * .56), L.cw - 150); x.fillText(t, X + 90, Y + r * .67);
    }
  });
}
const linkWord = (b, f) => { const d = f === b.g ? [] : (b.doors[f] || []).filter(o => !o.join || o.sky); return d.some(o => o.to === 'Trains') ? ', trains' : d.some(o => o.deck) ? ', ' + d.find(o => o.deck).to : d.some(o => o.to !== 'Terrace') ? ', to ' + chipsOf(joinsOf(b, f).T, b.dist, true).map(q => q[0].slice(2)).join(', ') : d.length ? ', terrace' : ''; };
// ---------- station and train displays
function drawBoards() {
  disp.clock.draw(clockText(), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.fillStyle = '#ffb35a'; font(x, 700, 190); x.textAlign = 'center'; x.fillText(clockText(), w / 2, 192); });
  for (const p of [0, 1]) { const o = PLAT[1 - p].name, rows = trains.map(t => { const s = t.s, here = s.at === p, v = here ? s.left : s.to === p ? s.left : s.left + (s.at !== undefined ? RUN : DWELL + RUN); return [`Track ${t.k + 1}`, o, here ? s.left > 2 ? 'Boarding' : 'Closing' : Math.ceil(v) + ' s', here]; });
    disp.board[p].draw(rows.join('|'), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); rows.forEach((r, i) => { const y = i * 128; if (i) { x.fillStyle = '#39424c'; x.fillRect(24, y - 1, w - 48, 3); } x.fillStyle = '#9fb0b6'; font(x, 500, 48); x.fillText(r[0], 32, y + 82); x.fillStyle = PAPER; font(x, 600, 74); x.fillText(r[1], 250, y + 90); x.fillStyle = '#ffb35a'; x.textAlign = 'right'; x.fillText(r[2], w - 32, y + 90); x.textAlign = 'left'; }); }); }
  for (const t of trains) { const s = t.s, a = s.at !== undefined ? PLAT[s.at].name + ' Central' : 'Next stop ' + PLAT[s.to].name, q = s.at !== undefined ? s.left > 1.4 ? 'Doors close in ' + Math.ceil(s.left - 1.4) + ' s' : 'Doors closing' : Math.ceil(s.left) + ' s'; disp.train[t.k].draw(a + q, (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.fillStyle = PAPER; font(x, 600, 60); x.fillText(a, 28, 68); x.fillStyle = '#ffb35a'; font(x, 500, 52); x.fillText(q, 28, 134); }); }
}
/** The parcel stays out of sight until asked for; it peeks out for news. */
let parcelOut = false, parcelT = 0, parcelK = 0;
function toggleParcel() { if (parcelT > 0) { parcelT = 0; parcelOut = false; } else parcelOut = !parcelOut; if (parcelOut && game.map) toggleMap(); sound.burst(600, .15, .12); }
let mapT = 0;
function stepProps(dt) {
  if (noteT > 0) noteT -= dt; drawBoards(); hover = aim(); drawLift(); atLocker(); drawTag(); mapT -= dt; if (mapT < 0 || heldMap > 0 && mapT < .8) { mapT = .2; if (game.map) drawMap(); }
  heldMap = clamp(heldMap + (game.map ? 1 : -1) * dt * 4, 0, 1); disp.dip = Math.max(0, disp.dip - dt * 1.3); const e = heldMap * heldMap * (3 - 2 * heldMap), nar = camera.aspect < 1, stow = (parcelT = Math.max(0, parcelT - dt), parcelK = clamp(parcelK + (parcelOut || parcelT > 0 ? 1 : -1) * dt * 3.2, 0, 1), 1 - parcelK * parcelK * (3 - 2 * parcelK)), bob = Math.sin(game.bt || 0) * .006 * (P.bob || 0), dip = Math.sin(Math.min(1, disp.dip) * Math.PI / 2) * .5, rd = lift.riding ? .27 : 0, w = Math.min(.34, .36 * camera.aspect * .5);
  disp.parcel.position.set(nar ? 0 : w, (nar ? -.42 : -.275) + bob - dip - rd - (e + stow) * .62, nar ? -.74 : -.66); disp.parcel.rotation.set(-.2, nar ? 0 : -.2, 0); disp.parcel.visible = e < .98 && stow < .99; hudStep(); disp.sheet.position.set(0, -.12 + bob - (1 - e) * .8, nar ? -.98 : -.6); disp.sheet.rotation.set(-.12, 0, 0); disp.sheet.visible = e > .01;
  const room = P.train || lift.riding ? game.litRoom || 0 : P.house ? P.house.rooms[Math.floor((P.y - P.house.y) / P.house.fh + .1)] || 0 : P.in ? P.in.rooms[Math.floor(P.y / FH + .1)] || 0 : 0; if (room !== disp.room) { disp.room = room; for (const m of disp.skin) { const a = m.geometry.attributes.room; a.array.fill(room); a.needsUpdate = true; } }
  camera.updateMatrixWorld(); hand.matrix.copy(camera.matrixWorld); hand.matrixWorldNeedsUpdate = true; handCam.fov = innerWidth < innerHeight ? 84 : 70; handCam.aspect = camera.aspect; handCam.updateProjectionMatrix(); handCam.position.copy(camera.position); handCam.quaternion.copy(camera.quaternion);
}
function toggleMap() { game.map = !game.map; if (game.map) { booklet.own = false; mapT = 0; drawMap(); } sound.burst(1800, .18, .12); }
// ---------- sitting: turn your back to a seat and step back into it
function* seatsNear() { for (const h of nearRooms()) if (h.spots.seats && Math.hypot(h.b.x - P.x, h.b.z - P.z) < h.b.rad + 1 && (h.house || Math.abs(h.f * FH - P.y) < 2)) yield* h.spots.seats; for (const q of PLAT) if (Math.abs(q.cx - P.x) < 95) yield* q.spots.seats; if (P.in && P.in.roofSpots?.seats) yield* P.in.roofSpots.seats; if (P.train) { const t = P.train, g = t.k ? -1 : 1; for (const [i, s] of game.TR.spots.seats.entries()) yield { ...s, x: t.x + s.x * g, z: t.z + s.z * g, y: 12, top: s.top + 12, yaw: s.yaw + (t.k ? Math.PI : 0), t, lx: s.x * g, si: i }; } }
function trySit(dx, dz) { const l = Math.hypot(dx, dz) || 1; let best = null, bd = .95; for (const s of seatsNear()) { if (Math.abs(s.y - P.y) > .35 || (s.t ? TRAIN.occ?.[s.t.k][s.si] >= crowdNow.tick - 1 : seatTaken(s))) continue; const ex = s.x - P.x, ez = s.z - P.z, d = Math.hypot(ex, ez); if (d < bd && (d < .2 || (ex * dx + ez * dz) / d / l > .8)) { best = s; bd = d; } } if (!best) return false; P.sit = best; P.back = [P.x, P.z, best.t ? best.t.x : 0]; P.sitK = 0; P.from = [P.x, P.z]; P.sitY = camera.position.y; P.hold = true; P.vx = P.vz = P.vy = 0; const want = best.yaw + Math.PI, a = Math.atan2(Math.sin(want - P.yaw), Math.cos(want - P.yaw)); P.turn = Math.abs(a) > 1.2 ? a : 0; sound.burst(220, .25, .25); return true; }
function sitting(dt, f, s) {
  const q = P.sit, t = q.t, x = t ? t.x + q.lx : q.x; P.sitK = Math.min(1, P.sitK + dt * 2.6); const e = P.sitK * P.sitK * (3 - 2 * P.sitK); if (P.turn) { const d = P.turn * Math.min(1, dt * 6); P.yaw += d; P.turn -= d; if (Math.abs(P.turn) < .01) P.turn = 0; }
  const ox = t ? t.x - P.back[2] : 0; P.x = lerp(P.from[0] + ox, x + Math.sin(q.yaw) * .06, e); P.z = lerp(P.from[1], q.z + Math.cos(q.yaw) * .06, e); P.y = q.y + .002; P.ground = true; P.bob = 0; P.fuel = Math.min(1, P.fuel + dt); camera.position.set(P.x, lerp(P.sitY, q.top + .76, e), P.z); camera.rotation.set(P.pitch, P.yaw, 0);
  if (P.hold) { if (f <= 0 && !s && !keys.Space) P.hold = false; } else if (P.sitK === 1 && (f > .3 || Math.abs(s) > .3 || keys.Space)) stand(x, ox);
}
/** Pick a free spot to stand, then let rising() carry the view there. */
function stand(x, ox) {
  const q = P.sit, c0 = [P.x, P.z], tryAt = (a, b) => { P.x = a; P.z = b; gather(); return hit(a, P.y + .02, b) < -1e8 && hit(a, P.y - .3, b) > -1e8; }; P.y = q.y + .002; const eye = camera.position.y; let ok = tryAt(P.back[0] + ox, P.back[1]);
  for (let r = .5; r < 1.5 && !ok; r += .15) for (let i = 0; i < 12 && !ok; i++) { const a = q.yaw + (i & 1 ? 1 : -1) * Math.ceil(i / 2) * .52; ok = tryAt(x + Math.sin(a) * r, q.z + Math.cos(a) * r); } if (!ok) { P.x = P.back[0] + ox; P.z = P.back[1]; }
  P.rise = { k: 0, a: c0, b: [P.x, P.z], eye, t: q.t, tx: q.t ? q.t.x : 0 }; [P.x, P.z] = c0; P.sit = null; P.held = 1; P.eye = 0; P.vx = P.vy = P.vz = 0; sound.burst(260, .2, .18);
}
/** Lean forward over the feet first, then straighten up. */
function rising(dt) {
  const r = P.rise, s = v => v * v * (3 - 2 * v); r.k = Math.min(1, r.k + dt * 1.75); const ox = r.t ? r.t.x - r.tx : 0, m = s(Math.min(1, r.k * 1.35)), u = s(clamp((r.k - .22) / .78, 0, 1)), full = P.y + 1.62; P.x = lerp(r.a[0], r.b[0], m) + ox; P.z = lerp(r.a[1], r.b[1], m); P.ground = true; P.bob = 0; if (r.t) P.train = r.t;
  camera.position.set(P.x, lerp(r.eye, full, u) - Math.sin(Math.min(1, r.k * 2.2) * Math.PI) * .07, P.z); camera.rotation.set(P.pitch - Math.sin(r.k * Math.PI) * .09, P.yaw, 0); if (r.k === 1) { P.rise = null; P.vy = 0; }
}
const hudQ = {}; function hudStep() { const el = id => hudQ[id] ??= $(id), set = (e, k, v) => { if (e[k] !== v) e[k] = v; }; set(el('#ks'), 'textContent', P.sit ? 'stand up' : 'sit'); set(el('#kb'), 'textContent', P.sit ? 'W' : 'Back into a seat'); set(el('#kq'), 'textContent', parcelOut || parcelT > 0 ? 'put parcel away' : 'parcel'); set(el('#km'), 'textContent', game.map ? 'fold map' : 'map'); el('#hud').classList.toggle('map', !!game.map); set(el('#fuel').style, 'transform', `scaleX(${P.fuel.toFixed(2)})`); el('#hud').classList.toggle('lift', !!lift.riding || lift.lobby != null || !!atDoor); set(el('#kl'), 'textContent', atDoor && !lift.riding ? `open the door (${LOCKED[atDoor.k.level].toLowerCase()})` : lift.riding ? 'press the floor you want' : 'at the lift doors to call it'); set(el('#klb'), 'textContent', lift.riding || atDoor ? 'Click or E' : 'Stand'); }
