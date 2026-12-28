// The page leaves out what cannot be seen, a patch of triangles at a time (game/page/patch.js). Whatever it leaves out must face
// away, lie outside the picture, or be finer than a point of it: one wrong patch is a hole in a wall that shows from one spot only.
export default async (p, ok) => {
    await p.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; paused = false; clk = 13 * HOUR; });
    const n = await p.evaluate(() => benchViews().length), sum = { all: 0, left: 0, tested: 0 }, bad = [], whole = [];
    for (let i = 0; i < n; i++) {
        const r = await p.evaluate((i) => {
            const v = benchViews()[i], yaw = i * 1.7, out = { bad: [], whole: [], all: 0, left: 0, tested: 0 }; for (let k = 0; k < 3; k++) { Object.assign(P, { x: v[1], y: v[2] + 0.02, z: v[3], pitch: v[4], yaw, vx: 0, vy: 0, vz: 0 }); frame(1 / 60); }
            const V = VIEW9, e = V.e, h = V.points * V.th, add = PIECES.add; let got = null; PIECES.add = (a, c) => got.push([a, c]);
            for (const m of inView) {
                const q = m.lies; if (!q?.rows || q.rows.length < 24 || m.material !== MAT.main) continue; const I = m.geometry.index.array, far = m.geometry.userData.afar, A = m.geometry.attributes.position.array, C = m.geometry.attributes.acol.array, Q = patchUp(A, I, far && farOf(far, I.length / 3)), M = m.matrixWorld.elements, seen = new Uint8Array(q.nw);
                got = []; const at9 = HIDDEN.at, T9 = { ...TUFTS }; HIDDEN.at = null; const far9 = V.afar; V.afar = 0; TUFTS.large = TUFTS.small = 1e-6; seenPatches(q, true); seenPatches(q, false); HIDDEN.at = at9; V.afar = far9; Object.assign(TUFTS, T9); for (const [a, c] of got) if (a < q.nw) seen.fill(1, a, a + c);
                { const sum9 = (L) => { let a = 0, b = 0; for (let t = 0; t < L.length; t += 3) { const k = L[t] * 7 + L[t + 1] * 13 + L[t + 2] * 31; a += k; b = (b ^ Math.imul(k, 2654435761)) >>> 0; } return a + " " + b; }; if (Q.index.length !== I.length || sum9(I) !== sum9(Q.index)) out.whole.push(i); }
                const pl = platAt(m.ball.center.x);
                for (let t = 0; t < q.nw; t += 3) {
                    out.all++; if (seen[t]) continue; out.left++; if (out.left % 5) continue; out.tested++;
                    const T = [0, 1, 2].map((j) => { const o = Q.index[t + j] * 3, x = M[0] * A[o] + M[8] * A[o + 2] + M[12], z = M[2] * A[o] + M[10] * A[o + 2] + M[14]; let y = A[o + 1]; const deep = C[(o / 3) * 4 + 3] >= 224; y += deep && RISE.at[pl].length ? riseAt(x, y - 0.5, z) : risen(pl, x, y, z); const X = x - V.x, Y = y - V.y, Z = z - V.z; return [X * e[0] + Y * e[1] + Z * e[2], X * e[4] + Y * e[5] + Z * e[6], -(X * e[8] + Y * e[9] + Z * e[10])]; });
                    const [a, b, c] = T, k = [0, 1, 2].map((j) => [b[j] - a[j], c[j] - a[j]]), N = [k[1][0] * k[2][1] - k[2][0] * k[1][1], k[2][0] * k[0][1] - k[0][0] * k[2][1], k[0][0] * k[1][1] - k[1][0] * k[0][1]], l = Math.hypot(...N) || 1;
                    // depth counts forward, so the triangle turns the other way round
                    if ((N[0] * a[0] + N[1] * a[1] + N[2] * a[2]) / l < 0.05) continue; if (T.every((q) => q[2] < 0.05)) continue; const near = Math.max(0.05, Math.min(...T.map((q) => q[2])));
                    if ([(q) => q[0] > q[2] * V.tw, (q) => -q[0] > q[2] * V.tw, (q) => q[1] > q[2] * V.th, (q) => -q[1] > q[2] * V.th].some((f) => T.every(f))) continue;
                    const size = Math.max(...T.map((q, j) => Math.hypot(...[0, 1, 2].map((n) => q[n] - T[(j + 1) % 3][n])))); if (size * V.points / near < 2.2 || l / size * V.points / near < 0.5) continue;
                    if (out.bad.length < 5) out.bad.push([v[0], markAt(m.geometry, 0)[0] || m.name, T.map((q) => q.map((w) => +w.toFixed(2))).join(" / ")]);
                }
            }
            PIECES.add = add; got = null; gc(); /* a copy of every mesh, gigabytes by the last view */ return out;
        }, i);
        for (const k in sum) sum[k] += r[k]; bad.push(...r.bad); whole.push(...r.whole);
    }
    ok("patches hold the very triangles of the mesh", !whole.length, whole);
    ok("what is left out cannot be seen", !bad.length && sum.tested > 1e6, bad.length ? bad : `${sum.tested} of ${sum.left} looked at`);
    ok("most of what cannot be seen is left out", sum.left > sum.all * 0.6, `${sum.left} of ${sum.all}`);
};
