// How people hold themselves: twenty angles a person, worked out from what they are doing and how they are. Nobody walks or
// stands quite like anybody else, and the body follows with a little delay, so one gesture flows into the next.
//   0-3   right hip, right knee, left hip, left knee         12-15 lean forward, turn, lean sideways, metres the hips are down
//   4-7   right arm forward, out, elbow, forearm inward      16-19 head turned, nodded, tilted, smile
//   8-11  the left arm alike
const TARGET = new Float32Array(20), hash1 = n => { const s = Math.sin(n * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); };
const armR = (a, o, e, i) => { TARGET[4] = a; TARGET[5] = o; TARGET[6] = e; TARGET[7] = i; }, armL = (a, o, e, i) => { TARGET[8] = a; TARGET[9] = o; TARGET[10] = e; TARGET[11] = i; }, legsAt = (a, b, c, d) => { TARGET[0] = a; TARGET[1] = b; TARGET[2] = c; TARGET[3] = d; };
/** A person's own way of moving. */
function manner(c) {
  if (c.manner) return c.manner; const t = traits(c), r = rng(t.r2 + 3), old = clamp((t.age - 62) / 20, 0, 1), kid = 1 - t.grown;
  return c.manner = { stride: (1 + (r() - .5) * .16) * (1 - old * .2), swing: (.45 + r() * .75) * (1 - old * .4) + kid * .25, bend: .12 + r() * .4, sway: .015 + r() * .035 + kid * .02, turn: .05 + r() * .09, stoop: old * (.06 + r() * .14) + Math.max(0, t.heavy) * -.03, nod: (r() - .4) * .14, lift: .75 + r() * .4 + kid * .2, still: r(), hands: r(), cheer: r() * .7 - .1 + kid * .3, talk: r(), toe: r() };
}
/** Metres a step covers at a speed. */
const stepLen = (c, v) => Math.max(.2, traits(c).h * manner(c).stride * (v > 2.2 ? .5 + .22 * v : .4 + .235 * v));
/** Let the hips down until the lower foot is on the floor. */
const settleHips = h => { const y = (a, b) => .43 * Math.cos(a) + .47 * Math.cos(a - b); TARGET[15] = Math.max(0, .9 - Math.max(y(TARGET[0], TARGET[1]), y(TARGET[2], TARGET[3]))) * h; };
function gait(c, ph, v, m) {
  const h = traits(c).h, s = Math.sin(ph), k = Math.cos(ph), run = clamp((v - 2) / .8, 0, 1), A = Math.asin(Math.min(.82, stepLen(c, v) / (1.8 * h))) * (1 - run * .12), K = (.55 + .5 * A) * m.lift + run * .65, flex = q => { const u = Math.max(0, Math.cos(q + .45)); return .06 + .1 * run + K * u * (.45 + .55 * u); };
  legsAt(A * (s + .12 + run * .3), flex(ph), A * (-s + .12 + run * .3), flex(ph + Math.PI)); const w = A * m.swing * (1 + run * .5), e = lerp(m.bend, 1.45, run);
  armR(-s * w + .03, .06 + run * .08, e + Math.max(0, -s) * w * .7, .12 + run * .3); armL(s * w + .03, .06 + run * .08, e + Math.max(0, s) * w * .7, .12 + run * .3); TARGET[12] = m.stoop + .015 + v * .012 + run * .1; TARGET[13] = -s * m.turn * (1 + run); TARGET[14] = k * m.sway; TARGET[16] = s * m.turn * .8; TARGET[17] = m.nod - m.stoop * .8 - run * .08; TARGET[18] = -k * m.sway * .8;
  settleHips(h); if (run) TARGET[15] -= run * .05 * Math.abs(Math.sin(ph + .6)) * h;
}
/** Somebody's eyes wander: a few seconds here, a few there. */
function glance(c, t, wide = .7) { const n = Math.floor(t / 2.7 + c.id * .618), q = hash1(n + c.id * 3.3); if (q < .55) return 0; return (hash1(n * 1.7 + c.id) - .5) * 2 * wide; }
/** What goes with an activity, worked out once a stay: worth talking over, a meal, hands free all the same, a break from work, a time to be quiet. */
const DOES = { talk: 1, meal: 2, idle: 4, off: 8, quiet: 16 }, WORDS = [[/at the door|looking out|chatting|with friends|meeting|drink|air|break|lunch|supper/, 1], [/lunch|supper|breakfast|drink/, 2], [/chatting|friends|meeting|air|drink|at the door/, 4], [/break/, 8], [/school|pictures|reading/, 16]];
const doing = q => q.does ??= WORDS.reduce((m, [w, b]) => w.test(q.act || '') ? m | b : m, 0);
const roomOf = s => s.pl.ch ? s.pl.ch.spots[s.i]?.room || 0 : s.room || 0;
/** Whoever is with somebody at place s: the nearest one in the same room who is there for the same kind of reason. Looked up once in a while. */
function company(c, s) {
  if (crowdNow.tick < (c.cmpT || 0) && c.cmpS === s) return c.cmp; c.cmpT = crowdNow.tick + 40 + c.id % 23; c.cmpS = s; let best = null, bd = 2.3; const key = cellKey(s.x, s.z);
  for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (const e of CELL.get(key + a * 8192 + b) || []) { const o = e[6], q = o.segs?.[o.i]; if (!q || o === c || q.a || Math.abs(e[1] - s.y) > .8 || q.s.pl !== s.pl || q.s.u !== s.u || !(doing(q) & DOES.talk) || roomOf(q.s) !== roomOf(s)) continue; const d = Math.hypot(e[0] - s.x, e[2] - s.z) - (o.cmp === c ? .5 : 0); if (d < bd) { bd = d; best = o; c.cmpX = e[0]; c.cmpZ = e[2]; } } return c.cmp = best;
}
/** Turn the head, and a little of the body, towards a point. */
function facing(x, z, yaw, tx, tz, k = 1) { let a = Math.atan2(tx - x, tz - z) - yaw; a = Math.atan2(Math.sin(a), Math.cos(a)); const far = clamp(a, -1.5, 1.5) * k; TARGET[16] = clamp(far * .75, -1.05, 1.05); TARGET[13] = clamp(far * .25, -.35, .35); return Math.abs(a); }
/** Talking with somebody: they take turns. Whoever speaks moves the hands, the other listens. Returns how far the mouth is open. */
function converse(c, o, t, free) {
  const pair = Math.min(c.id, o.id) * 7 + Math.max(c.id, o.id), n = Math.floor(game.time / 4.3 + hash1(pair) * 9) /* one clock for both */, mine = (hash1(n + pair) < .5) === (c.id < o.id), m = manner(c), f = t * (2.3 + m.talk) + c.id; TARGET[19] = .35 + m.cheer * .5;
  if (!mine) { TARGET[17] += .1 * Math.max(0, Math.sin(t * 5.5 + c.id)) * (hash1(Math.floor(t / 1.9) + c.id) < .35 ? 1 : 0); TARGET[18] += (m.talk - .5) * .2; return 0; }
  if (free) { const kind = Math.floor(hash1(n * 3.1 + pair) * 4), a = Math.sin(f), b = Math.sin(f * 1.63 + 1), g = .5 + m.talk * .6; if (kind !== 1) armR(.45 + .22 * a * g, .14 + .12 * b, 1.35 + .3 * b * g, .25 + .3 * a); if (kind === 1 || kind === 2) armL(.45 + .2 * b * g, .16 + .1 * a, 1.3 + .3 * a * g, .3 - .25 * b); if (kind === 3) armR(.95 + .15 * a, .35, .75 + .25 * b, 0); }
  TARGET[17] += .05 * Math.sin(f * 1.1); TARGET[18] += .06 * Math.sin(f * .7); return Math.max(0, Math.sin(t * 13 + c.id) * .5 + Math.sin(t * 7.7) * .5) * .9;
}
/** What the hands do while standing around, by temper. */
function restHands(c, t, m) {
  const q = (m.hands + Math.floor(t / 23 + m.still * 5) * .37) % 1, b = Math.sin(t * .8 + c.id) * .02;
  if (q < .3) { armR(.02 + b, .07, .16, .15); armL(.03 - b, .07, .2, .15); } else if (q < .48) { armR(.34, .13, 1.62, 1.02); armL(.44, .13, 1.55, .98); } else if (q < .62) { armR(-.12, .3, .62, .55); armL(-.12, .3, .62, .55); } else if (q < .74) { armR(-.4, .14, .75, 1.5); armL(-.4, .14, .75, 1.5); } else if (q < .88) { armR(-.3, .72, 1.5, 1.35); armL(.02 + b, .07, .2, .15); } else { armR(.1, .1, 1.0, .85); armL(.1, .1, .95, .85); }
}
function standing(c, t, m) {
  const w = Math.sin(t * .31 + m.still * 9) > 0 ? 1 : -1, b = .06 + .1 * m.toe; legsAt(w > 0 ? .02 : b, w > 0 ? 0 : b * 1.9, w > 0 ? b : .02, w > 0 ? b * 1.9 : 0); TARGET[14] = w * .025; TARGET[12] = m.stoop + .01 * Math.sin(t * 1.4 + c.id); TARGET[13] = 0; TARGET[17] = m.nod - m.stoop * .8; TARGET[18] = 0; TARGET[19] = m.cheer * .4; TARGET[16] = glance(c, t); TARGET[13] = TARGET[16] * .2; restHands(c, t, m); settleHips(traits(c).h);
}
/** At work and at play, by the kind of place. True if the hands are busy. */
const BUSY_HANDS = {
  staff: (a, b) => { armR(.5 + .15 * a, .12, 1.0 + .25 * b, .35 + .2 * a); armL(.48 - .15 * b, .12, 1.05 - .2 * a, .35); TARGET[17] += .16; }, stock: (a, b) => { armR(.95 + .4 * a, .12, .5 + .2 * b, .1); armL(.95 - .3 * a, .12, .55, .1); TARGET[12] += .08 * a; }, lab: (a, b) => { armR(.62 + .1 * a, .1, 1.1 + .12 * b, .45); armL(.58, .1, 1.15 + .1 * a, .5); TARGET[17] += .32; TARGET[12] += .08; },
  farm: (a, b) => { armR(1.05 + .3 * a, .15, .6 + .25 * b, .2); armL(.95 - .25 * a, .15, .7 - .2 * b, .2); TARGET[17] += .1 * a; }, nurse: (a, b) => { armR(.6 + .15 * a, .1, .95, .35); armL(.55 - .1 * b, .1, 1.0, .35); TARGET[17] += .3; TARGET[12] += .1; }, make: (a, b, f) => { armR(1.05 + .2 * a, .12, .75 + .12 * f, .2); armL(.45, .1, 1.35, .5); TARGET[17] += .08; }, tend: (a, b) => { armR(1.15 + .2 * a, .15, .55 + .15 * b, .1); armL(.35, .1, 1.3, .55); TARGET[17] += .05 * b; },
  play: (a, b, f) => { armR(.62 + .06 * f, .08, .95 + .12 * f, .15); armL(.62 - .06 * f, .08, .95, .15); TARGET[17] += .22; TARGET[12] += .06; }, swim: a => { armR(1.25 + .5 * a, .5 - .3 * a, .4, .1); armL(1.25 + .5 * a, .5 - .3 * a, .4, .1); }, teach: (a, b) => { if (b > -.2) armR(1.5 + .2 * a, .35, .35, 0); else armR(.45 + .1 * a, .1, 1.3, .4); armL(.2, .1, .9, .6); }, buy: a => { if (a > 0) armR(.95 * a + .1, .1, .5, .15); TARGET[17] += .16; }, drop: (a, b) => { armR(.6 + .15 * a, .1, .9, .2); armL(.6 - .15 * a, .1, .9, .2); TARGET[17] += .3; },
}; BUSY_HANDS.load = BUSY_HANDS.drop; BUSY_HANDS.tray = BUSY_HANDS.order = BUSY_HANDS.buy;
/** On the railing: the forearms lie on it, however tall somebody is; now and then they stand back from it. */
function leaning(c, m) {
  const h = traits(c).h, low = clamp((LEANS + .06 + .25 * h - .93 * h) / (.43 * h), -1, 1), l = Math.min(.62, Math.acos(Math.min(.985, low))), up = h < .86 ? .5 : 0, w = m.still > .5 ? 1 : -1; legsAt(-.16, .02, -.16, .02); if (m.toe > .4) legsAt(w > 0 ? -.2 : .02, w > 0 ? .02 : .5, w > 0 ? .02 : -.2, w > 0 ? .5 : .02); TARGET[12] = l; TARGET[14] = 0; TARGET[17] = m.nod - l * .75 + (m.cheer < .2 ? .22 : 0);
  if (m.hands < .5) { armR(l + up, .1, 1.45, .75); armL(l + up + .06, .1, 1.42, .72); } else if (m.hands < .8) { armR(l + up, .3, 1.45, .3); armL(l + up, .3, 1.45, .3); } else { armR(l + up + .05, .12, 1.45, .8); armL(l + .1, .2, 2.35, .35); } settleHips(h);
}
/** Coming up to somebody they are going to sit or stand with, people raise a hand, and the other one waves back. */
function greet(c, q, hold) {
  const left = q.t1 - (c.T ?? q.t0); if (left < .9 || left > 4.6 || !q.b || !(doing(q) & DOES.talk)) return; const o = company(c, q.b); if (!o || o.segs[o.i].a) return; if (left > 1.8 && manner(c).cheer > .05) { o.hail = crowdNow.tick; if (!hold) wave(c); }
}
const wave = c => { armR(2.35, .4, .75 + .4 * Math.sin(game.time * 10 + c.id), -.2); TARGET[19] = .9; };
/** What is carried fixes the arms, whatever the rest does. */
function holding(hold, ph, moving) { if (hold === 'crate' || hold === 'basket') { armR(.25, .1, 1.15, .06); armL(.25, .1, 1.15, .06); TARGET[12] -= .05; } else if (hold === 'plate' || hold === 'dirty') { armR(.2, .08, 1.4, .35); armL(.2, .08, 1.4, .35); } else if (hold === 'bag' || hold === 'thing') armL(moving ? .06 * Math.sin(ph) : 0, .1, .08, 0); }
/** Sit down: k from 0 to 1. top: how high the seat is above the feet's floor. */
function seated(c, t, m, k, act, does, kind) {
  const h = traits(c).h, w = m.toe, a = Math.sin(t * .23 + m.still * 9) > .1; const S9 = c.segs[c.i].s; if (S9?.lies) legsAt(1.5, a ? .5 : .06, 1.5, .06); else legsAt(1.45, 1.4 + (w - .5) * .35, 1.45, 1.4 - (a ? w * .45 : 0)); for (let i = 0; i < 4; i++) TARGET[i] *= k; TARGET[15] = k * (.9 * h - .45 - .085 * h) + (1 - k) * TARGET[15]; if (h < .8) { TARGET[1] *= .85 + .12 * Math.sin(t * 3 + c.id); TARGET[3] *= .85 - .12 * Math.sin(t * 3 + c.id); }
  const f = Math.sin(t * 7 + c.id); armR(.42, .1, .95, .35); armL(.42, .1, .95, .35); TARGET[12] = m.stoop * .7 - .02;
  if (does & DOES.meal) { const u = (t * (.1 + m.talk * .05) + c.id * .37) % 1, e = Math.max(0, Math.sin(u * 6.283)) ** 3; armR(.5 + .32 * e, .16, 1.15 + 1.0 * e, .3 + .3 * e); armL(.5, .14, 1.15, .4); TARGET[12] = .1 + .06 * e; TARGET[17] += .16; }
  else if (kind === 'swing') { armR(.95, .35, 1.35, 0); armL(.95, .35, 1.35, 0); const u = Math.sin(t * 2.2 + c.id); TARGET[1] = 1 + .5 * u; TARGET[3] = 1 + .5 * u; TARGET[19] = .9; } else if (act === 'at work' || act === 'at school' || kind === 'desk') { if (act === 'at school') { armR(.55 + .03 * f, .12, 1.15, .42); armL(.5, .16, 1.2, .5); TARGET[12] = .16; TARGET[17] += hash1(Math.floor(t / 6) + c.id) < .4 ? -.1 : .3; if (hash1(Math.floor(t / 9) * 3.7 + c.id) < .04) armR(2.75, .1, .2, 0); } else { armR(.52, .08, 1.16 + .05 * f, .22); armL(.52, .08, 1.16 - .05 * f, .22); TARGET[12] += .05; TARGET[17] += .08; } }
  else if (act === 'reading') { armR(.36, .06, 1.42, .3); armL(.36, .06, 1.42, .3); TARGET[17] = .42; TARGET[16] = 0; } else if (act === 'at the pictures' || act === 'relaxing at home' || act === 'resting') { TARGET[12] = -.12; TARGET[16] *= .4; if (m.hands < .4) { armR(.3, .1, 1.5, .95); armL(.4, .1, 1.45, .95); } else { armR(.35, .16, .85, .3); armL(.3, .2, .9, .4); } } else if (m.hands < .3) { TARGET[12] = .32; TARGET[17] -= .2; armR(.75, .08, .9, .35); armL(.75, .08, .9, .35); } else if (m.hands > .75) { armR(.36, .1, 1.4, .8); armL(.42, .1, 1.35, .8); }
  if (S9?.lies) { TARGET[12] = -.62 * k; TARGET[17] = .3; if (act !== 'reading') { armR(.12, .16, .5, .2); armL(.12, .16, .5, .2); } } // on a lounger: leaning back, the legs out in front
}
/** How far a pose moves towards its target in so much time: legs walking and standing, arms walking and else, head. There are only a few different steps a frame. */
const EASES = []; function easing(dt) { for (const e of EASES) if (e[5] === dt) return e; const e = [24, 9, 14, 8, 4.5].map(k => 1 - Math.exp(-dt * k)); e.push(dt); EASES.unshift(e); EASES.length = Math.min(EASES.length, 4); return e; }
/** Work out the pose of one person and leave it in c.pose. amp: metres a second on foot, 0 standing, to -1 sitting down, to -2 lying down. Returns how far the mouth is open. */
function gesture(c, hold, x, y, z, yaw, ph, amp, dt, far) {
  const t = game.time + c.id * 1.31, m = manner(c), q = c.segs[c.i], act = q.a ? '' : q.act || '' /* on the way, what they will do there is not yet done */, does = q.a ? 0 : doing(q), S = !q.a && q.s; let open = 0; TARGET.fill(0); const near = far ? 9 : Math.hypot(x - camera.position.x, z - camera.position.z);
  if (amp > 0) { gait(c, S && S.k === 'run' ? ph * 2.5 * Math.PI / stepLen(c, 2.5) : ph, amp, m); TARGET[19] = m.cheer * .3; if (!far) { TARGET[16] += glance(c, t, .5); const g = m.hands; greet(c, q, hold); if (amp < 1.9 && !hold && !q.joint) { if (g < .1) { armR(-.1, .28, .6, .55); armL(-.1, .28, .6, .55); } else if (g < .16) { armR(-.4, .14, .75, 1.5); armL(-.4, .14, .75, 1.5); } else if (g > .93) armR(.3, .22, 2.2, .3); } } if (q.joint) open = strolling(c, q, t, hold, far); }
  else if (amp > -1.05) {
    standing(c, t, m); const k = clamp(-amp, 0, 1), a = Math.sin(t * 1.1), b = Math.sin(t * .73 + 2), f = Math.sin(t * 7); let busy = false;
    if (k > 0) { seated(c, t, m, k, act, does, S && S.k); busy = !(does & DOES.idle); } else if (S && BUSY_HANDS[S.k] && !(does & DOES.off)) { BUSY_HANDS[S.k](a, b, f); TARGET[16] *= .5; busy = true; } else if (act === 'reading') { armR(.36, .06, 1.5, .3); armL(.36, .06, 1.5, .3); TARGET[17] = .42; TARGET[16] = 0; busy = true; } else if (S && S.k === 'rail') { leaning(c, m); busy = m.hands < .5; } else if (S && (S.k === 'look' || S.k === 'port')) { TARGET[16] *= .5; TARGET[18] = .08 * Math.sin(t * .2); } else if (c.rides === crowdNow.tick && c.id & 1) { armR(2.55, .12, .45, .1); TARGET[14] += .02 * Math.sin(t * 2.1); }
    if (!far && does & DOES.talk) { const o = company(c, S); if (o) { const turn = facing(x, z, yaw, c.cmpX, c.cmpZ); if (turn < 2.2) open = converse(c, o, t, !busy && !hold); if (o && crowdNow.tick - (c.hail ?? -99) < 3 && m.cheer > .2 && !hold && !(does & DOES.meal)) wave(c); } }
  }
  if (c.baby && amp > -1.05) { armL(.42, .16, 1.62, .95); if (hash1(Math.floor(t / 7) + c.id) < .3) { TARGET[17] += .45; TARGET[16] *= .3; TARGET[19] = .6; } }
  if (hold && amp > -1) holding(hold, ph, amp > 0);
  if (talk && talk.c === c && amp > -1.05) { facing(x, z, yaw, P.x, P.z); TARGET[19] = .8; if (talk.t > 5.3 && !hold && amp >= -1) armR(2.5, .35, .7 + .35 * Math.sin(t * 11), -.2); else { const o = converse(c, HOST, t, !hold && amp === 0); open = Math.max(open, talk.t > 3 ? o : 0); } }
  else if (near < 3.2 && amp > -1.05 && m.talk > .45 && started && !(does & DOES.quiet)) { const a = Math.atan2(P.x - x, P.z - z) - yaw, w = Math.atan2(Math.sin(a), Math.cos(a)); if (Math.abs(w) < 1.3 && hash1(Math.floor(t / 4) + c.id) < .6) { TARGET[16] = clamp(w * .8, -1, 1); TARGET[19] = Math.max(TARGET[19], m.cheer * .9); } }
  hands(c, q, S, hold, amp, t, m, does, x, y, z, yaw, !far);
  if (WETTING.over) rainwear(c, q, hold, amp, x, y, z, yaw);
  // the body follows
  const p = c.pose, tick2 = crowdNow.tick, fresh = !p || c.poseT < tick2 - 5 || lapse > 5; c.poseT = tick2; if (fresh) { (c.pose ??= new Float32Array(20)).set(TARGET); return open; }
  const e = easing(dt), kl = amp > 0 ? e[0] : e[1], ka = amp > 0 && !hold ? e[2] : e[3], kh = e[4]; for (let i = 0; i < 20; i++) p[i] += (TARGET[i] - p[i]) * (i < 4 || i === 15 ? kl : i < 14 ? ka : i === 14 ? kl : kh); return open;
}
const HOST = { id: -1 };
