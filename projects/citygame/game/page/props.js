// In-world displays: the parcel tag in your hand, the paper map, lift panels, departure boards. No screen overlay.
const INK = '#14181c', PAPER = '#f7f3ea', TEAL = '#0d5456', CORAL = '#e8553a';
class Display {
  constructor(w, h, em = 1, k = 1) { if (!RICH) k = Math.min(k, Math.sqrt(1.1e6 / (w * h))); /* no more points than a small screen has itself */ const c = this.c = document.createElement('canvas'); c.width = Math.round(w * k); c.height = Math.round(h * k); this.on = []; this.k = k; this.x = c.getContext('2d', { alpha: false }) /* nothing is seen through, and so nothing has to be worked out again on the way to the graphics card */; this.w = w; this.h = h; this.em = em; this.key = ''; const t = this.t = new THREE.CanvasTexture(c); t.anisotropy = 8; this.mat = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: SVS, fragmentShader: SFS, uniforms: { ...U, uT: { value: t } } }); if (LOOK.set) wear(this.mat); }
  mesh(w, h) { const s = { p: [], u: [], e: [] }; for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) { s.p.push((a - .5) * w, (b - .5) * h, 0); s.u.push(a, b); s.e.push(this.em); } const m = highUp(new THREE.Mesh(signGeo(s), this.mat)); this.on.push([m, w]); return m; }
  /** Whether anybody would notice: a new picture costs the graphics card as much as a whole frame. What hangs in the city can wait until
   *  it is looked at from near enough, and the big ones are done one at a time. What one holds or rides in is always up to date. */
  due() {
    const big = this.w * this.h * this.k * this.k > 2e5, now = performance.now(); let seen = !this.on.length; for (const [m, w] of this.on) { let o = m, out = false; for (; o.parent; o = o.parent) if (!o.visible) out = true; if (out || !o.visible) continue; if (o !== scene) return true; const e = m.matrixWorld.elements, V = VIEW9, x = e[12] - V.x, y = e[13] - V.y, z = e[14] - V.z, d = Math.hypot(x, y, z); if (d < 2) return true; if (V.e && (x * V.e[8] + y * V.e[9] + z * V.e[10] > w || w * V.points < d * 26)) continue; seen = true; break; }
    if (!seen || big && now - Display.last < 90) return false; if (big) Display.last = now; return true;
  }
  /** Redraw only when the key changes. */
  draw(key, fn) { if (key === this.key || this.key && started && !this.due()) return; this.key = key; fn(this.blank(), this.w, this.h); this.done(); }
  /** The same bit by bit, for what takes longer than a picture may: fn stops now and then, and nothing shows before it is through. */
  *slowly(key, fn) { this.key = key; yield* fn(this.blank(), this.w, this.h); this.done(); while (DRIPS.L.includes(this)) yield DRIPS; }
  blank() { const x = this.x; x.setTransform(this.k, 0, 0, this.k, 0, 0); x.textBaseline = 'alphabetic'; x.textAlign = 'left'; return x; }
  done() { if (started && this.c.width * this.c.height > 3e5) dripOn(this); else this.t.needsUpdate = true; game.drawn9 = (game.drawn9 || 0) + this.c.width * this.c.height; }
}
Display.last = 0;
// ---------- a big picture goes to the graphics card in strips, one with each picture of the city: in one go it would take longer than the city itself
const DRIPS = { L: [], c: null, x: null, size: 8e4 };
function dripOn(D) {
  const p = renderer.properties.get(D.t), g = renderer.getContext(); if (!p.__webglTexture) { // three.js can only make room for it by sending all of it
    const t = p.__webglTexture = g.createTexture(), a = renderer.extensions.get('EXT_texture_filter_anisotropic'), w = D.c.width, h = D.c.height; p.__webglInit = true; p.__version = D.t.version; renderer.state.activeTexture(g.TEXTURE0); renderer.state.bindTexture(g.TEXTURE_2D, t); g.texStorage2D(g.TEXTURE_2D, Math.floor(Math.log2(Math.max(w, h))) + 1, g.RGBA8, w, h);
    for (const [k, v] of [[g.TEXTURE_WRAP_S, g.CLAMP_TO_EDGE], [g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE], [g.TEXTURE_MAG_FILTER, g.LINEAR], [g.TEXTURE_MIN_FILTER, g.LINEAR_MIPMAP_LINEAR]]) g.texParameteri(g.TEXTURE_2D, k, v); if (a) g.texParameterf(g.TEXTURE_2D, a.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, renderer.capabilities.getMaxAnisotropy())); D.gone = false; D.t.addEventListener('dispose', () => { D.gone = true; g.deleteTexture(t); });
  } D.dripY = 0; if (!DRIPS.L.includes(D)) DRIPS.L.push(D);
}
function dripStep() {
  const S = DRIPS, D = S.L[0]; if (!D) return; if (D.gone) { S.L.shift(); return; } const g = renderer.getContext(), w = D.c.width, h = D.c.height, y = D.dripY, n = Math.min(h - y, Math.ceil(S.size / w)); if (!S.c) { S.c = document.createElement('canvas'); S.x = S.c.getContext('2d', { alpha: false }); } if (S.c.width !== w || S.c.height !== n) { S.c.width = w; S.c.height = n; }
  S.x.drawImage(D.c, 0, y, w, n, 0, 0, w, n); renderer.state.activeTexture(g.TEXTURE0); renderer.state.bindTexture(g.TEXTURE_2D, renderer.properties.get(D.t).__webglTexture); g.pixelStorei(g.UNPACK_FLIP_Y_WEBGL, true); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false); g.pixelStorei(g.UNPACK_ALIGNMENT, 4); g.texSubImage2D(g.TEXTURE_2D, 0, 0, h - y - n, g.RGBA, g.UNSIGNED_BYTE, S.c); g.pixelStorei(g.UNPACK_FLIP_Y_WEBGL, false); D.dripY += n; if (D.dripY >= h) { g.generateMipmap(g.TEXTURE_2D); S.L.shift(); }
}
const font = (x, w, s) => x.font = `${w} ${s}px Jost,Futura,sans-serif`;
function fit(x, t, w, s, max) { do font(x, w, s--); while (x.measureText(t).width > max && s > 12); }
const disp = {}; let hand, handScene, handCam, note = '', noteT = 0, heldMap = 0;
function say(t, s = 5) { note = t; noteT = s; $('#sr').textContent = t; }


