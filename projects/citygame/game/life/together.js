// Walking together. The first of a few people follows the timetable (`legs`); the others have the same way and keep beside,
// a step apart. Where it is too narrow for that they fall in behind, and catch up again when there is room.
/** The way of somebody who walks with others: the leader's, with their own places at both ends, in the lift and before it. */
function sharedLegs(c, q) {
  const L = legs(q.lead.c, q.lead.q), out = []; let x = null; L.forEach((l, i) => {
    const nx = L[i + 1], w = nx && nx.k === 'lwait' ? nx.r.mates?.[q.no] : null; if (l.k === 'lwait' || l.k === 'lride') { const r = l.r.mates?.[q.no] || l.r; out.push(l.k === 'lwait' ? { ...l, r, t1: r.bt, i: 0 } : { ...l, r, t0: r.bt, t1: r.xt, i: 0 }); if (l.k === 'lride') x = r.xt; return; }
    if (l.k !== 'in') { const e = Object.create(l); e.base = l; e.i = 0; out.push(e); x = null; return; }
    const F = l.pl.b ? l.pl.b.F : l.pl.h.F, end = s => ({ q: toL(F, s.x, s.z), s }), t0 = x === null ? l.t0 : Math.min(x, l.t1 - .1); x = null; out.push({ k: 'in', pl: l.pl, f: l.f, A: i ? l.A : end(q.a), Z: nx ? w ? { q: queueAt(w.j, nx.b) } : l.Z : end(q.b), w: l.w, t0, t1: l.t1, s0: l.s0, s1: l.s1 }); }); return out;
}
const APART = .66, STEP_BACK = .85;
/** How many seconds somebody is behind the one they walk with: less when they walk fast, so that it is no more than a step or two. */
function trailing(c, q, t, dt) {
  const w = c.abreast ??= { k: 0, to: 0, e: 0, dt, tick: 0 }, tick = crowdNow.tick; w.fresh = w.tick < tick - 3; w.tick = tick; w.dt = dt; if (w.fresh) w.k = w.to = 0; else w.k += clamp(w.to - w.k, -dt * .5, dt * .4); w.to = 0; if (w.still) { w.k = 1; w.still = 0; }
  const l = legs(c, q).find(l => t < l.t1); if (l && (l.k === 'lwait' || l.k === 'lride')) w.k = 1; /* nobody is a step behind in a lift */ const pace = l && l.c ? l.c[l.c.length - 1] / (l.t1 - l.t0) : 0, brisk = pace > 1.7 ? 1.7 / pace : 1; w.brisk = w.fresh || !w.brisk ? brisk : w.brisk + clamp(brisk - w.brisk, -dt * .4, dt * .4);
  return STEP_BACK * w.brisk * (q.no + 1) * (1 - w.k) * clamp((q.t1 - t) / 9, 0, 1) * clamp((t - q.t0 - 3) / 4, 0, 1) /* they get up from places of their own, and fall in step only then */;
}
/** From the leader's line to a place beside it. POS is where they would be right behind. */
function stepAside(c, q, l, floor) {
  const w = c.abreast, o = q.lead.c; let x = POS[0], y = POS[1], z = POS[2], yaw = POS[3]; const first = l.e0 && q.L[0] === l, last = q.L[q.L.length - 1] === l, near = c.role === 'kid' && c.age < 10 && q.no === 0 ? .47 : APART, room = d => { const a = x + Math.sin(yaw) * d + Math.cos(yaw) * q.side * near * 1.25, b = z + Math.cos(yaw) * d - Math.sin(yaw) * q.side * near * 1.25; return standsOn(floor, a, b, y) && (d || standsOn(floor, x, z, y)); };
  w.to = floor && room(0) && room(1.4) && room(2.8) && (last || POS[6] > 3.2) ? 1 : 0; if (w.fresh && w.to) { w.k = 1; along(l, c.T, POS); x = POS[0]; y = POS[1]; z = POS[2]; yaw = POS[3]; } { const d = Math.atan2(Math.sin(yaw - w.yaw), Math.cos(yaw - w.yaw)); yaw = w.yaw = w.fresh || w.yaw === undefined ? yaw : w.yaw + clamp(d, -w.dt * 5, w.dt * 5); } /* where the way turns back, they swing round no faster than they can walk */ let e = w.k * w.k * (3 - 2 * w.k); if (!first) e *= clamp(POS[4] / 1.5, 0, 1); if (!last) e *= clamp(POS[6] / 1.5, 0, 1); if (e > .1 && !standsOn(floor, x + Math.cos(yaw) * q.side * near * e, z - Math.sin(yaw) * q.side * near * e, y)) e *= .4; e = w.e = w.fresh ? e : w.e + clamp(e - w.e, -w.dt * 1.4, w.dt * 1.4); let nx = x + Math.cos(yaw) * q.side * near * e, nz = z - Math.sin(yaw) * q.side * near * e; let tx = 0, tz = 0; const m = o.w2; if (m && m.tick >= crowdNow.tick - 1 && e > .3 && standsOn(floor, nx + m.ox * e, nz + m.oz * e, y)) { tx = m.ox * e; tz = m.oz * e; } { const far = Math.hypot(tx - (w.ox || 0), tz - (w.oz || 0)), s = w.fresh || far < 1e-6 ? 1 : Math.min(1, w.dt * 1.4 / far); w.ox = lerp(w.ox || 0, tx, s); w.oz = lerp(w.oz || 0, tz, s); nx += w.ox; nz += w.oz; } /* eased, also where there is only just room to step aside */
  // to one's own place at the end, and from it at the start
  for (const [on, s, d] of [[first, q.a, POS[4]], [last, q.b, POS[6]]]) { if (!on || !s.pl.out) continue; const P2 = s.pts || [[s.x, s.y, s.z]], reach = Math.max(2.6, s.pts ? cumul(P2).pop() + 1.1 : 0); if (d > reach) continue; let r = d, a = P2[0], u = a[0], v = a[2]; for (let i = 1; i < P2.length; i++) { const b = P2[i], h = Math.hypot(b[0] - a[0], b[2] - a[2]); u = lerp(a[0], b[0], h ? Math.min(1, r / h) : 0); v = lerp(a[2], b[2], h ? Math.min(1, r / h) : 0); if (r <= h) break; r -= h; a = b; } let k = 1 - d / reach; k = k * k * (3 - 2 * k); nx = lerp(nx, u, k); nz = lerp(nz, v, k); }
  // out of the lift they walk on from where they stood in it
  if (w.fresh) w.jx = w.jz = 0; else if (w.at && w.at[2] >= crowdNow.tick - 1) { w.jx = w.at[0] - nx; w.jz = w.at[1] - nz; if (Math.hypot(w.jx, w.jz) > 2) w.jx = w.jz = 0; } w.at = null; { const j = Math.hypot(w.jx || 0, w.jz || 0); if (j) { nx += w.jx; nz += w.jz; const k = Math.max(0, 1 - w.dt * .9 / j); w.jx *= k; w.jz *= k; } }
  POS[0] = nx; POS[2] = nz;
}
/** Who is walking beside somebody right now, and on which side: 1 left, -1 right; 0 for nobody. */
function besides(c, q) { const o = q.lead ? q.lead.c : q.mates && q.mates[0], w = q.lead ? c.abreast : o && o.abreast; if (!o || !w || w.tick < crowdNow.tick - 2 || w.k < .7) return 0; c.mate = o; if (q.lead) return -q.side; const S = o.segs[o.i]; return S.lead && S.lead.c === c ? S.side : 0; }
/** Chatting on the way; small children are held by the hand. */
function strolling(c, q, t, hold, far) {
  const s = besides(c, q); if (!s) return 0; const o = c.mate, kid = c.role === 'kid' && c.age < 10, small = o.role === 'kid' && o.age < 10; if (kid !== small) { const a = kid ? [.5, .42, .5, 0] : [-.02, .3, .12, -.1]; if (s > 0) { if (hold !== 'bag' && hold !== 'thing') armL(...a); } else armR(...a); }
  if (far || hold === 'plate') return 0; const talks = hash1(Math.floor(game.time / 17) + Math.min(c.id, o.id)) < .75; if (!talks) return 0; const T3 = TARGET[4], T4 = TARGET[5], T5 = TARGET[6], T6 = TARGET[7], open = converse(c, o, t, !hold && kid === small && manner(c).talk > .5); if (!open) { TARGET[4] = T3; TARGET[5] = T4; TARGET[6] = T5; TARGET[7] = T6; } if (hash1(Math.floor(t / 3.1) + c.id) < .6) { TARGET[16] = s * .75; TARGET[13] += s * .08; TARGET[17] += (o.h - c.h) * -.5; } return open;
}
