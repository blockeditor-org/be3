// Hands. Whatever somebody uses is in a hand, lies on something, or is on its way from one to the other: nothing appears.
// `handTo` works out the arm for a place the hand has to be at, `handAt` says where a hand has come to, and what is held is drawn
// there. Places near a person are given as metres to their left, ahead of them and above the floor they stand on.
const UPPER = .262, FORE = .293, SHOULDER = .405, ARMS = UPPER + FORE - .012;
const turn2 = (a, b, r) => { const c = Math.cos(r), s = Math.sin(r); TW[0] = a * c - b * s; TW[1] = a * s + b * c; }, TW = [0, 0], swing2 = (y, z, r) => { const c = Math.cos(r), s = Math.sin(r); TW[0] = y * c + z * s; TW[1] = z * c - y * s; };
/** Where a point fixed to the trunk is while it leans and turns: metres of a grown person, from the hips' height up. */
const VT = [0, 0, 0];
function trunkTo(p, x, y, z) { turn2(x, z, -p[13]); x = TW[0]; z = TW[1]; turn2(x, y, p[14]); x = TW[0]; y = TW[1]; swing2(y, z, -p[12]); VT[0] = x; VT[1] = TW[0]; VT[2] = TW[1]; }
function trunkFrom(p, x, y, z) { swing2(y, z, p[12]); y = TW[0]; z = TW[1]; turn2(x, y, -p[14]); x = TW[0]; y = TW[1]; turn2(x, z, p[13]); VT[0] = TW[0]; VT[1] = y; VT[2] = TW[1]; }
/** Aim one arm (0 right, 1 left) at a place, with the trunk as it is. Returns by how much it falls short. */
function armTo(k, h, u, v, y, twist) {
  const sd = k ? 1 : -1; trunkFrom(TARGET, u / h, (y + TARGET[15]) / h - .95, v / h); let X = VT[0] - sd * .196, Y = VT[1] - SHOULDER, Z = VT[2], d = Math.hypot(X, Y, Z); const short = Math.max(0, d - ARMS); if (short) { const q = ARMS / d; X *= q; Y *= q; Z *= q; d = ARMS; } if (d < .12) { const q = .12 / (d || 1); Z = Z * q + (d ? 0 : .12); X *= q; Y *= q; d = .12; }
  const e = Math.acos(clamp((d * d - UPPER * UPPER - FORE * FORE) / (2 * UPPER * FORE), -1, 1)), se = Math.sin(e), B = -UPPER - FORE * Math.cos(e); /* close to the chest the forearm has to come further in */ while (twist < 1.5 && Math.hypot(FORE * se * Math.sin(twist), B) < Math.abs(X)) twist += .1; const A = -sd * FORE * se * Math.sin(twist), C = FORE * se * Math.cos(twist); // the hand below the shoulder before the upper arm is moved
  const R2 = Math.hypot(A, B), f = Math.atan2(B, A), g = Math.acos(clamp(X / R2, -1, 1)); let o1 = g - f, o2 = -g - f; o1 = Math.atan2(Math.sin(o1), Math.cos(o1)); o2 = Math.atan2(Math.sin(o2), Math.cos(o2)); const out = Math.abs(o1) < Math.abs(o2) ? o1 : o2; turn2(A, B, out); const y1 = TW[1]; let fw = Math.atan2(Z, -Y) - Math.atan2(C, -y1); fw = Math.atan2(Math.sin(fw), Math.cos(fw)); if (fw < -1.6) fw += 6.28319;
  const j = k ? 8 : 4; TARGET[j] = fw; TARGET[j + 1] = sd * out; TARGET[j + 2] = e; TARGET[j + 3] = twist; return short * h;
}
/** Put a hand somewhere: lean and turn towards it, and go down on the knees for what is low. free: the feet may give way. */
function handTo(c, k, u, v, y, o = 0) {
  const h = tall(c), twist = o.twist ?? .3; if (!o.still) { TARGET[13] = clamp(Math.atan2(u, Math.max(.2, v)) * .45 + TARGET[13] * .3, -.6, .6); }
  let s = armTo(k, h, u, v, y, twist); for (let i = 0; i < 9 && s > .004; i++) { if (!o.sits && y < .72 * h && TARGET[15] < .42 * h) { const q = Math.min(1, i / 5 + .2); legsAt(1.35 * q, 1.9 * q, .75 * q, 1.9 * q); settleHips(h); TARGET[12] = Math.max(TARGET[12], .2 + .35 * q); } else TARGET[12] = Math.min(.85, TARGET[12] + .1); s = armTo(k, h, u, v, y, twist); }
  return s;
}
/** Look at a place. */
const watch = (c, u, v, y, k = .8) => { TARGET[16] = clamp((Math.atan2(u, Math.max(.05, v)) - TARGET[13]) * k, -1, 1); TARGET[17] = clamp(Math.atan2(1.5 * tall(c) - TARGET[15] - y, Math.hypot(u, v) + .1) * k - TARGET[12] * .7, -.4, .75); };
/** Where the mouth is: ahead and above the floor. */
const MOUTH = [0, 0, 0], mouth = c => { const h = tall(c); trunkTo(TARGET, 0, .555, .15); MOUTH[0] = VT[0] * h; MOUTH[1] = VT[2] * h; MOUTH[2] = (VT[1] + .95) * h - TARGET[15]; return MOUTH; };
/** The place and the three axes of a hand as it is drawn: along the arm is up, z is out of the back of the thumb. */
const HAND = [new Float32Array(12), new Float32Array(12), new Float32Array(12)];
function handAt(c, k, x, y, z, yaw) {
  const p = c.pose, H = HAND[k], sd = k ? 1 : -1, j = k ? 8 : 4, h = tall(c), cy = Math.cos(yaw), sy = Math.sin(yaw); for (let i = 0; i < 4; i++) {
    let a = i === 1 ? 1 : 0, b = i === 2 ? 1 : i ? 0 : -FORE, d = i === 3 ? 1 : 0; swing2(b, d, p[j + 2]); b = TW[0]; d = TW[1]; turn2(a, d, sd * p[j + 3]); a = TW[0]; d = TW[1]; if (!i) b -= UPPER; turn2(a, b, sd * p[j + 1]); a = TW[0]; b = TW[1]; swing2(b, d, p[j]); b = TW[0]; d = TW[1]; if (!i) { a += sd * .196; b += SHOULDER; } trunkTo(p, a, b, d); a = VT[0]; b = VT[1]; d = VT[2]; if (!i) { a *= h; b = (b + .95) * h - p[15]; d *= h; }
    H[i * 3] = a * cy + d * sy + (i ? 0 : x); H[i * 3 + 1] = b + (i ? 0 : y); H[i * 3 + 2] = -a * sy + d * cy + (i ? 0 : z); } return H;
}
/** Something that is level, whoever holds it. */
const FLAT = new Float32Array(12); function flat(x, y, z, a) { const c = Math.cos(a), s = Math.sin(a), H = FLAT; H[0] = x; H[1] = y; H[2] = z; H[3] = c; H[4] = 0; H[5] = -s; H[6] = 0; H[7] = 1; H[8] = 0; H[9] = s; H[10] = 0; H[11] = c; return H; }
/** A box, or a ball, at a place within a frame of axes. */
function putIn(m, H, x, y, z, w, h, d, c, mat, room) { const n = m.count; if (n >= m.cap) return; const M4 = m.instanceMatrix.array, o = n * 16; M4[o] = H[3] * w; M4[o + 1] = H[4] * w; M4[o + 2] = H[5] * w; M4[o + 3] = WITH9[0]; M4[o + 4] = H[6] * h; M4[o + 5] = H[7] * h; M4[o + 6] = H[8] * h; M4[o + 7] = WITH9[1]; M4[o + 8] = H[9] * d; M4[o + 9] = H[10] * d; M4[o + 10] = H[11] * d; M4[o + 11] = WITH9[2]; for (let i = 0; i < 3; i++) M4[o + 12 + i] = H[i] + H[3 + i] * x + H[6 + i] * y + H[9 + i] * z; M4[o + 15] = 1; const A = m.geometry.attributes, k = n * 4; A.acol.array[k] = c >> 16; A.acol.array[k + 1] = c >> 8 & 255; A.acol.array[k + 2] = c & 255; A.acol.array[k + 3] = mat; A.room.array[n] = room; m.count++; }
const pbox = (H, x, y, z, w, h, d, c, mat, room) => putIn(goodBoxes, H, x, y, z, w, h, d, c, mat, room), pball = (H, x, y, z, r, c, room) => putIn(goodBalls, H, x, y, z, r, r, r, c, 0, room);
// ---------- what there is to hold. Each is drawn in the frame of a hand (up is along the arm, z ahead of the knuckles) or lying level.
const STEEL = 0xc8ced0, WOODEN = 0xa9764a, PAPERY = 0xfbf6e8, MUGS = [0xd9694c, 0xf4efe4, 0x2f7f7c, 0xe0b04c, 0x4a6fa5], COVERS = [0x8a3b2f, 0x2f5f7c, 0x4f6a3a, 0x6b4a7a];
const rod = (len, w, c, tip, mat = 3) => (H, r) => { pbox(H, 0, -.045, .02, w, w, len, c, mat, r); if (tip) pbox(H, 0, -.05, .02 + len / 2, tip[0], tip[1], tip[2], tip[3], tip[4] ?? 11, r); };
const HOLD = {
  card: (H, r) => pbox(H, 0, -.07, .09, .055, .085, .006, 0xf4efe4, 0, r),
  cloth: (H, r, c) => { pbox(H, 0, -.07, .02, .15, .03, .12, MUGS[c.id % 5], 4, r); }, pencil: rod(.15, .012, 0xe0b04c, [.008, .008, .02, 0x333333]), brush: rod(.2, .012, WOODEN, [.024, .024, .05, 0x2f6f8f, 4]), knife: rod(.1, .022, 0x2a2e33, [.004, .035, .2, STEEL]), spoon: rod(.2, .014, WOODEN, [.045, .014, .06, WOODEN, 3]), hammer: rod(.24, .022, WOODEN, [.05, .11, .04, 0x7d868c]), driver: rod(.09, .03, 0xe8553a, [.01, .01, .14, STEEL]), needle: rod(.05, .006, STEEL), chalk: rod(.06, .014, 0xffffff), wrench: rod(.2, .024, STEEL, [.06, .02, .05, STEEL]),
  scissors: (H, r) => { for (const s of [-1, 1]) { pbox(H, s * .014, -.05, .07, .008, .012, .16, STEEL, 11, r); pbox(H, s * .02, -.05, -.02, .02, .02, .05, 0xe8553a, 0, r); } }, pipette: (H, r) => { pbox(H, 0, -.05, .04, .018, .018, .16, 0xf4f6f6, 0, r); pbox(H, 0, -.046, .15, .007, .007, .1, 0x9fd4e8, 0, r); }, fork: rod(.13, .009, STEEL, [.024, .007, .04, STEEL]),
  spray: (H, r) => { pbox(H, 0, -.17, .03, .075, .13, .075, 0x9fd4c8, 0, r); pbox(H, 0, -.04, .05, .03, .035, .12, 0xf4f6f6, 0, r); }, clipboard: (H, r) => { pbox(H, 0, -.05, .1, .22, .012, .3, WOODEN, 3, r); pbox(H, 0, -.038, .1, .19, .004, .25, PAPERY, 0, r); }, pad: (H, r) => { pbox(H, 0, -.05, .08, .2, .014, .27, 0x23282e, 11, r); pbox(H, 0, -.036, .08, .17, .003, .23, 0x4fc3c9, 6, r); },
  cup: (H, r, c) => { pbox(H, 0, -.01, 0, .072, .09, .072, MUGS[c.id % 5], 0, r); pbox(H, 0, .076, 0, .056, .006, .056, 0x5a3520, 0, r); }, glass: (H, r) => { pbox(H, 0, -.01, 0, .06, .11, .06, 0xffc27a, 0, r); }, bowl: (H, r, c) => { pbox(H, 0, 0, 0, .15, .05, .15, MUGS[(c.id + 2) % 5], 0, r); pbox(H, 0, .046, 0, .125, .008, .125, RIPE[c.id % 4], 0, r); }, pan: (H, r) => { pbox(H, 0, 0, 0, .25, .05, .25, 0x2a2e33, 11, r); pbox(H, 0, .044, 0, .215, .008, .215, 0xd9a441, 0, r); }, pot: (H, r) => { pbox(H, 0, -.17, .1, .13, .17, .13, STEEL, 11, r); pbox(H, 0, -.05, .2, .03, .03, .08, STEEL, 11, r); }, board: (H, r, c) => { pbox(H, 0, 0, 0, .36, .02, .24, 0xc79a68, 3, r); for (let i = 0; i < 4; i++) pball(H, -.11 + i * .065, .04, (i & 1) * .04 - .02, .026, RIPE[(c.id + i) % 4], r); }, sheet: (H, r) => pbox(H, 0, 0, 0, .21, .005, .29, PAPERY, 0, r), fabric: (H, r, c) => { pbox(H, 0, 0, 0, .3, .03, .24, MUGS[c.id % 5], 4, r); }, sock: (H, r, c) => { pbox(H, 0, -.2, .05, .11, .18, .025, MUGS[(c.id + 1) % 5], 4, r); for (const s of [-1, 1]) pbox(H, s * .04, -.03, .06, .008, .008, .24, WOODEN, 3, r); },
  sponge: (H, r) => pbox(H, 0, -.075, .06, .07, .03, .05, 0xd9b25a, 4, r),
  /** An open book, facing whoever reads it. */
  book: (H, r, c) => { for (const s of [-1, 1]) { pbox(H, s * .078, 0, 0, .152, .02, .21, COVERS[c.id & 3], 0, r); pbox(H, s * .074, .02, 0, .14, .008, .19, PAPERY, 0, r); } }, game: (H, r) => { pbox(H, 0, 0, 0, .17, .02, .1, 0x2f7f7c, 0, r); pbox(H, 0, .02, 0, .09, .004, .07, 0xffe9a8, 6, r); }, letter: (H, r) => { pbox(H, 0, 0, 0, .15, .003, .21, PAPERY, 0, r); },
  bite: (H, r, c) => pball(H, 0, -.045, .115, .016, RIPE[c.id % 4], r), fruit: (H, r, c) => pball(H, 0, -.05, .04, .058, RIPE[c.id % 4], r), scraps: (H, r) => { pbox(H, 0, -.14, .03, .13, .13, .13, 0x7d8f5a, 4, r); }, meal: (H, r, c) => dish(H, 1, c, r), empty: (H, r, c) => dish(H, 0, c, r), coin: (H, r) => pbox(H, 0, -.05, .05, .03, .008, .03, 0xffd05a, 11, r), box: (H, r) => { pbox(H, 0, 0, 0, .3, .17, .22, 0xc79a68, 1, r); pbox(H, 0, .17, 0, .05, .003, .22, 0xf4efe4, 0, r); }, broom: (H, r) => { pbox(H, 0, .1, 0, .026, 1.3, .026, WOODEN, 3, r); pbox(H, 0, .005, 0, .36, .12, .07, 0xd9b877, 7, r); },
};
/** A plate with so much left on it. */
function dish(H, k, c, r) { pbox(H, 0, 0, 0, .24, .02, .24, 0xf7f3ea, 0, r); if (k > .06) for (let j = 0; j < 3; j++) { const q = .042 * Math.min(1, k * 3 - j * .7); if (q > .012) pball(H, Math.sin(j * 2.1) * .05, .012 + q * .85, Math.cos(j * 2.1) * .05, q, RIPE[(c.id + j) % 4], r); } if (k < .5) pball(H, .06, .03, -.05, .018, PEEL, r); }
const wornThing = (H, r, th, ok) => { const w = th[5] * .9, h = th[6] * .9, d = th[7] * .9; pbox(H, 0, 0, 0, w, h, d, ok ? th[3] : th[4], ok ? 0 : 17, r); if (th[2] || th[6] < .12) pbox(H, 0, h, 0, w * .7, .008, d * .7, ok ? 0xf7f3ea : 0x8a8378, 0, r); };
/** What somebody has about them this moment: what, in which hand (0 right, 1 left, 2 level between both, 3 lying at a place), and where. */
const TOOLN = 7, give = (c, what, k, a = 0, b = 0, d = 0, e = 0, f = 0) => { const L = c.tools ??= []; let n = c.toolN; L[n] = what; L[n + 1] = k; L[n + 2] = a; L[n + 3] = b; L[n + 4] = d; L[n + 5] = e; L[n + 6] = f; c.toolN = n + TOOLN; };
/** Lying at a place beside somebody. */
const lay = (c, what, u, v, y, turn = 0, f = 0) => give(c, what, 3, u, v, y, turn, f);
// ---------- what is in front of a place to stand or sit
/** The top of whatever stands before a place: its height above the floor and how far away it begins. Looked up once, from the furniture as it is drawn. */
let looks9 = 0; function tableAt(s) {
  if (s.tab !== undefined) return s.tab; const pl = s.pl, m9 = pl?.ch ? pl.ch.mesh : pl?.h ? pl.h.mesh : null, mesh = m9?.geometry.attributes.position ? m9 : null, F = pl?.b ? pl.b.F : pl?.h ? pl.h.F : null, up = mesh ? mesh.position.y : 0, y0 = s.y - up, sn = Math.sin(s.yaw), cs = Math.cos(s.yaw), P9 = []; for (let i = 0; i < 8; i++) for (const u of [-.2, 0, .2]) { const x = s.x + sn * (.2 + i * .1) + cs * u, z = s.z + cs * (.2 + i * .1) - sn * u; P9.push(mesh ? [...toL(F, x, z), 0] : [x, z, 0]); } const [sx, sz] = mesh ? toL(F, s.x, s.z) : [s.x, s.z];
  if (mesh) { if (looks9 > 2) return null; looks9++; const g = mesh.geometry, A = g.attributes.position.array, I = g.index.array, x0 = sx - 1.1, x1 = sx + 1.1, z0 = sz - 1.1, z1 = sz + 1.1, lo = y0 + .6, hi = y0 + (s.pose ? 1.12 : 1.3); const N = g.index.count; for (let i = 0; i < N; i += 3) { const a = I[i] * 3, ya = A[a + 1]; if (ya < lo || ya > hi) continue; const ax = A[a], az = A[a + 2]; if (ax < x0 - 3 || ax > x1 + 3 || az < z0 - 3 || az > z1 + 3) continue; const b = I[i + 1] * 3, d = I[i + 2] * 3; if (Math.abs(A[b + 1] - ya) > .004 || Math.abs(A[d + 1] - ya) > .004) continue; const bx9 = A[b], bz9 = A[b + 2], dx = A[d], dz = A[d + 2], D = (bz9 - dz) * (ax - dx) + (dx - bx9) * (az - dz); if (Math.abs(D) < 5e-4) continue; for (const q of P9) { const e = ((bz9 - dz) * (q[0] - dx) + (dx - bx9) * (q[1] - dz)) / D, f = ((dz - az) * (q[0] - dx) + (ax - dx) * (q[1] - dz)) / D; if (e > -.01 && f > -.01 && e + f < 1.01 && ya > q[2]) q[2] = ya; } } }
  else for (const b of colsIn(s, 1.2, y0, y0 + 1.3)) { if (b[4] < y0 + .6 || b[4] > y0 + 1.3) continue; for (const q of P9) { const [u, v] = b[6] ? toL(b[6], q[0], q[1]) : q; if (u > b[0] && u < b[3] && v > b[2] && v < b[5] && b[4] > q[2]) q[2] = b[4]; } }
  const row = i => { const L = [P9[i * 3][2], P9[i * 3 + 1][2], P9[i * 3 + 2][2]].sort((a, b) => a - b); return L[1]; }; let first = -1; for (let i = 0; i < 8; i++) if (row(i)) { first = i; break; } if (first < 0) return s.tab = 0; const y = Math.max(row(first), 0) - y0; return s.tab = { y, d: .2 + first * .1 - .05 };
}
// ---------- at the counter: what goes from hand to hand
const GRIP = .9; // so long before it changes hands, it is taken from where it lay
/** How wide a counter may be for something to go over it from hand to hand; a small child puts it down on it instead. */
const armsOver = c => 1.65 - clamp(1 - tall(c) - .22, 0, .3) * 5;
/** The deal a shop is busy with, and how many seconds before or after the moment it changes hands. */
function dealNow(o) { if (!o.deals?.length) return null; const n = crowdNow.tick; if (o.dealT === n) return o.deal; o.dealT = n; const D = o.deals, t = mod(clk); let lo = 0, hi = D.length; while (lo < hi) { const m = (lo + hi) >> 1; if (D[m].t < t) lo = m + 1; else hi = m; } let best = null, bd = 4.6; for (let i = -2; i <= 2; i++) { const d = D[(lo + i + 2 * D.length) % D.length]; let u = t - d.t; if (u > DAYS / 2) u -= DAYS; if (u < -DAYS / 2) u += DAYS; const a = u < 0 ? -u * .75 : u * 2.6; if (a < bd) { bd = a; best = d; d.u = u; } } return o.deal = best; }
/** Write down that something changes hands: from the shop, or back to it. */
const deal = (o, t, c, what, back = 0, f = 0, spot = o.buy) => { (o.deals ??= []).push({ t: mod(t), c, o, what, back, f, spot, u: 0, shelf: null }); };
/** In order, and with the piece on show that each of them takes away. */
const dealsInOrder = () => { for (const o of OUTS) if (o.deals) { o.deals.sort((a, b) => a.t - b.t); for (const d of o.deals) if (!d.back) { if (d.what === 'item') d.shelf = o.ready9?.[level(o.g, d.t - .01) - 1] || null; else if (d.what === 'fruit') d.shelf = o.show[level(o.f, d.t - .01) - 1] || null; } } };
const between01 = (u, a, b) => { const k = clamp((u - a) / (b - a), 0, 1); return k * k * (3 - 2 * k); };
/** One side of a deal. me: 1 behind the counter, 0 before it. x, z: where they stand. */
function dealing(c, d, me, x, y, z, yaw) {
  const o = d.o, u = d.u, giver = d.back ? !me : me, S = o.staff, B2 = d.spot, sh = o.lean || 0, sx = S.x + Math.cos(S.yaw) * sh, sz = S.z - Math.sin(S.yaw) * sh, far = Math.hypot(sx - B2.x, sz - B2.z), wide = far - 2 * upTo(o) > armsOver(d.c), alone = B2 !== o.buy || wide || crowdNow.tick - (o.there ?? -99) > 3; if (me && wide) return false; const kid9 = clamp(1 - tall(d.c) - .08, 0, .4), w9 = .5 + kid9 * .45; let mx = lerp(sx, B2.x, w9), mz = lerp(sz, B2.z, w9), my = 1.2 - kid9 * .3; if (far < .5) { mx = S.x + Math.sin(S.yaw) * .5; mz = S.z + Math.cos(S.yaw) * .5; }
  if (alone) { mx = B2.x + Math.sin(B2.yaw) * .5; mz = B2.z + Math.cos(B2.yaw) * .5; my = 1.12; } const cs = Math.cos(yaw), sn = Math.sin(yaw), uu = (mx - x) * cs - (mz - z) * sn, vv = (mx - x) * sn + (mz - z) * cs, k = 0, both = d.what === 'meal' || d.what === 'empty' || d.what === 'box', show = o.show9; let U = uu, V = vv, Y = my, on = 0, has = 0;
  if (giver) { if (u < -2.2 || u > .9) return false; const a = between01(u, -GRIP, -.15); let fu = me ? -.22 : .3, fv = me ? .34 : .12, fy = me ? .62 : .62; if (me && !d.back && show && Math.hypot(show.x - x, show.z - z) < .95) { fu = (show.x - x) * cs - (show.z - z) * sn; fv = (show.x - x) * sn + (show.z - z) * cs; fy = show.y - y + .05; } U = lerp(fu, uu, a); V = lerp(fv, vv, a); Y = lerp(fy, my, a) + Math.sin(a * Math.PI) * .08; on = u < -GRIP ? between01(u, -2.2, -GRIP) : 1 - between01(u, .1, .9); has = u > -GRIP - .02 && u <= 0; }
  else { if (u < -.9 || u > 1.5) return false; const a = between01(u, .1, 1), tu = me ? .25 : both ? 0 : .3, tv = both ? .36 : me ? .34 : .16, ty = both ? .98 * tall(c) : .62; U = lerp(uu, tu, a); V = lerp(vv, tv, a); Y = lerp(my, ty, a); on = between01(u, -.9, -.15) * (1 - between01(u, 1, 1.5)); has = u > 0 && (u < 1.02 || both && !me); }
  if (on <= 0) return false; const keep = both ? 12 : 8; for (let i = 4; i < keep; i++) OLD[i] = TARGET[i]; const l0 = TARGET[12]; if (both) { handTo(c, 0, U - .11, V, Y - .02, { twist: .45 }); armTo(1, tall(c), U + .11, V, Y - .02, .45); } else handTo(c, k, U, V, Y); TARGET[12] = Math.min(TARGET[12], .5); for (let i = 4; i < keep; i++) TARGET[i] = lerp(OLD[i], TARGET[i], on); TARGET[12] = lerp(l0, TARGET[12], on); watch(c, U, V, Y); TARGET[19] = Math.max(TARGET[19], .5);
  if (has) give(c, d.what, both ? 2 : k, 0, 0, 0, 0, d.f); return true;
}
const OLD = new Float32Array(20);
/** Across a deep counter both stand right up to it. */
const upTo = o => o.close ??= clamp((Math.hypot(o.staff.x - o.buy.x - Math.cos(o.staff.yaw) * -(o.lat || 0), o.staff.z - o.buy.z - Math.sin(o.staff.yaw) * (o.lat || 0)) - 1.3) / 2, 0, .26);
/** Whoever serves goes along the counter to where the customer stands, if that is out of reach, and back afterwards. Returns how fast. */
function alongCounter(s, tm) {
  const o = s.o; o.there = crowdNow.tick; const B2 = o.buy, dt = clamp(tm - (o.leanT ?? tm), 0, .1); o.leanT = tm; o.lean ??= 0; const lat = o.lat ??= (() => { const v = (B2.x - s.x) * Math.cos(s.yaw) - (B2.z - s.z) * Math.sin(s.yaw), g = Math.sign(v), G2 = s.pl.b || s.pl.h ? storey(s.pl, s.pl.h ? clamp(Math.round((s.y - s.pl.h.y) / s.pl.h.fh), 0, s.pl.h.n - 1) : 0) : null; let far = 0; if (G2) for (let k = .2; k <= Math.min(1.8, Math.abs(v) - .2); k += .1) { if (G2.cost(...toL(G2.F, s.x + Math.cos(s.yaw) * g * k, s.z - Math.sin(s.yaw) * g * k)) > 8) break; far = k; } return far * g; })();
  if (!lat) return 0; const d = dealNow(o), want = d && d.spot === B2 && d.u > -4 && d.u < 1.6 ? lat : 0, e = want - o.lean, v = Math.abs(e) < .02 ? 0 : Math.sign(e) * Math.min(1.1, Math.abs(e) * 5); o.lean = Math.abs(e) < .02 ? want : o.lean + v * dt; return Math.abs(v) > .15 ? v : 0;
}
// ---------- setting things down and taking them up again
/** Where somebody puts what they carry while they stay: to their left, ahead, how high. */
function restAt(c, s, hold) { if (hold === 'plate' || hold === 'dirty') { const t = tableAt(s); return s.pose === 1 ? [0, .52, t ? t.y : .745] : [0, t ? t.d + .16 : .5, t ? t.y : 1.06]; } if (s.k === 'load') { const g = nearCrate(s); if (g) return g; } const w = s.pose === 1 ? .43 : .4; return hold === 'bag' ? [w, .06, 0] : hold === 'thing' ? [w, .1, 0] : [-w - .06, .16, 0]; }
/** The crate on a packing table that is easiest to lift from where somebody stands. */
const nearCrate = s => s.crate9 ??= (() => { let b = null, bd = 1.2; for (const g of s.pl.slots.goods || []) if (g.k === 'crate') { const d = Math.hypot(g.x - s.x, g.z - s.z) + Math.abs(g.y - s.y - .84) * .2; if (d < bd) { bd = d; b = g; } } if (!b) return 0; const cs = Math.cos(s.yaw), sn = Math.sin(s.yaw), x = b.x - s.x, z = b.z - s.z; return [x * cs - z * sn, x * sn + z * cs, b.y - s.y]; })();
/** What is carried on the way, and laid down for a while in between. */
function carrying(c, q, hold, amp, taken) {
  if (q.a) { if (hold === 'cart') pushCart(c, q); else if (hold) take9(c, hold, 1); return false; } const S = c.segs, n = S.length, A = S[(c.i + n - 1) % n], Z = S[(c.i + 1) % n], a = A.a && A.hold, b = Z.a && Z.hold; if (!a && !b || a === 'cart' || b === 'cart' || amp < -1.05) return false; if (a && b && a !== b && a !== 'plate') { const one = laidDown(c, q, a, 0, amp, taken); return laidDown(c, q, 0, b, amp, taken || one && b !== 'bag') || one; } return laidDown(c, q, a, b, amp, taken);
}
function laidDown(c, q, a, b, amp, taken) {
  const u0 = c.T - q.t0, u1 = q.t1 - c.T, D = .95, ka = a ? 1 - between01(u0, .1, D) : 0, kb = b ? 1 - between01(u1, .1, D) : 0; let k = Math.max(ka, kb), what = kb > ka || !a ? b : a;
  if (what === 'plate' || what === 'dirty') { if (q.ev?.k === 'meal' && q.s.pose === 1) what = 'eating'; else { if (taken || !level(b === 'plate' ? c.f : c.s, c.T)) return false; k = 1; what = b === 'plate' ? 'plate' : 'dirty'; } }
  else if (what === 'crate' && (q.s.k === 'drop' || q.s.k === 'load') && (b ? !kb : u0 > 2)) return false; else if (what === 'basket' && q.s.k === 'farm') { if (!(level(c.f, c.T) + level(c.s, c.T))) return false; } else if (what === 'thing') { if (taken || !carriedThing(c)) return false; if (q.ev?.th) k = 1; }
  if (taken) k = what === 'crate' || what === 'basket' ? 0 : Math.min(k, .01); if (k >= .999) { take9(c, what === 'eating' ? 'plate' : what, 1); return true; } const r = q.s.k === 'mend' ? onCart9(c, q) : restAt(c, q.s, what === 'eating' ? 'plate' : what), h = tall(c), big = what === 'crate' || what === 'basket' || what === 'eating', hu = big ? 0 : .27 * h, hv = big ? .38 : .04, hy = big ? (what === 'eating' ? .98 : .84) * h : .3 * h, U = lerp(r[0], hu, k), V = lerp(r[1], hv, k), Y = lerp(r[2], hy, k) + Math.sin(k * Math.PI) * .06;
  if (k > .01) { const sits = amp < -.5; if (big) { handTo(c, 0, U - .2, V, Y + .06, { sits, twist: .1 }); armTo(1, h, U + .2, V, Y + .06, .1); } else handTo(c, 1, U, V, Y + .3, { sits, twist: 0 }); watch(c, U, V, Y); } lay(c, what, U, V, Y, 0, k); return k > .01;
}
/** Carried in the arms or in a hand. */
const take9 = (c, hold) => give(c, hold, hold === 'bag' || hold === 'thing' ? 1 : 2);
// ---------- drawing it all
function drawTools(c, x, y, z, yaw, room) {
  const L = c.tools, n = c.toolN; if (!n) return; const h = tall(c), sn = Math.sin(yaw), cs = Math.cos(yaw); for (let i = 0; i < n; i += TOOLN) {
    const w = L[i], k = L[i + 1]; let H; if (k < 2) H = handAt(c, k, x, y, z, yaw); else if (k === 2) { const A = handAt(c, 0, x, y, z, yaw), B2 = handAt(c, 1, x, y, z, yaw); H = flat((A[0] + B2[0]) / 2 + sn * .04, (A[1] + B2[1]) / 2, (A[2] + B2[2]) / 2 + cs * .04, yaw); } else { const u = L[i + 2], v = L[i + 3]; H = flat(x + u * cs + v * sn, y + L[i + 4], z - u * sn + v * cs, yaw + L[i + 5]); } const f = L[i + 6];
    if (w === 'cart') { drawCart(c, H, x, y, z, yaw, f, room); continue; } if (w === 'part9') { const [g, old] = f; flat(H[0], H[1], H[2], yaw); pbox(FLAT, 0, 0, 0, g[0], g[1], g[2], old ? g[4] : g[3], old ? 17 : 0, room); continue; }
    if (w === 'crate' && c.craft) { const k9 = c.craft; if (k === 2) flat(H[0] + sn * .06, H[1] - .08, H[2] + cs * .06, yaw); partsCrate(H[0], H[1], H[2], yaw, 8, k9, 0, room, .9); }
    else if (w === 'crate' && c.parts) { const h9 = haulOf(c); if (h9) { const a = level(c.parts, c.T), b = level(c.worn, c.T); if (k === 2) flat(H[0] + sn * .06, H[1] - .08, H[2] + cs * .06, yaw); partsCrate(H[0], H[1], H[2], yaw, a || b, SPARES[h9.o.shop], !a, room, .9); } }
    else if (w === 'crate' || w === 'basket') { const g = level(c.f, c.T), p = level(c.s, c.T); if (k === 2) flat(H[0] + sn * .06, H[1] - .08, H[2] + cs * .06, yaw); crateAt(H[0], H[1], H[2], yaw, Math.max(g, p) / 20, g < p, room, .9); }
    else if (w === 'bag') { const g = level(c.f, c.T), top = k === 3 ? 0 : -.36 * h; flat(k === 3 ? H[0] : H[0], H[1] + top, H[2], yaw); H = FLAT; pbox(H, 0, 0, 0, .13, .28, .24, 0xd8c39a, 0, room); for (const s of [-1, 1]) pbox(H, s * .05, .28, 0, .012, .05, .12, 0xb89f70, 0, room); for (let j = 0; j < Math.min(3, g); j++) pball(H, 0, .29, (j - 1) * .07, .045, RIPE[(c.id + j) % 4], room); }
    else if (w === 'thing') { const r = carriedThing(c); if (r) { flat(H[0], H[1] - (k === 3 ? 0 : r.th[6] * .9 + .05), H[2], yaw + (r.th[5] > .2 ? HPI : 0)); wornThing(FLAT, room, r.th, r.g); } }
    else if (w === 'item' || w === 'worn') { if (k < 2) flat(H[0], H[1] - f[6] * .5 - .06, H[2], yaw); wornThing(FLAT, room, f, w === 'item'); }
    else if (w === 'plate' || w === 'eating') dish(H, w === 'eating' ? plateLeft(c) : 1, c, room); else if (w === 'dirty') dish(H, 0, c, room); else HOLD[w]?.(H, room, c, f);
  }
}
/** How much of a meal is still on the plate. */
const plateLeft = c => { const q = c.segs[c.i]; return q.a ? 0 : clamp(1.05 - (c.T - q.t0) / ((q.t1 - q.t0) * .85 || 1), 0, 1); };
