// Which triangles of a platform can be seen from the others. From there it is mostly walls behind walls: of half a million triangles
// that face the eye, hardly one in ten is ever seen. Each platform is drawn from many places on the others, finer than any screen
// shows it, with the number of the triangle in every point; what never shows is left out by the page (game/page/choose.js, `afar`).
import { availableParallelism } from "node:os";
import { fileURLToPath } from "node:url";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";

const PLACES = 60, FINE = 1000, W = 2600, H = 1500; // places on each other platform; points of the picture that a metre covers a metre away

/** One bit for each triangle of each of `geos`, in order: 0 if it is never seen from another platform. `run` evaluates in the scope of the game. */
export async function seenFromAfar(run, meshes, geos) {
    const from = new Map(); let nt = 0; for (const g of geos) { from.set(g, nt); nt += (g.index?.count || 0) / 3; }
    const seen = new Uint8Array(nt).fill(1), { PLAT, risen, riseAt, RISE, platAt, thin, detail } = run("({ PLAT, risen, riseAt, RISE, platAt, thin: new Set([...HOUSES.map(h => h.mesh), ...UNDER.map(d => d.mesh), ...game.detail.filter(e => e[3]).map(e => e[0])]), detail: new Set(game.detail.map(e => e[0])) })"), jobs = [];
    for (const [p, { cx }] of PLAT.entries()) {
        const L = meshes.filter((m) => { const g = m.geometry, c = g.boundingSphere?.center; if (!g.index?.count || m.userData.loose || !["main", "glassFar"].includes(m.userData.material)) return false; m.updateMatrixWorld(); return platAt(c.clone().applyMatrix4(m.matrixWorld).x) === p; });
        // `stays`: what is always there, so that it hides what is behind it; `counts`: what is worth asking about
        let nv = 0, n = 0; for (const m of L) { nv += m.geometry.attributes.position.count; n += m.geometry.index.count; } const P = new Float32Array(new SharedArrayBuffer(nv * 12)), I = new Uint32Array(new SharedArrayBuffer(n * 4)), kind = new Uint8Array(new SharedArrayBuffer(n / 3)), at = new Uint32Array(n / 3); let v0 = 0, i0 = 0;
        for (const m of L) {
            const { position, acol } = m.geometry.attributes, A = position.array, J = m.geometry.index.array, e = m.matrixWorld.elements, pane = m.userData.material === "glassFar", k = thin.has(m) ? 0 : detail.has(m) ? 1 : 2, first = from.get(m.geometry);
            for (let i = 0; i < position.count; i++) { const o = (v0 + i) * 3, x = e[0] * A[i * 3] + e[8] * A[i * 3 + 2] + e[12], y = A[i * 3 + 1], z = e[2] * A[i * 3] + e[10] * A[i * 3 + 2] + e[14]; P[o] = x; P[o + 1] = y + (acol.array[i * 4 + 3] >= 224 && RISE.at[p]?.length ? riseAt(x, y - 0.5, z) : risen(p, x, y, z)); P[o + 2] = z; }
            for (let i = 0; i < J.length; i++) I[i0 + i] = J[i] + v0;
            for (let t = 0; t < J.length / 3; t++) { const o = i0 / 3 + t; at[o] = first + t; kind[o] = pane ? 3 : k; if (!pane && k && [0, 1, 2].every((j) => Math.abs(P[I[o * 3 + j] * 3] - cx) < 130)) seen[at[o]] = 0; else if (!pane) kind[o] = 0; }
            v0 += position.count; i0 += J.length;
        }
        const eyes = []; for (const q of PLAT) if (q.cx !== cx) for (let i = 1; i <= PLACES; i++) { const h = (b) => { let r = 0, f = 1; for (let k = i; k; k = Math.floor(k / b)) { f /= b; r += f * (k % b); } return r; }; eyes.push([q.cx + (h(2) * 2 - 1) * 105, i % 5 ? 2 + h(5) * 55 : 60 + h(5) * 65, (h(3) * 2 - 1) * 100]); }
        jobs.push({ P, I, kind, at, eyes, cx });
    }
    const parts = jobs.flatMap((job, j) => job.eyes.map((eye) => ({ j, eye }))), out = jobs.map((job) => new Uint8Array(new SharedArrayBuffer(job.kind.length)));
    await Promise.all(Array.from({ length: Math.min(8, availableParallelism()) }, () => new Promise((done, no) => {
        const w = new Worker(fileURLToPath(import.meta.url), { workerData: { jobs: jobs.map(({ P, I, kind, cx }, j) => ({ P, I, kind, cx, seen: out[j] })) } }), next = () => { const q = parts.shift(); if (q) w.postMessage(q); else w.terminate().then(done); }; w.on("message", next); w.on("error", no); next();
    })));
    jobs.forEach(({ at }, j) => { for (let t = 0; t < at.length; t++) if (out[j][t]) seen[at[t]] = 1; });
    const bits = Buffer.alloc(Math.ceil(nt / 8)); for (let t = 0; t < nt; t++) if (seen[t]) bits[t >> 3] |= 1 << (t & 7); return bits;
}

