// What light a room has besides its own lamps: windows, open doors and the small lamps that never go out. Every one of them is a
// rectangle the shader works out the light of (openLight in game/page/shaders.js), so it falls into the room, fades with depth and
// leaves what faces away in shade. `openData` has twelve texels a room: three windows of two (middle and half width; outward
// direction, half height, share of glass), then an open door and an emergency lamp of three, the third the light that comes from it.
// A first number below 0 in the fourth place: nobody has looked for windows here, and the light volume has to do (trains, sites).
const OPENN = 52, openData = new Float32Array(ROOMS * OPENN), openRows = [], PANES = new Map(); let opensDirty = true;
const openRow = id => { if (openRows.length < 400) openRows.push(id); else opensDirty = true; };
/** A pane of glass in an outer wall that faces local +z, in the coordinates of the building. */
function notePane(x0, y0, x1, y1, z) { if (TRYING) return; const x = (x0 + x1) / 2; let L = PANES.get(FR); if (!L) PANES.set(FR, L = []); L.push([wx(x, z), T.y + (y0 + y1) / 2, wz(x, z), Math.abs(x1 - x0) / 2, Math.abs(y1 - y0) / 2, T.s, T.c]); }
/** Finds the windows of rooms that lie in frame F, a storey between y0 and y1; `other` is the room of those that look into none of them. */
function roomWindows(F, y0, y1, ids, other = 0, more = []) {
  const D = roomData, size = id => (D[id * 12 + 4] - D[id * 12]) * (D[id * 12 + 6] - D[id * 12 + 2]), L = ids.filter(Boolean).sort((a, b) => size(a) - size(b)), of = new Map(); for (const id of [...L, other]) if (id) of.set(id, []);
  for (const q of [...PANES.get(F) || [], ...more]) { if (q[1] < y0 || q[1] > y1) continue; const x = q[0] - q[5] * .55, z = q[2] - q[6] * .55, id = L.find(id => { const o = id * 12; return x > D[o] - .02 && x < D[o + 4] + .02 && z > D[o + 2] - .02 && z < D[o + 6] + .02; }) || other; of.get(id)?.push(q); }
  for (const [id, Q] of of) setWindows(id, F, Q);
}
/** Panes side by side become one window with less glass in it, and more than three walls of them the three that come nearest. */
function setWindows(id, F, Q) {
  const o = id * OPENN; openData.fill(0, o, o + 24); let W = []; const wide = (a, b) => { const n = [a.n[0] * a.g + b.n[0] * b.g, a.n[1] * a.g + b.n[1] * b.g], l = Math.hypot(...n) || 1, P = [...a.P, ...b.P]; return pack([n[0] / l, n[1] / l], P, a.g + b.g); };
  const pack = (n, P, g) => { let u0 = 1e9, u1 = -1e9, y0 = 1e9, y1 = -1e9, d = 0; for (const [x, y, z] of P) { const u = x * n[1] - z * n[0]; u0 = Math.min(u0, u); u1 = Math.max(u1, u); y0 = Math.min(y0, y); y1 = Math.max(y1, y); d += (x * n[0] + z * n[1]) / P.length; } const u = (u0 + u1) / 2; return { n, P, g, x: n[0] * d + n[1] * u, y: (y0 + y1) / 2, z: n[1] * d - n[0] * u, w: (u1 - u0) / 2, h: (y1 - y0) / 2, d }; };
  for (const [x, y, z, w, h, s, c] of Q) W.push(pack([s, c], [[x - w * c, y - h, z + w * s], [x + w * c, y + h, z - w * s]], w * h * 4));
  while (W.length > 1) { let best = null, bv = W.length > 3 ? 1e9 : .3; for (let i = 0; i < W.length; i++) for (let j = 0; j < i; j++) { const a = W[i], b = W[j], v = (1 - a.n[0] * b.n[0] - a.n[1] * b.n[1]) * 4 + Math.abs(a.d - b.d) * .1 + Math.max(0, Math.hypot(a.x - b.x, a.z - b.z) - a.w - b.w - 3) * .15; if (v < bv) { bv = v; best = [i, j]; } } if (!best) break; const [i, j] = best, m = wide(W[i], W[j]); W.splice(i, 1); W.splice(j, 1); W.push(m); }
  W.forEach((q, i) => { const [x, z] = toW(F, q.x, q.z), k = o + i * 8; openData.set([x, q.y, z, q.w, q.n[0] * F.c + q.n[1] * F.s, q.n[1] * F.c - q.n[0] * F.s, q.h, Math.min(.92, q.g / (q.w * q.h * 4 + .01) * .9)], k); }); openRow(id);
}
/** Slot 0 is for the open door of a room, 1 for its emergency lamp: middle, half sizes, the way out of the room, light. Light null: what is outdoors there. */
function setOpening(id, slot, x, y, z, w, h, nx, nz, c) { const o = id * OPENN + 24 + slot * 12; openData.set([x, y, z, w, nx, nz, h, w > 0 ? 1 : 0, c ? c[0] : 0, c ? c[1] : 0, c ? c[2] : 0, c ? 0 : 1], o); openRow(id); }
const noOpening = (id, slot) => { const o = id * OPENN + 24 + slot * 12; if (openData[o + 7]) { openData.fill(0, o, o + 12); openRow(id); } };
/** Square metres of glass a room looks out of. */
const glassOf = id => [0, 8, 16].reduce((s, k) => { const o = id * OPENN + k; return s + (openData[o + 7] > 0 ? openData[o + 3] * openData[o + 6] * openData[o + 7] * 4 : 0); }, 0);
const GLASSDOOR = 0x9fd0ce, inRoom = (id, x, y, z) => { const o = id * 12, D = roomData; return x > D[o] && y > D[o + 1] && z > D[o + 2] && x < D[o + 4] && y < D[o + 5] && z < D[o + 6]; };
/** All that lights a storey of a tower but the lamps in its ceilings. Its outer walls and the outside of its core count as part of
 * the corridor or of the one large room, whose light they have. */
