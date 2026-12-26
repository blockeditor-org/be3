// The player's own hands: taking things, carrying them, setting them down, giving them to people and helping at a workbench. Whatever
// is taken comes out of the same accounts everybody lives from, so the city's books still add up.
const PURSE = 12; // coins from the city to begin with
const mine = { what: null, n: 0, th: null, tag: '', k: 0, from: null, bite: 0, aim: null, poke: 0, at: [0, 0, 0], work: null }, LEFT9 = [], FLYING = [];
/** Hands over something that is not in anybody's plan for the day. */
function slip(a, b, n) { for (const [q, m] of [[a, -n], [b, n]]) { q.mine = (q.mine || 0) + m; const k = CLASS[q.cls] ??= { ev: [], n0: 0, t: null, v: null }; k.mine = (k.mine || 0) + m; } }
const has = (a, n = 1) => level(a) >= n, tellOf = (what, n, th) => what === 'crate' ? `crate with ${n} pieces of fruit` : what === 'peel' ? 'fruit peel' : what === 'item' ? th[1] : what === 'meal' ? 'plate of food' : 'piece of fruit';
/** Where a piece of food comes from: who picked it and who brought it. */
function historyOf(o) {
  const L = o?.brought; if (!L?.length) return 'Picked today'; let b = null, bd = 1e9; for (const q of L) { const d = mod(clk - q.t); if (d < bd) { bd = d; b = q; } } const g = b.farm.crew.filter(c => c.picked).sort((a, c) => c.picked - a.picked)[(o.id + Math.floor(clk / 40)) % Math.max(1, b.farm.crew.filter(c => c.picked).length)];
  return `Picked by ${g ? g.name : 'the growers'}, brought by ${b.c.name} at ${clockText(b.t)}`;
}
// ---------- what is in front of the hands
const eyeRay = () => { const c = Math.cos(P.pitch); return [camera.position.x, camera.position.y, camera.position.z, -Math.sin(P.yaw) * c, Math.sin(P.pitch), -Math.cos(P.yaw) * c]; };
/** How far along the view and how far beside it a point lies; null when it is out of reach. */
function reachOf(E, x, y, z, far, wide) { const X = x - E[0], Y = y - E[1], Z = z - E[2], k = X * E[3] + Y * E[4] + Z * E[5]; if (k < .15 || k > far) return null; const w = Math.hypot(X - E[3] * k, Y - E[4] * k, Z - E[5] * k); return w < wide ? w + k * .03 : null; }
function* goodsNear() {
  for (const c of nearRooms()) { const L = c.spots.goods, pl = c.pl || c.house?.pl; if (L && pl?.slots.goods) for (let i = 0; i < L.length; i++) if (Math.abs(L[i].x - P.x) < 3 && Math.abs(L[i].z - P.z) < 3 && Math.abs(L[i].y - P.y) < 3) yield [L[i], pl.slots.goods[i]]; }
  for (const q of PLAT) if (Math.abs(q.cx - P.x) < 170) for (const g of q.spots.goods || []) if (Math.abs(g.x - P.x) < 3 && Math.abs(g.z - P.z) < 3 && Math.abs(g.y - P.y) < 3) yield [g, g];
}
/** The person in front of the player, awake or not. */
function personAhead(far = 3.6) {
  const N = crowdNow.seen, E = eyeRay(); let best = null, bd = far; for (let i = 0; i < N.length; i += 4) { const x = N[i + 1] - E[0], y = N[i + 2] + 1.3 * N[i].h - E[1], z = N[i + 3] - E[2], k = x * E[3] + y * E[4] + z * E[5]; if (k < .2 || k > bd) continue; if (Math.hypot(x - E[3] * k, z - E[5] * k) < .42 && Math.abs(y - E[4] * k) < .95) { bd = k; best = N[i]; } } return best;
}
const awake9 = c => c.segs[c.i].act !== 'asleep', keeps = c => { const q = c.segs[c.i]; return !q.a && q.s.o && q.s === q.s.o.staff ? q.s.o : null; };
/** What a press would do now: { do, say, … }. */
function lookAhead() {
  if (!ME.paid && game.city) { ME.paid = 1; slip(game.city, ME.w, PURSE); } if (P.hull || lift.riding || game.map || bench) return null; const E = eyeRay(), who = personAhead(2.6), shop = who && keeps(who); let best = null, bd = 1;
  if (mine.what) {
    if (who && awake9(who) && !who.baby) {
      if (mine.what === 'crate') { if (shop?.f && shop.food) return { do: 'deliver', o: shop, c: who, say: `hand over the crate for ${Math.min(mine.n, level(shop.m))} coins` }; }
      else if (mine.what === 'peel') { if (shop?.s && shop.food) return { do: 'scrap', to: shop.s, c: who, say: 'hand in the peel for compost' }; }
      else if (who.f && !(who.gift > game.time)) return { do: 'give', c: who, say: `give ${who.name.split(' ')[0]} the ${mine.what === 'meal' ? 'food' : 'fruit'}` };
    }
    for (const [g, s] of goodsNear()) { if (s.k === 'crate' && s.farm && mine.what !== 'meal' && mine.what !== 'fruit') { const w = reachOf(E, g.x, g.y + .15, g.z, 2.5, .35); if (w !== null && w < bd) { bd = w; best = mine.what === 'crate' ? { do: 'unload', farm: s.farm, g, say: 'put the crate back' } : { do: 'scrap', to: s.farm.s, g, say: 'put the peel in the compost' }; } } }
    if (best) return best; const h = P.train ? null : flatAhead(E); return h ? { do: 'put', at: h, say: `put the ${mine.what === 'crate' ? 'crate' : mine.what === 'peel' ? 'peel' : mine.what === 'meal' ? 'food' : 'fruit'} down` } : null;
  }
  const box = switchAhead(E); if (box) return box;
  for (const L of LEFT9) { const w = reachOf(E, L.x, L.y + .06, L.z, 2.6, L.what === 'crate' ? .3 : .13); if (w !== null && w < bd) { bd = w; best = { do: 'take', loose: L, say: `take the ${tellOf(L.what, L.n)}` }; } }
  for (const [g, s] of goodsNear()) {
    if (s.k === 'show' && s.o?.food && s.o.f && s.i < level(s.o.f)) { const w = reachOf(E, g.x, g.y, g.z, 2.3, .12); if (w === null || w >= bd) continue; const c = s.o.cafe ? 4 : 2; bd = w; best = has(ME.w, c) ? { do: 'buy', o: s.o, g, cost: c, say: `take one for ${c} coins (you have ${level(ME.w)})` } : { do: null, say: `${c} coins, and you have ${level(ME.w)}` }; }
    else if (s.k === 'plant' && s.crop && ripeOf(s) > .8) { const w = reachOf(E, g.x, g.y, g.z, 2.3, .13); if (w === null || w >= bd) continue; const f = farmOf(s); if (!f || !has(f.s)) continue; bd = w; best = { do: 'pick', s, g, farm: f, say: 'pick one' }; }
    else if (s.k === 'crate' && s.farm && has(s.farm.f, 8)) { const w = reachOf(E, g.x, g.y + .15, g.z, 2.4, .28); if (w === null || w >= bd) continue; bd = w; best = { do: 'lift', farm: s.farm, g, say: 'carry this crate to a shop' }; }
    else if (s.k === 'worn' && s.o?.th && !s.o.th[2] && s.c < level(s.o.b)) { const w = reachOf(E, g.x, g.y + .05, g.z, 2.3, .16); if (w === null || w >= bd) continue; bd = w; const k = mine.work?.s === s ? mine.work.n : 0; best = { do: 'mend', s, g, o: s.o, say: k ? `keep going (${k} of 6)` : `help: this ${s.o.th[1]} has to be ${s.o.th[8]}` }; }
  }
  return best || (mine.poke || who || atDoor || hintBelow() ? null : fixtureAhead(E));
}
const farmOf = s => s.farm9 ??= FARMS.find(f => f.pl.slots.goods?.includes(s)) || 0;
/** How ripe a plant is, from 0 to 1, also after the player has picked it. */
function ripeOf(s) { const a = mod(clk - s.t); if (s.got !== undefined) { const b = mod(clk - s.got); if (b <= a) return b / DAYS; s.got = undefined; } return a / DAYS; }
/** A level place in front of the player where something can be set down. */
function flatAhead(E) {
  const o = new THREE.Vector3(E[0], E[1], E[2]), d = new THREE.Vector3(E[3], E[4], E[5]), h = castRay(o, d, 2.7); if (!h) return null; const I = h.g.index ? h.g.index.array : null, A = h.g.attributes.position.array, v = [0, 1, 2].map(k => { const i = (I ? I[h.i + k] : h.i + k) * 3; return new THREE.Vector3(A[i], A[i + 1], A[i + 2]).applyMatrix4(h.m.matrixWorld); });
  const n = v[1].clone().sub(v[0]).cross(v[2].clone().sub(v[0])).normalize(); if (n.y < .97) return null; return [E[0] + E[3] * h.t, E[1] + E[4] * h.t + .004, E[2] + E[5] * h.t];
}
// ---------- doing it
function takeUp(what, n, from, tag, th = null) { mine.what = what; mine.n = n; mine.th = th; mine.k = 0; mine.from = from; mine.tag = tag; mine.bite = 0; sound.burst(what === 'crate' ? 240 : 900, .12, .16); }
function letGo(to, then) { FLYING.push({ what: mine.what, n: mine.n, th: mine.th, a: holdAt(), b: to, k: 0, yaw: P.yaw, then }); mine.what = null; mine.tag = ''; }
/** Reaches out to a place with the free hand, to press or knock on something. */
function pokeAt(x, y, z) { mine.poke = 1; mine.at = [x, y, z]; }
const handsOf = c => { const N = crowdNow.seen, i = N.indexOf(c); return i < 0 ? holdAt() : [N[i + 1] + (P.x - N[i + 1]) * .22, N[i + 2] + 1.12 * c.h, N[i + 3] + (P.z - N[i + 3]) * .22]; };
function answer(c, text) { talk = { c, t: 6, say: text }; sound.tone(c.seed > 100 ? 520 : 240 + c.seed * 1.6, .16, .1); }
function myHands() {
  const a = lookAhead(); if (!a) return false; if (!a.do) { sound.tone(180, .15, .1); return true; }
  const at = a.g && [a.g.x, a.g.y, a.g.z];
  if (a.do === 'take') { const L = a.loose; LEFT9.splice(LEFT9.indexOf(L), 1); takeUp(L.what, L.n, [L.x, L.y, L.z], L.tag, L.th); }
  else if (a.do === 'buy') { slip(ME.w, a.o.m, a.cost); slip(a.o.f, ME.f, 1); takeUp(a.o.cafe ? 'meal' : 'fruit', 1, at, historyOf(a.o)); const c = a.o.crew.find(c => keeps(c) === a.o && crowdNow.seen.includes(c)); if (c) { answer(c, `That is ${a.cost} coins, thank you.`); c.gift = game.time + 1.6; } shelfT.t = 0; }
  else if (a.do === 'pick') { slip(a.farm.s, game.soil, 1); slip(game.soil, ME.f, 1); a.s.got = clk; takeUp('fruit', 1, at, `Picked by you at ${clockText()}`); shelfT.t = 0; }
  else if (a.do === 'lift') { const n = Math.min(24, level(a.farm.f)); slip(a.farm.f, ME.f, n); takeUp('crate', n, at, 'For any food shop, a coin a piece'); shelfT.t = 0; }
  else if (a.do === 'unload') { const f = a.farm, n = mine.n; letGo(at, () => { slip(ME.f, f.f, n); shelfT.t = 0; }); }
  else if (a.do === 'deliver') { const n = mine.n, o = a.o, pay = Math.min(n, level(o.m)); a.c.gift = game.time + 2; letGo(handsOf(a.c), () => { slip(ME.f, o.f, n); slip(o.m, ME.w, pay); shelfT.t = 0; answer(a.c, `${n} pieces, just in time. Here are ${pay} coins for you.`); sound.tone(990, .1, .1); }); }
  else if (a.do === 'scrap') { const to = a.to, c = a.c; if (c) c.gift = game.time + 1.6; letGo(c ? handsOf(c) : at, () => { slip(ME.s, to, 1); shelfT.t = 0; if (c) answer(c, 'That goes back to the farms. Thank you.'); }); }
  else if (a.do === 'give') { const c = a.c; c.gift = game.time + 1.6; letGo(handsOf(c), () => { slip(ME.f, c.f, 1); FED.push({ c, t: clk + 14 }); answer(c, ['For me? That is kind of you.', 'Oh, thank you! I was getting hungry.', 'Thank you. I will eat it on the way.', 'You shouldn’t have. Thank you.'][c.id % 4]); }); }
  else if (a.do === 'put') { const { what, n, th, tag } = mine, [x, y, z] = a.at, yaw = P.yaw, room = disp.room || 0; letGo(a.at, () => { LEFT9.push({ what, n, th, tag, x, y, z, yaw, room }); sound.burst(180, .1, .2); }); }
  else if (a.do === 'use') runFixture(a);
  else if (a.do === 'switch') { pokeAt(...at); throwSwitch(a.pl); }
  else if (a.do === 'mend') mend(a); return true;
}
/** Six strokes and it is as good as new. */
function mend({ s, g, o }) { const w = mine.work?.s === s ? mine.work : mine.work = { s, n: 0 }; w.n++; pokeAt(g.x, g.y + .06, g.z); mine.tool = 1; sound.tone(1500 + w.n * 60, .06, .1); sound.burst(1900, .06, .2); if (w.n < 6) return; mine.work = null; slip(o.b, o.g, 1); const pay = Math.min(3, level(o.m)); slip(o.m, ME.w, pay); sound.chord(); shelfT.t = 0; const c = o.crew.find(c => keeps(c) === o && crowdNow.seen.includes(c)); if (c) answer(c, `Look at that, ${o.th[8]} and ready to go. ${pay} coins for your help.`); }
/** Bites into what is held. */
function eat() { if (mine.what !== 'fruit' && mine.what !== 'meal' || mine.bite) return false; mine.bite = 1e-6; return true; }
const FED = []; // people who eat what they were given
// ---------- drawing it
const camAt = (r, u, f) => { const cy = Math.cos(P.yaw), sy = Math.sin(P.yaw), cp = Math.cos(P.pitch), sp = Math.sin(P.pitch), F = f * cp - u * sp, U = f * sp + u * cp; return [camera.position.x + cy * r - sy * F, camera.position.y + U, camera.position.z - sy * r - cy * F]; };
/** Where the hands hold what they hold, seen from the eyes. */
function holdAt() { const bob = Math.sin(game.bt || 0) * .008 * (P.bob || 0), n = camera.aspect < 1 ? .55 : 1; if (mine.what === 'crate') { const c = Math.cos(P.yaw), s = Math.sin(P.yaw); return [camera.position.x - s * .5, camera.position.y - .56 + bob, camera.position.z - c * .5]; } const e = mine.bite ? Math.sin(Math.min(1, mine.bite * 3 % 1 * 1.15) * Math.PI) : 0; return camAt(lerp(.2, .03, e) * n, lerp(-.2, -.12, e) + bob, lerp(.46, .3, e)); }
const LIMB = new Float32Array(12);
/** A forearm and a hand, from below the picture to a point. */
function limb(from, to, room) { const L = limb.c ??= { sleeve: outfit(SELF, false).top ?? 0x35607a, skin: traits(SELF).skin }; let x = to[0] - from[0], y = to[1] - from[1], z = to[2] - from[2]; const l = Math.hypot(x, y, z) || 1; x /= l; y /= l; z /= l; const c = Math.cos(P.yaw), s = Math.sin(P.yaw), H = LIMB; H[0] = to[0]; H[1] = to[1]; H[2] = to[2]; H[3] = c; H[4] = 0; H[5] = -s; H[9] = x; H[10] = y; H[11] = z; H[6] = y * H[5] - z * H[4]; H[7] = z * H[3] - x * H[5]; H[8] = x * H[4] - y * H[3]; const v = Math.hypot(H[6], H[7], H[8]) || 1; H[6] /= v; H[7] /= v; H[8] /= v; pbox(H, 0, -.035, -.05, .075, .05, .1, L.skin, 0, room); pbox(H, 0, -.045, -.1 - (l - .1) / 2, .09, .085, Math.max(.05, l - .1), L.sleeve, 4, room); }
function drawMine(what, n, th, x, y, z, yaw, room, bite = 0) {
  if (what === 'crate') crateAt(x, y, z, yaw, n / 24, 0, room, .9); else if (what === 'fruit') { ball(x, y + .055, z, .058 * (1 - bite * .5), RIPE[0], room); } else if (what === 'peel') brick(x, y, z, yaw, .07, .025, .05, PEEL, 0, room); else if (what === 'meal') dish(flat(x, y, z, yaw), 1 - bite, SELF, room); else if (what === 'item') wornThing(flat(x, y, z, yaw), room, th, true);
}
/** Called while the loose goods of the city are laid out: what the player has left lying about. */
function looseThings(cx, cz) { for (const L of LEFT9) if ((L.x - cx) ** 2 + (L.z - cz) ** 2 < 1200) drawMine(L.what, L.n, L.th, L.x, L.y, L.z, L.yaw, L.room); }
/** Every frame, after the goods: arms, what they hold, and what is on its way out of them. */
function drawMyHands(dt) {
  const room = disp.room || 0; mine.k = Math.min(1, mine.k + dt * 2.6); const ease = k => k * k * (3 - 2 * k), S = [.24, -.52, .1];
  for (let i = FLYING.length - 1; i >= 0; i--) { const f = FLYING[i]; f.k += dt * 2.8; const k = ease(Math.min(1, f.k)), p = f.a.map((v, j) => lerp(v, f.b[j], k)); p[1] += Math.sin(k * Math.PI) * .05; drawMine(f.what, f.n, f.th, ...p, f.yaw, room); if (f.k < 1) reachWith(f.what, p, room, S); else { FLYING.splice(i, 1); f.then(); } }
  if (mine.poke > 0) { mine.poke = Math.max(0, mine.poke - dt * (mine.tool ? 3.4 : 2.4)); const e = Math.sin(Math.min(1, (1 - mine.poke) * 1.3) * Math.PI), a = camAt(.22, -.42, .25), d = Math.hypot(...mine.at.map((v, j) => v - camera.position.getComponent(j))), far = Math.min(1, .62 / d), b = mine.at.map((v, j) => lerp(camera.position.getComponent(j), v, far)), p = a.map((v, j) => lerp(v, b[j], Math.max(0, e))); limb(camAt(...S), p, room); if (mine.tool) { const H = LIMB; pbox(H, 0, -.03, .06, .02, .02, .2, WOODEN, 3, room); pbox(H, 0, -.06, .15, .035, .09, .035, STEEL, 11, room); } if (!mine.poke) mine.tool = 0; }
  if (mine.what) {
    if (mine.bite) { mine.bite += dt / 2.6; const n = Math.floor(mine.bite * 3); if (n !== mine.bites) { mine.bites = n; sound.burst(1500, .1, .2); } if (mine.bite >= 1) { mine.bite = 0; slip(ME.f, ME.s, 1); mine.what = 'peel'; mine.tag = 'A farm or any food shop takes it for compost'; } }
    const h = holdAt(), k = ease(mine.k), p = mine.from ? h.map((v, j) => lerp(mine.from[j], v, k)) : h; if (mine.what === 'crate') { const c = Math.cos(P.yaw), s = Math.sin(P.yaw); for (const g of [-1, 1]) limb([camera.position.x + c * g * .3 + s * .1, camera.position.y - .5, camera.position.z - s * g * .3 + c * .1], [p[0] + c * g * .235, p[1] + .12, p[2] - s * g * .235], room); } else reachWith(mine.what, p, room, S); drawMine(mine.what, mine.n, mine.th, ...p, P.yaw, room, mine.bite); }
  runFixtures(dt); drawTag9(); for (let i = FED.length - 1; i >= 0; i--) if (mod(clk - FED[i].t) < DAYS / 2) { const { c } = FED[i]; FED.splice(i, 1); slip(c.f, (c.home || c).s, 1); }
}
const reachWith = (what, p, room, S) => limb(camAt(...S), [p[0], p[1] - (what === 'meal' ? .01 : .012), p[2]], room);
/** The paper tag on what is held says where it has been. */
function drawTag9() {
  const d = disp.tag9 ??= (() => { const q = new Display(620, 200, .9); q.m = q.mesh(.155, .05); q.m.frustumCulled = false; scene.add(q.m); return q; })(), on = !!mine.what && !!mine.tag && mine.k >= 1 && !mine.bite && !P.train; d.m.visible = on; if (!on) return; const c = mine.what === 'crate', p = c ? [camera.position.x - Math.sin(P.yaw) * .39, camera.position.y - .4, camera.position.z - Math.cos(P.yaw) * .39] : camAt(.31, -.12, .44); d.m.position.set(...p); d.m.quaternion.copy(camera.quaternion);
  d.draw(mine.tag, (x, w, h) => { x.fillStyle = PAPER; x.fillRect(0, 0, w, h); x.fillStyle = INK; const W = mine.tag.split(' '), half = mine.tag.length / 2; let a = '', b = ''; for (const v of W) if (!b && (a + v).length < half + 4) a += v + ' '; else b += v + ' '; fit(x, a, 600, 52, w - 50); x.fillText(a, 25, 85); fit(x, b, 600, 52, w - 50); x.fillText(b, 25, 155); });
}
/** What the line at the bottom should offer. Looked up a few times a second. */
function hintHands(dt = .016) { mine.t = (mine.t || 0) - dt; if (mine.t <= 0) { mine.t = .12; mine.aim = lookAhead(); } return mine.aim?.say || ''; }
/** Somebody takes something from the player's hands: 0 before and after, 1 when their hand is fully out. */
function takingFrom(c, x, y, z, yaw) { const e = Math.sin(clamp((c.gift - game.time) / 1.6, 0, 1) * Math.PI), dx = P.x - x, dz = P.z - z, cs = Math.cos(yaw), sn = Math.sin(yaw), l = Math.hypot(dx, dz) || 1, u = (dx * cs - dz * sn) / l, v = (dx * sn + dz * cs) / l; if (v < .1) return false; for (let i = 4; i < 8; i++) OLD[i] = TARGET[i]; handTo(c, 0, u * .5, v * .5, 1.14 * tall(c), { still: 1 }); for (let i = 4; i < 8; i++) TARGET[i] = lerp(OLD[i], TARGET[i], e); watch(c, u, v, 1.4); TARGET[19] = 1; return true; }
// ---------- switch boxes: one on every floor of a tower, beside the plan of the building
const BOX9 = { x: -1.08, y: 1.2, z: .99, w: .34, h: .5 };
const boxAt = (b, f) => { const [x, z] = toW(b.F, BOX9.x, BOX9.z); return [x, f * FH + BOX9.y, z]; };
/** The box in front of the player, if there is one. */
function switchAhead(E) { const b = P.in; if (!b) return null; const f = Math.floor(P.y / FH + .1); if (!isNet(b, f)) return null; const [x, y, z] = boxAt(b, f), w = reachOf(E, x, y, z, 2.2, .24); if (w === null) return null; const pl = live.get(b.id * 64 + f + 16)?.pl; return pl ? { do: 'switch', pl, w, g: { x, y, z }, say: isOff(pl) ? 'switch the floor back on' : 'switch off this floor' } : null; }
function throwSwitch(pl) {
  const off = isOff(pl); if (off) POWER.off.delete(pl); else POWER.off.set(pl, game.time + 75); sound.tone(off ? 160 : 110, .5, .2); sound.burst(700, .08, .3); if (off) return; const N = crowdNow.seen; for (let i = 0; i < N.length; i += 4) { const c = N[i], q = c.segs[c.i]; if (!q.a && q.s.pl === pl && awake9(c) && !c.baby) { answer(c, ['Hey! Who turned the lights off?', 'Not again. Is it the switch?', 'I can’t see a thing. Could you turn that back on?'][c.id % 3]); break; } }
}
function drawBoxes(cx, cy, cz) {
  let best = null, bd = 9; for (const h of live.values()) { if (!h.b || h.house || !h.pl || !h.mesh.visible || h.f >= h.b.hi || !isNet(h.b, h.f)) continue; const [x, y, z] = boxAt(h.b, h.f), d = Math.hypot(x - cx, y - cy, z - cz); if (d > 22) continue; const off = isOff(h.pl), a = h.b.a + Math.PI, H = flat(x, y, z, a), r = h.rooms?.[0] || 0; pbox(H, 0, -BOX9.h / 2, -.02, BOX9.w, BOX9.h, .09, 0x8d979b, 11, r); pbox(H, 0, off ? -.15 : -.02, .05, .05, .1, .07, 0xd9472f, 0, r); pbox(H, .11, .17, .03, .035, .035, .02, off ? 0xff4a3a : 0x5fe08a, 14, r); if (d < bd) { bd = d; best = [x, y, z, a, h.pl]; } }
  const D = disp.watt ??= (() => { const q = new Display(256, 96, 1); q.m = q.mesh(.2, .075); scene.add(q.m); return q; })(); D.m.visible = !!best && POWER.use !== null; if (!D.m.visible) return; const [x, y, z, a, pl] = best, s = Math.sin(a), c = Math.cos(a), p = powerAt(); D.m.position.set(x + s * .032 - c * .04, y + .17, z + c * .032 + s * .04); D.m.rotation.y = a;
  D.draw(isOff(pl) ? 'off' : Math.round(p.full * 100) + '|' + (p.sun > p.use), (x9, w, h) => { x9.fillStyle = '#0b0e10'; x9.fillRect(0, 0, w, h); x9.fillStyle = isOff(pl) ? '#ff5a4a' : p.sun > p.use ? '#5fe08a' : '#ffb35a'; font(x9, 600, 58); x9.fillText(isOff(pl) ? 'Off' : (p.sun > p.use ? '▲ ' : '▼ ') + Math.round(p.full * 100) + ' %', 18, 68); });
}
