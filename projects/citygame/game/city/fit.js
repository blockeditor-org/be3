// Furnishing a room: things stand with their backs against a wall, or in the middle with room all round, and whatever is put down
// may neither stand in front of a door nor of another thing, nor cut off any of it from the door. What does not fit is left out.
// A room is in the drawing space of its floor; r is a facing in quarter turns, as for furniture: 0 looks along +z, 1 along +x.
class Fit {
  /** `inside(x, z)` tells how far a point is from being out, for rooms that are not upright rectangles. */
  constructor(x0, z0, x1, z1, inside = null) { Object.assign(this, { x0, z0, x1, z1, inside }); this.body = []; this.free = []; this.goals = []; this.W = []; this.gap = .24; }
  /** A stretch of wall from a to b along it, that things may stand against, facing r. `win`: there are windows in it, so nothing tall. */
  wall(r, at, a, b, win = 0) { if (b - a > .3) this.W.push({ r, at, a, b, win }); return this; }
  /** Four walls; `win` lists the facings of those with windows. */
  walls(win = '') { const w = r => win.includes(r) ? 1 : 0; return this.wall(0, this.z0, this.x0, this.x1, w('0')).wall(2, this.z1, this.x0, this.x1, w('2')).wall(1, this.x0, this.z0, this.z1, w('1')).wall(3, this.x1, this.z0, this.z1, w('3')); }
  /** Keep a door in the wall clear: it stands at x, z and opens into the room towards r. */
  door(x, z, r, w = 1, deep = 1) { const n = r & 1, at9 = n ? x : z, c = n ? z : x; this.W = this.W.flatMap(q => q.r !== r || Math.abs(q.at - at9) > .15 || q.a > c + w / 2 || q.b < c - w / 2 ? [q] : [{ ...q, b: c - w / 2 - .05 }, { ...q, a: c + w / 2 + .05 }].filter(e => e.b - e.a > .3)); this.free.push(turned(x, z, r, -w / 2, -.1, w / 2, deep)); this.goals.push(turnedAt(x, z, r, 0, .45)); return this; }
  /** Take a smaller room out of this one, given by the middles of its walls; they can be stood against from outside. */
  block(x0, z0, x1, z1) { const e = .05; this.body.push([x0 - e, z0 - e, x1 + e, z1 + e]); const cut = []; for (const w of this.W) { const n = w.r & 1, [a, b, p, q] = n ? [z0, z1, x0, x1] : [x0, x1, z0, z1]; if (w.at > p - .3 && w.at < q + .3 && w.a < b && w.b > a) { if (a - e - w.a > .3) cut.push({ ...w, b: a - e }); if (w.b - b - e > .3) cut.push({ ...w, a: b + e }); } else cut.push(w); } this.W = cut; if (z1 + e < this.z1 - .3) this.wall(0, z1 + e, x0, x1); if (z0 - e > this.z0 + .3) this.wall(2, z0 - e, x0, x1); if (x1 + e < this.x1 - .3) this.wall(1, x1 + e, z0, z1); if (x0 - e > this.x0 + .3) this.wall(3, x0 - e, z0, z1); return this; }
  ok(a) { return a[0] > this.x0 - .01 && a[1] > this.z0 - .01 && a[2] < this.x1 + .01 && a[3] < this.z1 + .01 && (!this.inside || [[a[0], a[1]], [a[2], a[1]], [a[0], a[3]], [a[2], a[3]]].every(p => this.inside(...p) > .08)); }
  /** Can somebody still walk from the first door to every other, and to the front of everything? */
  open(more, goals) {
    const s = .2, g9 = this.gap, nx = Math.ceil((this.x1 - this.x0) / s) + 1, nz = Math.ceil((this.z1 - this.z0) / s) + 1, A = Fit.A.length < nx * nz ? Fit.A = new Uint8Array(nx * nz * 2) : Fit.A, G9 = [...this.goals, ...goals]; if (G9.length < 2) return true; A.fill(0, 0, nx * nz);
    for (const b of [...this.body, ...more]) for (let k = Math.max(0, Math.ceil((b[1] - g9 - this.z0) / s)), k1 = Math.min(nz - 1, (b[3] + g9 - this.z0) / s); k <= k1; k++) for (let i = Math.max(0, Math.ceil((b[0] - g9 - this.x0) / s)), i1 = Math.min(nx - 1, (b[2] + g9 - this.x0) / s); i <= i1; i++) A[k * nx + i] = 1;
    if (this.inside) { if (this.rim?.length !== nx * nz) { this.rim = new Uint8Array(nx * nz); for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) this.rim[k * nx + i] = this.inside(this.x0 + i * s, this.z0 + k * s) < .2 ? 1 : 0; } for (let i = 0; i < nx * nz; i++) if (this.rim[i]) A[i] = 1; }
    const cell = p => { const i0 = clamp(Math.round((p[0] - this.x0) / s), 0, nx - 1), k0 = clamp(Math.round((p[1] - this.z0) / s), 0, nz - 1); for (const [i, k] of Fit.NEAR) { const u = i0 + i, v = k0 + k; if (u >= 0 && v >= 0 && u < nx && v < nz && A[v * nx + u] !== 1) return v * nx + u; } return -1; }, c0 = cell(G9[0]); if (c0 < 0) return false;
    const Q = [c0]; A[c0] = 2; while (Q.length) { const c = Q.pop(), i = c % nx; if (i && !A[c - 1]) A[c - 1] = 2, Q.push(c - 1); if (i < nx - 1 && !A[c + 1]) A[c + 1] = 2, Q.push(c + 1); if (c >= nx && !A[c - nx]) A[c - nx] = 2, Q.push(c - nx); if (c < nx * (nz - 1) && !A[c + nx]) A[c + nx] = 2, Q.push(c + nx); } return G9.every(g => { const c = cell(g); return c >= 0 && A[c] === 2; });
  }
  /** Put something against a wall: w wide, d deep, with `room` before it. make(x, z, r) gets the middle of its back edge.
   * near / far: a point it should be close to or away from; r: the facings that will do; tall: not before a window; low: only there; side: one flank stays free. */
  put(w, d, room, make, { near, far, r = '0123', tall = 0, low = 0, side = 0, mid = 0 } = {}) {
    const h = w / 2, L = []; for (const e of this.W) { if (!r.includes(e.r) || tall && e.win || low && !e.win || e.b - e.a < w + .04) continue; const n = Math.max(1, Math.ceil((e.b - e.a - w - .04) / (this.gap < .2 ? .12 : .3))); for (let i = 0; i <= n; i++) { const c = lerp(e.a + h + .02, e.b - h - .02, i / n), [x, z] = e.r & 1 ? [e.at, c] : [c, e.at], q = turnedAt(x, z, e.r, 0, d / 2); let v = mid ? Math.abs(i / n - .5) * mid : i && i < n ? .5 : 0; if (near) v += Math.hypot(q[0] - near[0], q[1] - near[1]); if (far) v -= Math.hypot(q[0] - far[0], q[1] - far[1]); L.push([v, x, z, e.r]); } } L.sort((a, b) => a[0] - b[0]); let tries = 0;
    for (const [, x, z, e] of L) { const a = turned(x, z, e, -h, .02, h, .02 + d), k = turned(x, z, e, -h, d, h, d + room); if (!this.ok(a) || !this.ok(k) || meets9(a, this.body) || meets9(a, this.free) || meets9(k, this.body)) continue; let f = null; if (side) { f = [1, -1].map(s => turned(x, z, e, s > 0 ? h : -h - side, d * .3, s > 0 ? h + side : -h, d)).find(q => this.ok(q) && !meets9(q, this.body)); if (!f) continue; } const g = [turnedAt(x, z, e, 0, d + Math.min(.4, room / 2))]; if (f) g.push([(f[0] + f[2]) / 2, (f[1] + f[3]) / 2]); if (!this.open([a], room ? g : [])) { if (++tries > 14) return null; continue; } this.body.push(a); if (room) { this.free.push(k); this.goals.push(...g); } if (f) this.free.push(f); this.make(make, x, z, e); return [x, z, e]; } return null;
  }
  /** Put something in the open, w by d, with `room` on all sides of it; make(x, z, r) gets its middle. */
  island(w, d, room, make, { near = [(this.x0 + this.x1) / 2, (this.z0 + this.z1) / 2], r = '01' } = {}) {
    const L = []; for (const q of r) { const [a, b] = +q & 1 ? [d / 2, w / 2] : [w / 2, d / 2]; for (let x = this.x0 + a; x <= this.x1 - a; x += .25) for (let z = this.z0 + b; z <= this.z1 - b; z += .25) L.push([Math.hypot(x - near[0], z - near[1]) + (q === r[0] ? 0 : .3), x, z, a, b, +q]); } L.sort((a, b) => a[0] - b[0]); let tries = 0;
    for (const [, x, z, a, b, q] of L) { const k = [x - a, z - b, x + a, z + b], o = [x - a - room, z - b - room, x + a + room, z + b + room]; if (!this.ok(k) || meets9(k, this.free) || meets9(o, this.body)) continue; if (!this.open([k], [])) { if (++tries > 10) return null; continue; } this.body.push(k); this.make(make, x, z, q); return [x, z, q]; } return null;
  }
  /** There is room for it, so it need not wait to be fitted in when the rest of the storey is done. */
  make(fn, x, z, r) { if (this.dry) return; const q = SOFTQ; SOFTQ = null; fn(x, z, r); SOFTQ = q; }
  /** Of several ways to furnish a room, each a function that returns how much it got in, do the one that gets in most. */
  best(...ways) { const keep = [this.body, this.free, this.goals], go = (fn, dry) => { [this.body, this.free, this.goals] = keep.map(l => [...l]); this.dry = dry; const n = fn(); this.dry = 0; return n; }, N = ways.map(fn => go(fn, 1)); return go(ways[N.indexOf(Math.max(...N))], 0); }
  /** Something small in whichever corner is left. */
  corner(w, make, o = {}) { return this.put(w, w, 0, (x, z, r) => make(...turnedAt(x, z, r, 0, w / 2 + .02), r), o); }
} Fit.A = new Uint8Array(4096); Fit.NEAR = []; for (let i = -2; i <= 2; i++) for (let k = -2; k <= 2; k++) Fit.NEAR.push([i, k]); Fit.NEAR.sort((a, b) => Math.hypot(...a) - Math.hypot(...b));
/** A point and a rectangle beside a thing at x, z that faces r: u to its left, v ahead of it. */
const turnedAt = (x, z, r, u, v) => [x + u * COS[r] + v * SIN[r], z - u * SIN[r] + v * COS[r]];
const turned = (x, z, r, u0, v0, u1, v1) => { const a = turnedAt(x, z, r, u0, v0), b = turnedAt(x, z, r, u1, v1); return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])]; };
const meets9 = (a, L) => { for (const b of L) if (a[0] < b[2] - .01 && a[2] > b[0] + .01 && a[1] < b[3] - .01 && a[3] > b[1] + .01) return true; return false; };
/** make() for a piece whose middle lies `back` before its back edge. */
const stood = (back, fn) => (x, z, r) => fn(...turnedAt(x, z, r, 0, back + .025), r);