if (!isMainThread) {
    const depth = new Float32Array(W * H), who = new Int32Array(W * H); let X, Y, K;
    parentPort.on("message", ({ j, eye }) => { look(workerData.jobs[j], eye); parentPort.postMessage(0); });
    function look({ P, I, kind, cx, seen }, [ex, ey, ez]) {
        const n = P.length / 3; if (!(X?.length >= n)) [X, Y, K] = [0, 0, 0].map(() => new Float32Array(n)); depth.fill(0); who.fill(-1);
        // the picture stands upright, facing the middle of the platform
        let dx = cx - ex, dz = -ez; const l = Math.sqrt(dx * dx + dz * dz); dx /= l; dz /= l; const mid = H / 2 + ((ey - 25) / l) * FINE; for (let i = 0; i < n; i++) { const x = P[i * 3] - ex, z = P[i * 3 + 2] - ez, k = x * dx + z * dz; if (k < 1) { K[i] = 0; continue; } K[i] = 1 / k; X[i] = ((z * dx - x * dz) / k) * FINE + W / 2; Y[i] = ((P[i * 3 + 1] - ey) / k) * FINE + mid; }
        const sweep = (last) => {
            for (let t = 0; t < kind.length; t++) {
                const q = kind[t]; if (q === 0 || (q === 1) !== last) continue; const a = I[t * 3], b = I[t * 3 + 1], c = I[t * 3 + 2], ka = K[a], kb = K[b], kc = K[c]; if (!ka || !kb || !kc) continue;
                const xa = X[a], ya = Y[a], ux = X[b] - xa, uy = Y[b] - ya, vx = X[c] - xa, vy = Y[c] - ya, two = ux * vy - uy * vx; if (q === 3 ? two === 0 : two <= 0) continue;
                const x0 = Math.max(0, Math.ceil(xa + Math.min(0, ux, vx) - 0.5)), x1 = Math.min(W - 1, Math.floor(xa + Math.max(0, ux, vx) - 0.5)); if (x0 > x1) continue; const y0 = Math.max(0, Math.ceil(ya + Math.min(0, uy, vy) - 0.5)), y1 = Math.min(H - 1, Math.floor(ya + Math.max(0, uy, vy) - 0.5));
                for (let y = y0; y <= y1; y++) for (let x = x0, o = y * W + x0; x <= x1; x++, o++) { const qx = x + 0.5 - xa, qy = y + 0.5 - ya, u = (qx * vy - qy * vx) / two, v = (ux * qy - uy * qx) / two; if (u < 0 || v < 0 || u + v > 1) continue; const k = ka + (kb - ka) * u + (kc - ka) * v; if (k > depth[o]) { depth[o] = k; who[o] = t; } }
            }
            for (let i = 0; i < who.length; i++) if (who[i] >= 0) seen[who[i]] = 1;
        };
        sweep(false); sweep(true); // small things on walls are not drawn from the furthest platform, so they hide nothing
    }
}
