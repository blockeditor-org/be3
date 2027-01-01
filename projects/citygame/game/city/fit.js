/** The place that is being tried: thousands are for each room, so there is just the one. */
const TRY9 = [0, 0, 0, 0];
// Furnishing a room: things stand with their backs against a wall, or in the middle with room all round, and whatever is put down
// may neither stand in front of a door nor of another thing, nor cut off any of it from the door. What does not fit is left out.
// A room is in the drawing space of its floor; r is a facing in quarter turns, as for furniture: 0 looks along +z, 1 along +x.
class Fit {
  /** `inside(x, z)` tells how far a point is from being out, for rooms that are not upright rectangles. */
  constructor(x0, z0, x1, z1, inside = null) { Object.assign(this, { x0, z0, x1, z1, inside }); this.body = []; this.free = []; this.goals = []; this.W = []; this.gap = .24; this.starts = 1; }
  /** A stretch of wall from a to b along it, that things may stand against, facing r. `win`: there are windows in it, so nothing tall. */
  wall(r, at, a, b, win = 0) { if (b - a > .3) this.W.push({ r, at, a, b, win }); return this; }
  /** Four walls; `win` lists the facings of those with windows. */
  walls(win = '') { const w = r => win.includes(r) ? 1 : 0; return this.wall(0, this.z0, this.x0, this.x1, w('0')).wall(2, this.z1, this.x0, this.x1, w('2')).wall(1, this.x0, this.z0, this.z1, w('1')).wall(3, this.x1, this.z0, this.z1, w('3')); }
  /** Keep a door in the wall clear: it stands at x, z and opens into the room towards r. */
  door(x, z, r, w = 1, deep = 1) { const n = r & 1, at9 = n ? x : z, c = n ? z : x; this.W = this.W.flatMap(q => q.r !== r || Math.abs(q.at - at9) > .15 || q.a > c + w / 2 || q.b < c - w / 2 ? [q] : [{ ...q, b: c - w / 2 - .05 }, { ...q, a: c + w / 2 + .05 }].filter(e => e.b - e.a > .3)); this.free.push(turned(x, z, r, -w / 2, -.1, w / 2, deep)); this.goals.push(turnedAt(x, z, r, 0, .45)); return this; }
  /** Take a smaller room out of this one, given by the middles of its walls; they can be stood against from outside. */
  block(x0, z0, x1, z1) { const e = .05; this.body.push([x0 - e, z0 - e, x1 + e, z1 + e]); (this.walled ??= []).push([x0 - e, z0 - e, x1 + e, z1 + e]); (this.shut ??= []).push(this.body[this.body.length - 1]); const cut = []; for (const w of this.W) { const n = w.r & 1, [a, b, p, q] = n ? [z0, z1, x0, x1] : [x0, x1, z0, z1]; if (w.at > p - .3 && w.at < q + .3 && w.a < b && w.b > a) { if (a - e - w.a > .3) cut.push({ ...w, b: a - e }); if (w.b - b - e > .3) cut.push({ ...w, a: b + e }); } else cut.push(w); } this.W = cut; if (z1 + e < this.z1 - .3) this.wall(0, z1 + e, x0, x1); if (z0 - e > this.z0 + .3) this.wall(2, z0 - e, x0, x1); if (x1 + e < this.x1 - .3) this.wall(1, x1 + e, z0, z1); if (x0 - e > this.x0 + .3) this.wall(3, x0 - e, z0, z1); return this; }
  ok(a) { return a[0] > this.x0 - .01 && a[1] > this.z0 - .01 && a[2] < this.x1 + .01 && a[3] < this.z1 + .01 && (!this.inside || [[a[0], a[1]], [a[2], a[1]], [a[0], a[3]], [a[2], a[3]]].every(p => this.inside(...p) > .08)); }
  /** Can somebody still walk from the first door (or the first few, `starts`) to every other, and to the front of everything, with one more thing at a, if any? */
  open(a, goals) {
    if (this.goals.length + goals.length < 2) return true; const g = this.ground(); if (!g) return false; const { nx, nz, A } = g, [i0, k0, i1, k1] = a ? this.cells(a, g) : [9e9, 9e9, 0, 0], hit = c => { const i = c % nx, k = (c - i) / nx; return i >= i0 && i <= i1 && k >= k0 && k <= k1; };
    // whoever walked through here can walk round it, if the way round is not broken in two: only otherwise look at the whole room
    let runs = 0, was = 0, first = -1; if (a) { const ring = (i, k) => { const on = i >= 0 && k >= 0 && i < nx && k < nz && A[k * nx + i] === 2 ? 1 : 0; if (first < 0) first = on; else if (on && !was) runs++; was = on; };
    for (let i = i0 - 1; i <= i1; i++) ring(i, k0 - 1); for (let k = k0 - 1; k <= k1; k++) ring(i1 + 1, k); for (let i = i1 + 1; i >= i0; i--) ring(i, k1 + 1); for (let k = k1 + 1; k >= k0; k--) ring(i0 - 1, k); if (first && !was) runs++; }
    let D = A; if (runs > 1) { D = Fit.A.length < nx * nz ? Fit.A = new Uint8Array(nx * nz * 2) : Fit.A; for (let c = 0; c < nx * nz; c++) D[c] = A[c] === 1 || hit(c) ? 1 : 0; if (!this.flood(D, nx, nz)) return false; }
    const good = p => { const c = this.cell(p, nx, nz, c => A[c] === 1 || hit(c)); return c >= 0 && D[c] === 2; }; if (!this.goals.every(good) || !goals.every(good)) return false; this.plain = runs > 1 ? null : a; return true;
  }
  /** The cells a thing keeps people from, 20 cm each. */
  cells(b, { nx, nz }) { const s = .2, g = this.gap; return [Math.max(0, Math.ceil((b[0] - g - this.x0) / s)), Math.max(0, Math.ceil((b[1] - g - this.z0) / s)), Math.min(nx - 1, Math.floor((b[2] + g - this.x0) / s)), Math.min(nz - 1, Math.floor((b[3] + g - this.z0) / s))]; }
  /** The free cell next to a point. */
  cell(p, nx, nz, shut) { const s = .2, i0 = clamp(Math.round((p[0] - this.x0) / s), 0, nx - 1), k0 = clamp(Math.round((p[1] - this.z0) / s), 0, nz - 1); for (const [i, k] of Fit.NEAR) { const u = i0 + i, v = k0 + k; if (u >= 0 && v >= 0 && u < nx && v < nz && !shut(v * nx + u)) return v * nx + u; } return -1; }
  /** Mark with 2 whatever can be reached from the first doors; 1 is taken. */
  flood(A, nx, nz) { const Q = this.goals.slice(0, this.starts).map(p => this.cell(p, nx, nz, c => A[c] === 1)); if (!Q.length || Q.some(c => c < 0)) return false; for (const c of Q) A[c] = 2; while (Q.length) { const c = Q.pop(), i = c % nx; if (i && !A[c - 1]) A[c - 1] = 2, Q.push(c - 1); if (i < nx - 1 && !A[c + 1]) A[c + 1] = 2, Q.push(c + 1); if (c >= nx && !A[c - nx]) A[c - nx] = 2, Q.push(c - nx); if (c < nx * (nz - 1) && !A[c + nx]) A[c + nx] = 2, Q.push(c + nx); } return true; }
  /** The room as it is furnished so far, kept until there is more in it. */
  ground() {
    const o = this.now, n = this.body.length; if (o && o.body === this.body && o.gap === this.gap && o.from === this.goals[0]) { if (o.n === n) return o.ok && o; if (o.ok && o.n === n - 1 && this.plain && this.plain === this.body[n - 1]) { const [i0, k0, i1, k1] = this.cells(this.plain, o); for (let k = k0; k <= k1; k++) o.A.fill(1, k * o.nx + i0, k * o.nx + Math.max(i0, i1 + 1)); o.n = n; return o; } } const s = .2, nx = Math.ceil((this.x1 - this.x0) / s) + 1, nz = Math.ceil((this.z1 - this.z0) / s) + 1, A = new Uint8Array(nx * nz), g = this.now = { body: this.body, n, gap: this.gap, from: this.goals[0], nx, nz, A };
    if (this.inside) { if (this.rim?.length !== nx * nz) { this.rim = new Uint8Array(nx * nz); for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) this.rim[k * nx + i] = this.inside(this.x0 + i * s, this.z0 + k * s) < .2 ? 1 : 0; } A.set(this.rim); }
    for (const b of this.body) { const [i0, k0, i1, k1] = this.cells(b, g); for (let k = k0; k <= k1; k++) A.fill(1, k * nx + i0, k * nx + Math.max(i0, i1 + 1)); } g.ok = this.flood(A, nx, nz); return g.ok && g;
  }
  /** Put something against a wall: w wide, d deep, with `room` before it. make(x, z, r) gets the middle of its back edge.
   * near / far: a point it should be close to or away from; r: the facings that will do; tall: not before a window; low: only there; side: one flank stays free. */
  put(w, d, room, make, opt = {}) { return this.place(1, w, d, room, make, opt) || this.found && this.place(0, w, d, room, make, opt); }
  /** `first`: look only at the best place that is free, which mostly will do; `found` tells whether there is any. */
  place(first, w, d, room, make, { near, far, r = '0123', tall = 0, low = 0, side = 0, mid = 0 }) {
    const h = w / 2, L = []; for (const e of this.W) { if (!r.includes(e.r) || tall && e.win || low && !e.win || e.b - e.a < w + .04) continue; const n = Math.max(1, Math.ceil((e.b - e.a - w - .04) / (this.gap < .2 ? .12 : .3))); const lie = e.r & 1, up = e.r < 2 ? 1 : -1, p = e.at + up * .02, q = e.at + up * (.02 + d), lo = Math.min(p, q), hi = Math.max(p, q), m = e.at + up * d / 2;
      for (let i = 0; i <= n; i++) {
        const c = lerp(e.a + h + .02, e.b - h - .02, i / n), qx = lie ? m : c, qz = lie ? c : m; let v = mid ? Math.abs(i / n - .5) * mid : i && i < n ? .5 : 0; if (near) v += long9(qx - near[0], qz - near[1]); if (far) v -= long9(qx - far[0], qz - far[1]); if (first && L.length && v >= L[0][0]) continue;
        const a = TRY9; a[0] = lie ? lo : c - h; a[1] = lie ? c - h : lo; a[2] = lie ? hi : c + h; a[3] = lie ? c + h : hi; const q9 = meets9(a, this.body) || meets9(a, this.free); if (q9) { const u = Math.floor(((lie ? q9[3] : q9[2]) - .02 + h - c) / (e.b - e.a - w - .04) * n); if (u > 0) i += u; continue; } if (first) L.length = 0; L.push([v, lie ? e.at : c, lie ? c : e.at, e.r, a.slice()]);
      } } this.found = L.length; L.sort((a, b) => a[0] - b[0]); let tries = 0;
    for (const [, x, z, e, a] of L) { const k = turned(x, z, e, -h, d, h, d + room); if (!this.ok(a) || !this.ok(k) || meets9(k, this.body)) continue; let f = null; if (side) { f = [1, -1].map(s => turned(x, z, e, s > 0 ? h : -h - side, d * .3, s > 0 ? h + side : -h, d)).find(q => this.ok(q) && !meets9(q, this.body)); if (!f) continue; } const g = [turnedAt(x, z, e, 0, d + Math.min(.4, room / 2))]; if (f) g.push([(f[0] + f[2]) / 2, (f[1] + f[3]) / 2]); if (!this.open(a, room ? g : [])) { if (++tries > 14) return null; continue; } this.body.push(a); if (room) { this.free.push(k); this.goals.push(...g); } if (f) this.free.push(f); this.make(make, x, z, e); return [x, z, e]; } return null;
  }
  /** Put something in the open, w by d, with `room` on all sides of it; make(x, z, r) gets its middle. */
  island(w, d, room, make, opt = {}) { return this.amid(1, w, d, room, make, opt) || this.found && this.amid(0, w, d, room, make, opt); }
  amid(first, w, d, room, make, { near = [(this.x0 + this.x1) / 2, (this.z0 + this.z1) / 2], r = '01' }) {
    const L = []; for (const q of r) { const [a, b] = +q & 1 ? [d / 2, w / 2] : [w / 2, d / 2]; for (let x = this.x0 + a; x <= this.x1 - a; x += .25) if (!first || !L.length || Math.abs(x - near[0]) < L[0][0]) for (let z = this.z0 + b; z <= this.z1 - b; z += .25) { const v = long9(x - near[0], z - near[1]) + (q === r[0] ? 0 : .3); if (first && L.length && v >= L[0][0]) { if (z > near[1]) break; const n = Math.floor((near[1] - L[0][0] - z) * 4); if (n > 0) z += n * .25; continue; } const k = TRY9; k[0] = x - a - room; k[1] = z - b - room; k[2] = x + a + room; k[3] = z + b + room; let q9 = meets9(k, this.body), e = room; k[0] = x - a; k[1] = z - b; k[2] = x + a; k[3] = z + b; if (!q9) { q9 = meets9(k, this.free); e = 0; } if (q9) { const n = Math.floor((q9[3] - .02 + b + e - z) * 4); if (n > 0) z += n * .25; continue; } // on to where that ends
      if (first) L.length = 0; L.push([v, x, z, k.slice(), +q]); } } this.found = L.length; L.sort((a, b) => a[0] - b[0]); let tries = 0;
    for (const [, x, z, k, q] of L) { if (!this.ok(k) || this.way && meets9(k, [this.way])) continue; if (!this.open(k, [])) { if (++tries > 10) return null; continue; } this.body.push(k); this.make(make, x, z, q); return [x, z, q]; } return null;
  }
  /** There is room for it, so it need not wait to be fitted in when the rest of the storey is done. */
  make(fn, x, z, r) { if (this.dry) return; const q = SOFTQ; SOFTQ = null; fn(x, z, r); SOFTQ = q; }
  /** Of several ways to furnish a room, each a function that returns how much it got in, do the one that gets in most, or the first that gets in `all` there is. */
  best(all, ways) { const keep = [this.body, this.free, this.goals], go = (fn, dry) => { [this.body, this.free, this.goals] = keep.map(l => [...l]); this.dry = dry; const n = fn(); this.dry = 0; return n; }; let top = -1, won = ways[0]; for (const fn of ways) { const n = go(fn, 1); if (n > top) { top = n; won = fn; } if (n > all - .01) break; } return go(won, 0); }
  /** Put something exactly here, its back edge at x, z and facing r, if it fits. */
  there(x, z, r, w, d, room, make) { const h = w / 2, a = turned(x, z, r, -h, 0, h, d); if (!this.ok(a) || meets9(a, this.body) || meets9(a, this.free) || this.way && meets9(a, [this.way])) return null; const k = room && turned(x, z, r, -h, d, h, d + room), g = room ? [turnedAt(x, z, r, 0, d + Math.min(.4, room / 2))] : []; if (k && (!this.ok(k) || meets9(k, this.body)) || !this.open(a, g)) return null; this.body.push(a); if (k) { this.free.push(k); this.goals.push(...g); } this.make(make, x, z, r); return [x, z, r]; }
  /** Room in the open for something this large, without putting anything there. */
  seek(w, d, room, opt) { const m = this.make; this.make = () => {}; const p = this.island(w, d, room, null, opt); this.make = m; if (p) this.body.pop(); return p; }
  /** How far it is from x, z to the wall across. */
  ahead(x, z, r) { const n = r & 1, c = n ? z : x, s = r < 2 ? 1 : -1, p = n ? x : z; let D = 99; for (const w of this.W) if (w.r === (r + 2 & 3) && c > w.a - .1 && c < w.b + .1) { const d = (w.at - p) * s; if (d > .5 && d < D) D = d; } return D; }
  /** Forget whatever cannot be reached even now, such as a door close beside a wall: or nothing more would be let in. */
  sane() { const g = this.ground(); if (g) this.goals = this.goals.filter((p, i) => { const c = i < this.starts ? 0 : this.cell(p, g.nx, g.nz, c => g.A[c] === 1); return !i || c >= 0 && g.A[c] === 2 || i < this.starts; }); return this; }
  /** The barest spot of the room: [how far it is from everything there, x, z]. */
  bare() { const g = this.ground(); if (!g) return [0, 0, 0]; const { nx, nz, A } = g, D = new Float32Array(nx * nz), at = (i, k) => i < 0 || k < 0 || i >= nx || k >= nz ? 0 : D[k * nx + i]; for (let c = 0; c < nx * nz; c++) D[c] = A[c] === 2 ? 99 : 0; let b = 0, e = 0; for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) { const c = k * nx + i; if (D[c]) D[c] = Math.min(D[c], at(i - 1, k) + 1, at(i, k - 1) + 1, at(i - 1, k - 1) + 1.41, at(i + 1, k - 1) + 1.41); } for (let k = nz - 1; k >= 0; k--) for (let i = nx - 1; i >= 0; i--) { const c = k * nx + i; if (D[c]) { D[c] = Math.min(D[c], at(i + 1, k) + 1, at(i, k + 1) + 1, at(i + 1, k + 1) + 1.41, at(i - 1, k + 1) + 1.41); if (D[c] > b) { b = D[c]; e = c; } } } return [b * .2 + this.gap, this.x0 + e % nx * .2, this.z0 + (e / nx | 0) * .2]; }
  /** Something small in whichever corner is left. */
  corner(w, make, o = {}) { return this.put(w, w, 0, (x, z, r) => make(...turnedAt(x, z, r, 0, w / 2 + .02), r), o); }
} Fit.A = new Uint8Array(4096); Fit.NEAR = []; for (let i = -2; i <= 2; i++) for (let k = -2; k <= 2; k++) Fit.NEAR.push([i, k]); Fit.NEAR.sort((a, b) => Math.hypot(...a) - Math.hypot(...b));
/** A point and a rectangle beside a thing at x, z that faces r: u to its left, v ahead of it. */
const turnedAt = (x, z, r, u, v) => [x + u * COS[r] + v * SIN[r], z - u * SIN[r] + v * COS[r]];
const turned = (x, z, r, u0, v0, u1, v1) => { const a = turnedAt(x, z, r, u0, v0), b = turnedAt(x, z, r, u1, v1); return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])]; };
/** Math.hypot takes ten times as long. */
/** How far, to a hundredth of a millimetre: of two places equally good the first is taken, whatever the last digits say. */
const long9 = (x, z) => Math.round(Math.sqrt(x * x + z * z) * 1e5) / 1e5;
/** The first of these rectangles that another one lies in. */
const meets9 = (a, L) => { for (const b of L) if (a[0] < b[2] - .01 && a[2] > b[0] + .01 && a[1] < b[3] - .01 && a[3] > b[1] + .01) return b; return null; };
/** make() for a piece whose middle lies `back` before its back edge. */
const stood = (back, fn) => (x, z, r) => fn(...turnedAt(x, z, r, 0, back + .025), r);