function initProps() {
  disp.tag = new Display(640, 440, .9); disp.map = new Display(1600, 860, .85, 2); disp.lift = new Display(1088, 1088, 1); disp.clock = new Display(512, 256, 1.1); disp.board = PLAT.map(() => new Display(1024, 256, 1.1)); disp.train = CALLS.map(() => new Display(768, 160, 1.1));
  for (const s of SCREENS) { if (s.k === 'slab') continue; const d = s.k === 'map' || s.k === 'plan' ? drawBoardMap(s) : s.k === 'clock' ? disp.clock : s.k === 'books' ? disp.books ??= new Display(1600, 860, .85) : disp.board[s.k], m = d.mesh(s.w, s.h); m.position.set(s.x, s.y, s.z); m.rotation.y = s.r * Math.PI / 2; scene.add(m); }
  for (const t of trains) for (const s of [-1, 1]) { const m = disp.train[t.k].mesh(2.0, .42); m.position.set(s * 23.42, 2.2, 0); m.rotation.y = -s * Math.PI / 2; t.g.add(m); }
  disp.lift.mat.defines = { RIGID: 1 }; const pm = disp.liftMesh = disp.lift.mesh(1.36, 1.36); pm.position.set(-1.062, 1.42, -.42); pm.rotation.y = Math.PI / 2; carMesh.add(pm); disp.over = new Display(320, 120, 1.2); disp.over.mat.defines = { RIGID: 1 }; const om = disp.overMesh = disp.over.mesh(.44, .165); om.position.set(0, 2.36, -1.219); carMesh.add(om);
  // hands: parcel with an electronic address tag, or the folded-out map
  handScene = new THREE.Scene(); handCam = new THREE.PerspectiveCamera(70, 1, .03, 4); hand = new THREE.Group(); hand.matrixAutoUpdate = false; handScene.add(hand);
  const mk = fn => { const m = G = new Mesher(900); C = []; R = 0; T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }; fn(); const o = new THREE.Mesh(m.geo(), MAT.main); o.frustumCulled = false; return o; };
  const arm = (x, s) => { cyl(x, -.17, .03, .042, .036, .2, 0x2f7f7c, 0, 12); blob(x, .035, .0, .042, 0xc98f6c, 0, 1.05); for (let i = 0; i < 4; i++) box(x - s * .005 - .012, .0 + i * .021 - .035, -.03, x - s * .005 + .012 , .0 + i * .021 - .018, .038, 0xc98f6c, 0); };
  const parcel = disp.parcel = new THREE.Group(); parcel.add(mk(() => { box(-.2, -.13, -.26, .2, .15, 0, 0xc79a68, 0); box(-.202, -.132, -.16, .202, .152, -.11, 0xe8553a, 0); box(-.187, -.118, 0, .187, .138, .008, 0x23282e, 11); arm(.215, 1); arm(-.215, -1); })); const tg = disp.tag.mesh(.356, .2448); tg.position.set(0, .01, .011); parcel.add(tg);
  const map = disp.sheet = new THREE.Group(); map.add(mk(() => { box(-.42, -.226, -.006, .42, .226, 0, 0xf7f3ea, 0); arm(.43, 1); arm(-.43, -1); })); const ms = disp.map.mesh(.82, .4408); ms.position.z = .004; map.add(ms); hand.add(parcel, map); disp.skin = [parcel.children[0], map.children[0]]; disp.dip = 1;
}
function drawTag() {
  const j = game.job, fuel = P.fuel < .98 ? Math.ceil(P.fuel * 24) : 99, n = noteT > 0 ? note : '';
  disp.tag.draw([j.b.id, j.f, j.h ? 'h' + j.h.id : j.u.letter, fuel, n, game.done, clockText()].join('|'), (x, w, h) => {
    x.fillStyle = PAPER; x.fillRect(0, 0, w, h); x.fillStyle = CORAL; x.fillRect(0, 0, w, 48); x.fillStyle = '#fff'; font(x, 600, 28); x.fillText(`Deliver parcel ${game.done + 1} to`, 24, 34); x.textAlign = 'right'; x.fillText(clockText(), w - 24, 34); x.textAlign = 'left';
    const D2 = j.b.dist; x.fillStyle = D2.c; x.fillRect(0, 48, w, 150); symbol(x, D2.name, 88, 123, 54); x.fillStyle = '#fff'; font(x, 700, 112); const to = j.h ? adrH(j.h) : adr(j.b); fit(x, to, 700, 112, w - 188); x.fillText(to, 164, 162); x.fillStyle = INK; const up = j.h?.up, l = j.h ? (j.h.shop ? j.h.shop + ' shop' : 'House') + (up ? `, floor ${flo(up.f, j.b)}, ${up.name}` : j.f === null ? '' : ', on the roof') : `Floor ${flo(j.f, j.b)}, ${j.word} ${flo(j.f, j.b)}${j.u.letter}`; fit(x, l, 700, 60, w - 48); x.fillText(l, 24, 268); const at2 = (j.h && j.f === null ? 'by ' : '') + j.b.name; fit(x, at2, 500, 48, w - 48); x.fillText(at2, 24, 332); font(x, 500, 42); x.fillStyle = '#4a5559'; x.fillText(PLAT[j.b.p].name + ' platform', 24, 388);
    if (n) { x.fillStyle = TEAL; x.fillRect(0, 48, w, h - 48); x.fillStyle = '#fff'; font(x, 600, 46); let y = 110, s = ''; for (const q of n.split(' ')) { if (x.measureText(s + ' ' + q).width > w - 48) { x.fillText(s, 24, y); y += 56; s = q; } else s = s ? s + ' ' + q : q; } x.fillText(s, 24, y); }
    if (fuel < 99) { x.fillStyle = '#14181c33'; x.fillRect(0, h - 26, w, 26); x.fillStyle = '#ffd05a'; x.fillRect(0, h - 26, w * fuel / 24, 26); }
  });
}
// ---------- lift panel: aim at a button (or tap it) and press
const liftRows = b => { const F9 = landings(b), n = F9.length, cols = n > 13 ? 2 : 1, per = Math.ceil(n / cols), rh = Math.min(74, 920 / per), cw = 1040 / cols; return { n, cols, per, rh, cw, F9, cell: f => { const i = F9.indexOf(f); return [24 + (i / per | 0) * cw, 150 + (i % per) * rh]; } }; };
let hover = null;
function aim(nx = 0, ny = 0) { // floor under the crosshair or under a tap, in normalised device coordinates
  if (!lift.riding || game.map) return null; const m = disp.liftMesh; carMesh.updateMatrixWorld(true); camera.updateMatrixWorld(); /* the car has moved since the last picture */ const o = camera.position.clone(), d = new THREE.Vector3(nx, ny, .5).unproject(camera).sub(o).normalize(), inv = m.matrixWorld.clone().invert(); o.applyMatrix4(inv); d.transformDirection(inv); if (d.z >= -.01) return null;
  const t = -o.z / d.z, px = (o.x + d.x * t) / 1.36 + .5, py = .5 - (o.y + d.y * t) / 1.36; if (t > 3 || t < 0 || px < 0 || px > 1 || py < 0 || py > 1) return null; const L = liftRows(lift.b), X = px * 1088, Y = py * 1088, c = Math.floor((X - 24) / L.cw), r = Math.floor((Y - 150) / L.rh); if (c < 0 || c >= L.cols || r < 0 || r >= L.per) return null; return L.F9[c * L.per + r] ?? null;
}
function drawLift() {
  const b = lift.b; if (!b || !carMesh.visible) return; const j = game.job, now = clamp(Math.round(lift.y / FH), b.lo, b.hi), LIT = litFloors(), dir = lift.moving ? lift.to > now ? '▲' : lift.to < now ? '▼' : '' : '';
  disp.overMesh.position.z = b.cage ? -1.216 : -1.28; disp.over.draw(now + dir, (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.fillStyle = '#ffb35a'; x.textAlign = 'center'; font(x, 700, 96); x.fillText((dir ? dir + ' ' : '') + flo(now, b), w / 2, 95); x.textAlign = 'left'; });
  disp.lift.draw([b.id, now, lift.moving, lift.to, hover, j.b.id, j.f, liftFloor(b), ...LIT].join('|'), (x, w, h) => {
    x.fillStyle = '#2a3035'; x.fillRect(0, 0, w, h); x.fillStyle = '#0b0e10'; x.fillRect(24, 20, w - 48, 108); x.fillStyle = PAPER; fit(x, adr(b), 700, 64, 330); x.fillStyle = b.dist.c; { const w0 = x.measureText(adr(b)).width; x.beginPath(); x.roundRect(36, 30, w0 + 116, 88, 12); x.fill(); symbol(x, b.dist.name, 84, 74, 32); x.fillStyle = '#fff'; x.fillText(adr(b), 130, 97); x.fillStyle = PAPER; fit(x, b.name, 500, 38, 740 - w0 - 170); x.fillText(b.name, w0 + 172, 88); } x.fillStyle = '#ffb35a'; font(x, 700, 82); x.textAlign = 'right'; x.fillText((lift.moving ? lift.to > now ? '▲ ' : lift.to < now ? '▼ ' : '' : '') + flo(now, b), w - 48, 104); x.textAlign = 'left';
    const L = liftRows(b), r = L.rh; for (const f of L.F9) {
      const [X, Y] = L.cell(f), dest = j.b === b && j.f === f, lit = LIT.has(f), hot = hover === f; if (hot) { x.fillStyle = '#4a555d'; x.fillRect(X, Y + 1, L.cw - 8, r - 2); }
      x.beginPath(); x.arc(X + 40, Y + r / 2, r * .44, 0, 7); x.fillStyle = lit ? '#ffb35a' : hot ? '#fff' : dest ? CORAL : '#d5d9d8'; x.fill(); if (liftFloor(b) === f) { x.strokeStyle = '#ffd05a'; x.lineWidth = r * .1; x.beginPath(); x.roundRect(X + 2, Y + 3, L.cw - 14, r - 6, r * .5); x.stroke(); } x.fillStyle = dest && !lit && !hot ? '#fff' : INK; font(x, 700, r * .5); x.textAlign = 'center'; x.fillText(flo(f, b), X + 40, Y + r * .68); x.textAlign = 'left';
      const lv = b.cage ? 'open' : levelOf(b, f); if (lv !== 'open') { const k = r * .012, u = X + L.cw - 36, v = Y + r * .52; x.strokeStyle = x.fillStyle = lv === 'home' ? '#8fb8c0' : '#e07a50'; x.lineWidth = 5 * k; x.fillRect(u - 12 * k, v - 4 * k, 24 * k, 20 * k); x.beginPath(); x.arc(u, v - 5 * k, 7.5 * k, Math.PI, 0); x.stroke(); } const t = b.cage ? landingName(b, f) : typeName(floorType(b, f)) + (dest ? ' (parcel)' : linkWord(b, f)); x.fillStyle = f === now ? '#ffb35a' : PAPER; fit(x, t, 500, Math.min(38, r * .56), L.cw - 150); x.fillText(t, X + 90, Y + r * .67);
    }
  });
}
const linkWord = (b, f) => { const d = f === b.g ? [] : (b.doors[f] || []).filter(o => !o.join || o.sky); return d.some(o => o.to === 'Trains') || joinsOf(b, f).decks.includes('Station') ? ', station' : d.some(o => o.deck) ? ', ' + d.find(o => o.deck).to : d.some(o => o.to !== 'Terrace') ? ', to ' + chipsOf(joinsOf(b, f).T, b.dist, true).map(q => q[0].slice(2)).join(', ') : d.length ? ', terrace' : ''; };
// ---------- station and train displays
function drawBoards() {
  hangFloors(); boardsBelow(); dockBoard();
  disp.clock.draw(clockText(), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.fillStyle = '#ffb35a'; font(x, 700, 190); x.textAlign = 'center'; x.fillText(clockText(), w / 2, 192); });
  for (const p of PS) { const e = LINE.indexOf(p), N = CALLS.length, rows = [1, -1].map(w => { const i = w > 0 ? e : N - 1 - e, on = CALLS.slice(i + 1, w > 0 ? N / 2 : N), t = trains.find(t => t.s.i === i && t.s.at === p), v = trains[0].s, s = t?.s; return [`Track ${w > 0 ? 1 : 2}`, on.length ? on.map(o => PLAT[o].name).join(', ') : 'Trains end here', s ? on.length ? s.left > 2 ? 'Boarding' : 'Closing' : 'All off' : Math.ceil(v.left) + ' s', !!s]; });
    disp.board[p].draw(rows.join('|'), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); rows.forEach((r, i) => { const y = i * 128; if (i) { x.fillStyle = '#39424c'; x.fillRect(24, y - 1, w - 48, 3); } x.fillStyle = '#9fb0b6'; font(x, 500, 48); x.fillText(r[0], 32, y + 82); x.fillStyle = PAPER; fit(x, r[1], 600, 74, w - 640); x.fillText(r[1], 220, y + 90); x.fillStyle = '#ffb35a'; x.textAlign = 'right'; x.fillText(r[2], w - 32, y + 90); x.textAlign = 'left'; }); }); }
  for (const t of trains) { if (Math.abs(t.x - P.x) > 60) continue; const s = t.s, a = s.at !== undefined ? PLAT[s.at].name + ' Central' : s.across ? 'Changing tracks' : 'Next stop ' + PLAT[s.to].name, q = s.at !== undefined && s.last ? 'This train ends here' : s.at !== undefined ? s.left > 1.4 ? 'Doors close in ' + Math.ceil(s.left - 1.4) + ' s' : 'Doors closing' : Math.ceil(s.left) + ' s'; disp.train[t.k].draw(a + q, (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.fillStyle = PAPER; font(x, 600, 60); x.fillText(a, 28, 68); x.fillStyle = '#ffb35a'; font(x, 500, 52); x.fillText(q, 28, 134); }); }
}
/** The parcel stays out of sight until asked for; it peeks out for news. */
let parcelOut = false, parcelT = 0, parcelK = 0;
function toggleParcel() { if (parcelT > 0) { parcelT = 0; parcelOut = false; } else parcelOut = !parcelOut; if (parcelOut && game.map) toggleMap(); sound.burst(600, .15, .12); }
function news() { say('Delivered, thank you. The locker had another one to go out.', 4); disp.dip = 1; if (!parcelOut) parcelT = 5; }
let mapT = 0;
function stepProps(dt) {
  if (noteT > 0) noteT -= dt; const turn = game.brisk ? PACE.turn : -1; /* signs are painted in the turn that has least else to do, and the words along the edge are seen to thirty times a second */ if (turn < 1) DRIPS.L.length ? dripStep() : slabStep(); stepSuit(dt); hover = aim(); drawLift(); drawTag(); mapT -= dt; if (mapT < 0 || heldMap > 0 && mapT < .8) { mapT = .2; if (game.map) drawMap(); }
  heldMap = clamp(heldMap + (game.map ? 1 : -1) * dt * 4, 0, 1); disp.dip = Math.max(0, disp.dip - dt * 1.3); const e = heldMap * heldMap * (3 - 2 * heldMap), nar = camera.aspect < 1, stow = (parcelT = Math.max(0, parcelT - dt), parcelK = clamp(parcelK + (parcelOut || parcelT > 0 ? 1 : -1) * dt * 3.2, 0, 1), 1 - parcelK * parcelK * (3 - 2 * parcelK)), bob = Math.sin(game.bt || 0) * .006 * (P.bob || 0), dip = Math.sin(Math.min(1, disp.dip) * Math.PI / 2) * .5, rd = lift.riding ? .27 : 0, w = Math.min(.34, .36 * camera.aspect * .5);
  disp.parcel.position.set(nar ? 0 : w, (nar ? -.42 : -.275) + bob - dip - rd - (e + stow) * .62, nar ? -.74 : -.66); disp.parcel.rotation.set(-.2, nar ? 0 : -.2, 0); disp.parcel.visible = e < .98 && stow < .99; if (turn < 0 || turn === 3) hudStep(); disp.sheet.position.set(0, -.12 + bob - (1 - e) * .8, nar ? -.98 : -.6); disp.sheet.rotation.set(-.12, 0, 0); disp.sheet.visible = e > .01;
  const room = P.train || lift.riding ? game.litRoom || 0 : P.house ? P.house.rooms[Math.floor((P.y - P.house.y) / P.house.fh + .1)] || 0 : P.in ? P.in.rooms[Math.floor(P.y / FH + .1)] || 0 : P.air?.room || 0; if (room !== disp.room) { disp.room = room; for (const m of disp.skin) { const a = m.geometry.attributes.room; a.array.fill(room); a.needsUpdate = true; } }
  camera.updateMatrixWorld(); hand.matrix.copy(camera.matrixWorld); hand.matrixWorldNeedsUpdate = true; handCam.fov = innerWidth < innerHeight ? 84 : 70; handCam.aspect = camera.aspect; handCam.updateProjectionMatrix(); handCam.position.copy(camera.position); handCam.quaternion.copy(camera.quaternion);
}
function toggleMap() { game.map = !game.map; if (game.map) { booklet.own = false; mapT = 0; drawMap(); } sound.burst(1800, .18, .12); }
const hudQ = {};
/** The dot in the middle of the picture: only while the mouse looks around, with a ring when a click would do something. */
function aimStep(can) { const e = hudQ['#aim'] ??= $('#aim'), no = !started || !locked() || paused || !!bench || !!game.map || insp.on; if (e.hidden !== no) e.hidden = no; if (!no && can !== e.can) e.classList.toggle('can', e.can = can); }
function hudStep() { const hb = hintBelow() || hintHands(); aimStep(!!(hover !== null || atDoor || hb || faced())); const el = id => hudQ[id] ??= $(id), set = (e, k, v) => { if (e[k] !== v) e[k] = v; }; set(el('#grab'), 'hidden', TOUCH || locked() || !!bench); set(el('#ks'), 'textContent', P.sit ? 'stand up' : 'sit'); set(el('#kb'), 'textContent', P.sit ? 'W' : 'Back into a seat'); set(el('#kq'), 'textContent', parcelOut || parcelT > 0 ? 'put parcel away' : 'parcel'); set(el('#km'), 'textContent', game.map ? 'fold map' : 'map'); set(el('#kr'), 'textContent', guide.on ? 'stop showing the way' : `show the way to ${goalNow().k === 'parcel' || goalNow().k === 'step' ? 'the parcel’s address' : goalNow().name}`); set(el('#kh'), 'textContent', guide.home ? 'unpin home' : 'pin home'); el('#hud').classList.toggle('map', !!game.map); set(el('#fuel').style, 'transform', `scaleX(${P.fuel.toFixed(2)})`); el('#hud').classList.toggle('lift', !!lift.riding || lift.lobby != null || !!atDoor || !!hb); set(el('#kl'), 'textContent', hb || (atDoor && !lift.riding ? `open the door (${LOCKED[atDoor.k.level].toLowerCase()})` : lift.riding ? 'press the floor you want' : 'at the lift doors to call it')); set(el('#kf'), 'hidden', mine.what !== 'fruit' && mine.what !== 'meal'); set(el('#klb'), 'textContent', lift.riding || atDoor || hb ? 'Click or E' : 'Stand'); }