function lightStorey(b, f, ch) {
  const st = b.rooms[f], stairs = ch.rooms[0], hall = ch.rooms[1], y = f * FH; if (!st || !hall) return;
  const doors = ch.doors.filter(d => d.c === GLASSDOOR && !d.back !== !d.room).map(d => { const [x, z] = toL(b.F, d.x, d.z), k = d.room ? -1 : 1, a = d.a - b.F.a; return [x, d.y + d.h / 2, z, d.w / 2 - .06, d.h / 2 - .06, Math.sin(a) * k, Math.cos(a) * k]; });
  roomWindows(b.F, y, y + FH, ch.rooms, hall, doors);
  for (const [id, s] of [[hall, 1], [stairs, -1]]) { const [x, z] = toW(b.F, -3.4, s > 0 ? 1.03 : 1.19); setOpening(id, 1, x, y + 2.82, z, .25, .06, b.F.s * s, b.F.c * s, WAYOUT); }
  // a room without a window, or with nothing but the void outside, has a small lamp of the same kind over its door
  for (const d of ch.doors) for (const [id, s] of [[d.room, 1], [d.back, -1]]) { const o = id * OPENN; if (!id || d.lift || d.roll || d.stair || id === hall || id === st || id === stairs || openData[o + 43] > 0 || glassOf(id) > (isGiant(b) ? 99 : 1.2)) continue; const [x, z] = toL(b.F, d.x, d.z), n = [Math.sin(d.a - b.F.a) * s, Math.cos(d.a - b.F.a) * s], q = .085, u = x + n[0] * q, w = z + n[1] * q; R = id; at(u, y + d.h + .1, w, Math.atan2(n[0], n[1]) / HPI, () => box(-.11, -.025, -.04, .11, .025, .03, DIMLAMPC, 14)); const [X, Z] = toW(b.F, u + n[0] * .04, w + n[1] * .04); setOpening(id, 1, X, y + d.h + .1, Z, .11, .03, -n[0] * b.F.c - n[1] * b.F.s, n[0] * b.F.s - n[1] * b.F.c, DIMLAMP); }
  openData.copyWithin(st * OPENN, hall * OPENN, hall * OPENN + OPENN); openRow(st);
  for (let k = 0; k < G.nv; k++) if (G.r[k] === stairs) { const i = k * 3, j = k * 4; if (!inRoom(stairs, G.p[i] + G.n[j] / 1000, clamp(G.p[i + 1], y + .1, y + 3.5), G.p[i + 2] + G.n[j + 2] / 1000)) G.r[k] = st; }
  // signs indoors go dark with the room they hang in
  const P = S.p, r = S.r = new Float32Array(P.length / 3), A = pts(b, f); for (let i = 0; i < P.length; i += 18) { const ux = P[i + 3] - P[i], uz = P[i + 5] - P[i + 2], l = Math.hypot(ux, uz) || 1, x = (P[i] + P[i + 6]) / 2 - uz / l * .1, z = (P[i + 2] + P[i + 8]) / 2 + ux / l * .1; r.fill(sdPoly(A, x, z) > 0 ? 0 : lightAt(st, x, (P[i + 1] + P[i + 7]) / 2, z), i / 3, i / 3 + 6); }
}
const WAYOUT = [13, 20, 16], DIMLAMP = [60, 35, 16], DIMLAMPC = 0xd98f45, WAYOUTC = 0x74b592;
/** The lamp over the door to the stairs, on both sides of it: it has a battery and shows the way out when all else is dark. */
function exitLamp() { for (const [a, b] of [[.99, 1.045], [1.155, 1.2]]) box(-3.6, 2.78, a, -3.2, 2.85, b, WAYOUTC, 14); }
const doorLit = new Map();
/** Light through doors that stand open: the brightest one of every room. */
function spillStep() {
  const now = new Map(), D = roomData, day9k = DAYLIGHT(mod(clk) / HOUR), glow = id => { const o = id * 12, k = D[o + 3] % 16 * D[o + 11] * .5, sky = Math.min(.5, glassOf(id) * .01) * day9k; return [D[o + 8] * k + sky * .9, D[o + 9] * k + sky, D[o + 10] * k + sky * 1.1]; };
  const put = (id, d, s, e, c) => { if (!id || openData[id * OPENN + 3] < 0) return; const k = (c ? c[0] + c[1] : .9) * d.w * e, old = now.get(id); if (!old || old[0] < k) now.set(id, [k, d, s, e, c]); };
  for (const h of nearRooms()) for (const d of h.doors) { if (!(d.open > .02) || d.roll || d.lift?.cage) continue; const e = d.open * d.open * (3 - 2 * d.open), rooms = h.b?.rooms, st = rooms?.[h.f], hall = h.rooms?.[1], both = id => id && (id === st || id === hall) ? [st, hall] : [id]; if (d.lift) { for (const id of both(st)) put(id, d, 1, e, [.5, .45, .36]); continue; } if (h.house) { put(d.room, d, 1, e, null); continue; } if (!d.room || !d.back) continue; /* a glass door to the open is a window */ for (const id of both(d.room)) put(id, d, 1, e, glow(d.back)); for (const id of both(d.back)) put(id, d, -1, e, glow(d.room)); }
  for (const [id] of doorLit) if (!now.has(id)) { noOpening(id, 0); doorLit.delete(id); }
  for (const [id, [, d, s, e, c]] of now) { const key = e * 97 + d.x + s * 3 + (c ? c[0] * 7 + c[2] : 5); if (doorLit.get(id) === key) continue; doorLit.set(id, key); setOpening(id, 0, d.x, d.y + d.h / 2, d.z, Math.max(.01, d.w / 2 * e), d.h / 2, -s * Math.sin(d.a), -s * Math.cos(d.a), c); }
}
