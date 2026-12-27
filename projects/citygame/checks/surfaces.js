// What the finished city looks like as triangles, for the checks that go by what one sees: SOUP(meshes) puts them in one
// place, finds faces that lie in each other, and looks along a ray as an eye would. world.mjs keeps MESHES for a check that
// names them: [mesh, material].
// what is let into walls, roofs, stairs and decks on purpose
const BUILTIN = /^(railing|stair pipes|tower entrance|covered alley|deck support|window clutter|tower number|deck stairs|balcony|stair street|landmark, .*|.*, bracket|service (level walls|stairs|pipes|lift|fittings|sign)|plant room|airlock|oxygen plant)$/;
class Soup {
    /** Triangles of the meshes that lie in the box [x0, y0, z0, x1, y1, z1], in cells of `size` metres. */
    constructor(meshes, box, size = 2) {
        this.box = box; this.size = size; this.meshes = meshes;
        let n = 0; for (const m of meshes) n += m.geometry.index.count / 3;
        this.V = new Float32Array(n * 9); this.N = new Float32Array(n * 3); this.look = new Float64Array(n); this.of = new Uint16Array(n); this.at = new Uint32Array(n); this.n = 0; this.flip = [];
        const [x0, y0, z0, x1, y1, z1] = box, { V, N } = this;
        meshes.forEach((m, mi) => {
            m.updateMatrix(); const e = m.matrix.elements, g = m.geometry, p = g.attributes.position.array, c = g.attributes.acol.array, r = g.attributes.room.array, q = g.attributes.anrm.array, I = g.index.array;
            for (let t = 0; t < I.length; t += 3) {
                const k = this.n * 9; let lo0 = 1e9, lo1 = 1e9, lo2 = 1e9, hi0 = -1e9, hi1 = -1e9, hi2 = -1e9;
                for (let j = 0; j < 3; j++) { const o = I[t + j] * 3, x = e[0] * p[o] + e[8] * p[o + 2] + e[12], y = p[o + 1] + e[13], z = e[2] * p[o] + e[10] * p[o + 2] + e[14]; V[k + j * 3] = x; V[k + j * 3 + 1] = y; V[k + j * 3 + 2] = z; if (x < lo0) lo0 = x; if (x > hi0) hi0 = x; if (y < lo1) lo1 = y; if (y > hi1) hi1 = y; if (z < lo2) lo2 = z; if (z > hi2) hi2 = z; }
                if (hi0 < x0 || lo0 > x1 || hi1 < y0 || lo1 > y1 || hi2 < z0 || lo2 > z1) continue;
                const ux = V[k + 3] - V[k], uy = V[k + 4] - V[k + 1], uz = V[k + 5] - V[k + 2], vx = V[k + 6] - V[k], vy = V[k + 7] - V[k + 1], vz = V[k + 8] - V[k + 2]; let a = uy * vz - uz * vy, b = uz * vx - ux * vz, d = ux * vy - uy * vx; const l = Math.hypot(a, b, d); if (l < 1e-7) continue; a /= l; b /= l; d /= l;
                const i = this.n++, w = I[t] * 4, s = q[w] / 127, u = q[w + 2] / 127; N[i * 3] = a; N[i * 3 + 1] = b; N[i * 3 + 2] = d; this.look[i] = c[w] + c[w + 1] * 256 + c[w + 2] * 65536 + c[w + 3] * 16777216 + r[I[t]] * 4294967296; this.of[i] = mi; this.at[i] = t;
                if (a * (e[0] * s + e[8] * u) + b * q[w + 1] / 127 + d * (e[2] * s + e[10] * u) < -.2 && l > .0004) this.flip.push(i);
            }
        });
        const nx = this.nx = Math.ceil((x1 - x0) / size), ny = this.ny = Math.ceil((y1 - y0) / size), nz = this.nz = Math.ceil((z1 - z0) / size), start = this.start = new Uint32Array(nx * ny * nz + 1);
        this.cells((c) => start[c + 1]++); for (let i = 1; i < start.length; i++) start[i] += start[i - 1]; const fill = start.slice(), L = this.list = new Uint32Array(start[start.length - 1]); this.cells((c, i) => { L[fill[c]++] = i; });
    }
    cells(fn) { // cells lap over each other, or a rug just above the border of one would not find the floor just below it
        const LAP = .016, { V, N, size: s, nx, ny, nz } = this, [x0, y0, z0] = this.box;
        for (let i = 0; i < this.n; i++) {
            const k = i * 9, f = (j, o, m) => [Math.max(0, Math.floor((Math.min(V[k + j], V[k + j + 3], V[k + j + 6]) - o - LAP) / s)), Math.min(m - 1, Math.floor((Math.max(V[k + j], V[k + j + 3], V[k + j + 6]) - o + LAP) / s))], [a, b] = f(0, x0, nx), [c, d] = f(1, y0, ny), [e, g] = f(2, z0, nz), one = a === b && c === d && e === g;
            const X = N[i * 3], Y = N[i * 3 + 1], Z = N[i * 3 + 2], h = (Math.abs(X) + Math.abs(Y) + Math.abs(Z)) * s / 2 + .01 + LAP * 2;
            for (let x = a; x <= b; x++) for (let y = c; y <= d; y++) for (let z = e; z <= g; z++) if (one || Math.abs((x0 + (x + .5) * s - V[k]) * X + (y0 + (y + .5) * s - V[k + 1]) * Y + (z0 + (z + .5) * s - V[k + 2]) * Z) <= h) fn((x * ny + y) * nz + z, i);
        }
    }
    /** What a triangle belongs to, and where it is. */
    name(i) { const m = this.meshes[this.of[i]].geometry.userData.marks, t = this.at[i]; let a = 0, b = m.length / 3 - 1; while (a < b) { const c = a + b + 1 >> 1; if (m[c * 3] <= t) a = c; else b = c - 1; } return `${this.meshes[this.of[i]].name || ""}${m[a * 3 + 2] || "?"}`; }
    /** The thing a triangle is part of: [its mesh, its number there, its name], the name empty for walls and floors. */
    thing(i) { const m = this.meshes[this.of[i]].geometry.userData.marks, t = this.at[i]; let a = 0, b = m.length / 3 - 1; while (a < b) { const c = a + b + 1 >> 1; if (m[c * 3] <= t) a = c; else b = c - 1; } return [this.of[i], m[a * 3 + 1], m[a * 3 + 2] || ""]; }
    /** Things that run through something else: an edge of a thing with a name goes through a face of another and on for more than `deep` metres on both sides. Leaves may, and so may what is built into walls and decks. */
    pierced(deep = .15) {
        const { V } = this, out = new Map(), done = new Set(), leaf = (i) => { const m = this.mat(i) & 31; return m === 7 || m === 4 || m === 12; };
        for (let i = 0; i < this.n; i++) {
            const [m, n, name] = this.thing(i); if (!name || leaf(i) || BUILTIN.test(name)) continue;
            for (let j = 0; j < 3; j++) {
                let a = V.slice(i * 9 + j * 3, i * 9 + j * 3 + 3), b = V.slice(i * 9 + (j + 1) % 3 * 3, i * 9 + (j + 1) % 3 * 3 + 3); const key = [a, b].map((v) => v.reduce((h, c) => (h * 4099 + Math.round(c * 500)) % 4294967291, 7)).sort().join(); if (done.has(key)) continue; done.add(key);
                const l = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); if (l < deep * 2) continue; const d = [0, 1, 2].map((k) => (b[k] - a[k]) / l), own = (q) => { const t = this.thing(q); return t[0] === m && t[1] === n || leaf(q); }, h = this.ray(a, d, l, own); if (!h) continue;
                const N = [0, 1, 2].map((k) => this.N[h[1] * 3 + k]), s = Math.abs(d[0] * N[0] + d[1] * N[1] + d[2] * N[2]); if (h[0] * s < deep || (l - h[0]) * s < deep) continue; if (this.N[h[1] * 3 + 1] > .9 && (d[1] < 0 ? l - h[0] : h[0]) * s < .6) continue; const by = this.thing(h[1]).join(); // a post is let into the ground
                if ([[.04, 0, 0], [-.04, 0, 0], [0, .04, 0], [0, -.04, 0], [0, 0, .04], [0, 0, -.04]].some((o) => { const e = this.ray([a[0] + o[0], a[1] + o[1], a[2] + o[2]], d, l, own); return !e || this.thing(e[1]).join() !== by; })) continue; // it only touches
                const o = this.thing(h[1]), k = `${m} ${n} ${o[0]} ${o[1]}`; if (!out.has(k)) out.set(k, { name, by: o[2] || `m${this.mat(h[1]) & 31}`, i, j: h[1], at: [0, 1, 2].map((k) => a[k] + d[k] * h[0]), d: Math.min(h[0], l - h[0]) * s });
            }
        }
        return [...out.values()];
    }
    /** Things with a name that nothing holds: no face of anything else comes within `gap` metres. */
    adrift(gap = .03) {
        const { V, N, start, list } = this, held = new Set(), all = new Map(), key = (i) => { const t = this.thing(i); return t[2] ? `${t[0]} ${t[1]}` : ""; }, keys = new Map(), of = Array.from({ length: this.n }, (_, i) => { const k = key(i); if (!k) return -1; if (!keys.has(k)) { keys.set(k, keys.size); all.set(keys.size - 1, i); } return keys.get(k); });
        const span = (i, j) => { let lo = 1e9, hi = -1e9; const n = i * 3, k = i * 9; for (let q = j * 9; q < j * 9 + 9; q += 3) { const d = (V[q] - V[k]) * N[n] + (V[q + 1] - V[k + 1]) * N[n + 1] + (V[q + 2] - V[k + 2]) * N[n + 2]; if (d < lo) lo = d; if (d > hi) hi = d; } return lo < gap && hi > -gap; };
        const near = (i, j) => { for (let k = 0; k < 3; k++) { const a = i * 9 + k, b = j * 9 + k; if (Math.min(V[a], V[a + 3], V[a + 6]) > Math.max(V[b], V[b + 3], V[b + 6]) + gap || Math.min(V[b], V[b + 3], V[b + 6]) > Math.max(V[a], V[a + 3], V[a + 6]) + gap) return false; } return span(i, j) && span(j, i); };
        for (let c = 0; c + 1 < start.length; c++) for (let p = start[c]; p < start[c + 1]; p++) { const i = list[p]; if (of[i] < 0 || held.has(of[i])) continue; for (let q = start[c]; q < start[c + 1]; q++) if (of[list[q]] !== of[i] && near(i, list[q])) { held.add(of[i]); break; } }
        return [...all].filter(([k]) => !held.has(k)).map(([, i]) => ({ i, name: this.thing(i)[2], at: [0, 1, 2].map((k) => V[i * 9 + k]) }));
    }
    mat(i) { return Math.floor(this.look[i] / 16777216) % 256; }
    /** The first triangle from o along d within `max` metres: [distance, triangle, seen from behind?] or null. `skip(i)` lets the eye pass. */
    ray(o, d, max, skip = null, near = 1e-3) {
        const { V, start, list, size: s, nx, ny, nz } = this, D = [nx, ny, nz], O = [0, 1, 2].map((k) => o[k] - this.box[k]), I = O.map((v) => Math.floor(v / s)), st = d.map(Math.sign), tm = d.map((v, i) => (v ? ((I[i] + (v > 0 ? 1 : 0)) * s - O[i]) / v : 1e9)), td = d.map((v) => (v ? s / Math.abs(v) : 1e9)); let t = 0;
        while (t < max) {
            if (I.some((v, i) => v < 0 || v >= D[i])) return null; const c = (I[0] * ny + I[1]) * nz + I[2], end = Math.min(tm[0], tm[1], tm[2]) + 1e-4; let bt = 1e9, bi = -1, bk = false;
            for (let q = start[c]; q < start[c + 1]; q++) {
                const k = list[q] * 9, ux = V[k + 3] - V[k], uy = V[k + 4] - V[k + 1], uz = V[k + 5] - V[k + 2], vx = V[k + 6] - V[k], vy = V[k + 7] - V[k + 1], vz = V[k + 8] - V[k + 2], px = d[1] * vz - d[2] * vy, py = d[2] * vx - d[0] * vz, pz = d[0] * vy - d[1] * vx, det = ux * px + uy * py + uz * pz; if (Math.abs(det) < 1e-9) continue;
                const sx = o[0] - V[k], sy = o[1] - V[k + 1], sz = o[2] - V[k + 2], u = (sx * px + sy * py + sz * pz) / det; if (u < 0 || u > 1) continue; const qx = sy * uz - sz * uy, qy = sz * ux - sx * uz, qz = sx * uy - sy * ux, w = (d[0] * qx + d[1] * qy + d[2] * qz) / det; if (w < 0 || u + w > 1) continue; const T = (vx * qx + vy * qy + vz * qz) / det;
                if (T > near && T < bt && T <= end && !skip?.(list[q])) { bt = T; bi = list[q]; bk = det < 0; }
            }
            if (bi >= 0) return bt < max ? [bt, bi, bk] : null; const a = tm[0] <= tm[1] ? (tm[0] <= tm[2] ? 0 : 2) : tm[1] <= tm[2] ? 1 : 2; t = tm[a]; tm[a] += td[a]; I[a] += st[a];
        }
        return null;
    }
    /** Pairs of faces that look the same way from the same place but not alike, over more than `least` square metres, where an eye can be. */
    fights(least = .002, apart = .0012) {
        const { V, N, start, list, look } = this, seen = new Set(), out = [];
        for (let c = 0; c + 1 < start.length; c++) {
            const a = start[c], b = start[c + 1]; if (b - a < 2) continue; const cy = this.nz, z = c % cy, y = Math.floor(c / cy) % this.ny, x = Math.floor(c / cy / this.ny), o = [x, y, z].map((v, k) => this.box[k] + (v + .5) * this.size), L = [];
            for (let q = a; q < b; q++) { const i = list[q], n = i * 3, k = i * 9; L.push([(Math.round(N[n] * 8) * 64 + Math.round(N[n + 1] * 8)) * 64 + Math.round(N[n + 2] * 8), (V[k] - o[0]) * N[n] + (V[k + 1] - o[1]) * N[n + 1] + (V[k + 2] - o[2]) * N[n + 2], i]); }
            L.sort((p, q) => p[0] - q[0] || p[1] - q[1]);
            for (let p = 0; p < L.length; p++) for (let q = p + 1; q < L.length && L[q][0] === L[p][0] && L[q][1] - L[p][1] < apart; q++) {
                const i = L[p][2], j = L[q][2]; if (look[i] === look[j]) continue; const n = i * 3, m = j * 3; if (N[n] * N[m] + N[n + 1] * N[m + 1] + N[n + 2] * N[m + 2] < .99999) continue;
                const key = Math.min(i, j) * 4194304 + Math.max(i, j); if (seen.has(key)) continue; const P = this.shared(i, j); if (!P || P[1] < least) continue; seen.add(key); if (this.open(P[0], i, N[i * 3 + 1] < -.9 ? .6 : .06)) out.push({ i, j, area: P[1], at: P[0] });
            }
        }
        return out;
    }
    /** Where two triangles of one plane overlap: its middle and area. */
    shared(i, j) {
        const { V, N } = this, n = [0, 1, 2].map((k) => Math.abs(N[i * 3 + k])), a = n[0] >= n[1] && n[0] >= n[2] ? 0 : n[1] >= n[2] ? 1 : 2, u = (a + 1) % 3, v = (a + 2) % 3, T = (t) => [0, 3, 6].map((o) => [V[t * 9 + o + u], V[t * 9 + o + v]]), A = T(i), area = (P) => { let s = 0; for (let k = 0; k < P.length; k++) { const p = P[k], q = P[(k + 1) % P.length]; s += p[0] * q[1] - q[0] * p[1]; } return s / 2; }; let P = T(j); if (area(A) < 0) A.reverse(); if (area(P) < 0) P.reverse();
        for (let k = 0; k < 3 && P.length; k++) { const [px, py] = A[k], [qx, qy] = A[(k + 1) % 3], s = (p) => (qx - px) * (p[1] - py) - (qy - py) * (p[0] - px), Q = []; for (let m = 0; m < P.length; m++) { const p = P[m], q = P[(m + 1) % P.length], e = s(p), f = s(q); if (e >= 0) Q.push(p); if (e >= 0 !== f >= 0) { const t = e / (e - f); Q.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]); } } P = Q; }
        if (P.length < 3) return null; const c = P.reduce((s, p) => [s[0] + p[0] / P.length, s[1] + p[1] / P.length], [0, 0]), o = [0, 0, 0]; let L = 0; P.forEach((p, k) => { const q = P[(k + 1) % P.length]; L = Math.max(L, Math.hypot(p[0] - q[0], p[1] - q[1])); }); const w = area(P) / n[a]; if (w / L < .008) return null;
        o[u] = c[0]; o[v] = c[1]; const k = i * 9; o[a] = V[k + a] - ((o[u] - V[k + u]) * N[i * 3 + u] + (o[v] - V[k + v]) * N[i * 3 + v]) / N[i * 3 + a]; return [o, w];
    }
    /** Can an eye look at this point of triangle i from its front? Not from within something, nor with something right before it. */
    open(at, i, room) {
        const n = [0, 1, 2].map((k) => this.N[i * 3 + k]), o = at.map((v, k) => v + n[k] * .0014); let free = 0;
        for (const [a, b] of [[.13, .07], [-.5, .3], [.4, -.6]]) { const t = Math.abs(n[1]) > .9 ? [1, 0, 0] : [0, 1, 0], s = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]], d = [0, 1, 2].map((k) => n[k] + s[k] * a + t[k] * b), l = Math.hypot(...d), h = this.ray(o, d.map((v) => v / l), 40, null, 1e-4); if (!h || (!h[2] && h[0] > room)) free++; }
        return free > 1;
    }
}
/** The same finding many times over is one line: by what it is, without its numbers, most of it first. */
const tally = (L, key, say) => { const o = new Map(); for (const q of L) { const k = key(q).replace(/\d+/g, "#"); (o.get(k) || o.set(k, []).get(k)).push(q); } return [...o].sort((a, b) => b[1].length - a[1].length).map(([k, v]) => `${v.length} x ${k}: ${say(v[0])}`); };
