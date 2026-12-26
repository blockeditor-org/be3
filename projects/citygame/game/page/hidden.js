'use strict';
// What stands behind something else is not even sent to the graphics card. A worker (page/cover.js) draws the large walls of the city into a
// small picture of depths, about fifty points across, each the furthest that is to be seen there. It is a picture or two old when it
// comes back, so it reaches further than the view does, and each point also stands for those around it.
const HIDDEN = { w: 0, h: 0, maps: [], at: null, got: null, use: true, left: 0, busy: 0, cost: 0, worker: null, spare: null, x: 0, y: 0, z: 0, yaw: 0, t: 0, speed: 0 };
/** Notes the large faces of what is being put into the buffers: P9 where its points are, U what they rise by, I which make a triangle, counting from v0; Q its patches. */
function coverFrom(P9, U9, I, v0, n, Q, pane) {
  const H = HIDDEN; if (!H.use) return; if (!H.worker) { const no = e => { H.use = false; H.at = H.got = null; jot('nothing says what is hidden: ' + (e?.message || 'no worker')); }; try { H.worker = new Worker('page/cover.js'); H.worker.onerror = no; H.worker.onmessage = ({ data }) => { H.busy = 0; H.cost = H.cost ? H.cost * .9 + data.took * .1 : data.took; H.got = data; }; } catch (e) { return no(e); } }
  let L = new Float32Array(20480), k = 0; const at = (v, i) => P9[v * 3 + i] + (i === 1 ? U9[v * 2] / 4095.875 : 0), go = (i, e) => { for (; i < e; i += 3) {
    const a = I[i] - v0, b = I[i + 1] - v0, c = I[i + 2] - v0, ax = P9[a * 3], ay = at(a, 1), az = P9[a * 3 + 2], bx = P9[b * 3] - ax, by = at(b, 1) - ay, bz = P9[b * 3 + 2] - az, cx = P9[c * 3] - ax, cy = at(c, 1) - ay, cz = P9[c * 3 + 2] - az, two = Math.sqrt((by * cz - bz * cy) ** 2 + (bz * cx - bx * cz) ** 2 + (bx * cy - by * cx) ** 2); if (two < WALLS9.least) continue; if (k === L.length) { const M = new Float32Array(k * 2); M.set(L); L = M; }
    let four = false; if (i + 5 < e && I[i + 3] - v0 === a && I[i + 4] - v0 === c) { const d = I[i + 5] - v0; four = Math.abs(P9[d * 3] - ax - cx + bx) + Math.abs(at(d, 1) - ay - cy + by) + Math.abs(P9[d * 3 + 2] - az - cz + bz) < .004; } // the fourth corner lies across from b
    if (!four && two < WALLS9.least * 2) continue; L[k] = ax; L[k + 1] = ay; L[k + 2] = az; L[k + 3] = bx; L[k + 4] = by; L[k + 5] = bz; L[k + 6] = four ? cx - bx : cx; L[k + 7] = four ? cy - by : cy; L[k + 8] = four ? cz - bz : cz; L[k + 9] = pane ? 2 : four ? 1 : 0; if (pane && !four) continue; k += 10; if (four) i += 3; } };
  if (!Q) go(0, n); else for (let q = 0; q < Q.rows.length; q += PATCH.row) if (Q.rows[q + 6] > .3 && Q.rows[q + 13] >= 0) go(Q.rows[q], Q.rows[q] + Q.rows[q + 1]); if (k) { L = L.slice(0, k); H.worker.postMessage({ L }, [L.buffer]); }
}
/** Once the city lies in its buffers. */
function hiddenStart() { HIDDEN.worker?.postMessage({ all: 1 }); }
/** Asks for the depths around the eye as the picture was just drawn. `gone` is how far it may have moved by the time they are used. */
function hiddenAsk(gone = 0) {
  const H = HIDDEN, V = VIEW9; if (!gone && PIECES.tris < 25e4) return; /* too little to be worth it */ const now = performance.now(), dt = now - H.t, moved = Math.hypot(V.x - H.x, V.y - H.y, V.z - H.z); if (!H.use || !H.worker || H.busy && now - H.busy < 3000) return; H.speed = dt > 0 && moved < 6 ? Math.max(moved / dt, H.speed * .8) : 0; const yaw = Math.atan2(V.e[8], V.e[10]), turned = Math.atan2(Math.sin(yaw - H.yaw), Math.cos(yaw - H.yaw)), on = gone || dt > 200 ? 0 : clamp(turned, -.35, .35) /* it will be used about as long from now as the last one was asked for before */; H.yaw = yaw; H.x = V.x; H.y = V.y; H.z = V.z; H.t = now; if (H.at?.still && !moved && !gone) { H.at.t = now; return; }
  gone ||= H.speed * 100 + .02; if (gone > 4) return; const s = Math.min(V.tw0, V.th0) / 28, w = Math.ceil(2 * (V.tw0 + .2) / s), h = Math.ceil(2 * (V.th0 + .08) / s), n = coverSize(w, h), D = H.spare?.length === n ? H.spare : new Float32Array(n); H.spare = null; H.busy = now;
  H.worker.postMessage({ x: V.x, y: V.y, z: V.z, e: turnedBy(V.e, on), tw: w * s / 2, th: h * s / 2, w, h, near: gone * 32 /* a step to the side shows what was behind the nearest things */, gone, t: now, D }, [D.buffer]);
}
/** The same eye, turned about the upright by so much. */
function turnedBy(e, a) { const o = Float32Array.from(e), c = Math.cos(a), s = Math.sin(a); for (const i of [0, 4, 8]) { o[i] = e[i] * c + e[i + 2] * s; o[i + 2] = e[i + 2] * c - e[i] * s; } return o; }
/** Before the next picture: the newest that has come back is the one to go by, unless the eye has jumped since. */
function hiddenTake() {
  const H = HIDDEN, V = VIEW9, f = H.got; if (f) { H.got = null; if (H.at) H.spare = H.at.D; H.at = f; H.w = f.w; H.h = f.h; H.maps.length = 0; for (let a = f.w, b = f.h, o = 0; ; a = a + 1 >> 1, b = b + 1 >> 1) { H.maps.push({ w: a, h: b, d: f.D.subarray(o, o += a * b) }); if (a < 2 && b < 2) break; } }
  const a = H.at; if (!a) return; if (!H.use || DEEP.on || performance.now() - a.t > 400 || (a.x - V.x) ** 2 + (a.y - V.y) ** 2 + (a.z - V.z) ** 2 > a.gone ** 2) { H.at = null; return; } a.still = a.e[8] * V.e[8] + a.e[9] * V.e[9] + a.e[10] * V.e[10] > .99999;
}
/** Whether a ball, where it is drawn, lies behind what was seen. Only for what has stood there all along. */
function hiddenBall(X, Y, Z, r) {
  const H = HIDDEN, a = H.at; if (a === null) return false; const e = a.e, x = X - a.x, y = Y - a.y, z = Z - a.z, k = -(x * e[8] + y * e[9] + z * e[10]), n = k - r; if (n < 2) return false; const u = x * e[0] + y * e[1] + z * e[2], v = x * e[4] + y * e[5] + z * e[6], w = H.w, h = H.h, mu = .5 * w, mv = .5 * h, su = mu / a.tw, sv = mv / a.th, f = k + r;
  let u0 = (u - r) / (u < r ? n : f) * su + mu, u1 = (u + r) / (u > -r ? n : f) * su + mu, v0 = (v - r) / (v < r ? n : f) * sv + mv, v1 = (v + r) / (v > -r ? n : f) * sv + mv; if (u1 < 0 || v1 < 0 || u0 >= w || v0 >= h) return false;
  if (u0 < 0 || v0 < 0 || u1 >= w || v1 >= h) { if (!a.still) return false; if (u0 < 0) u0 = 0; if (v0 < 0) v0 = 0; if (u1 >= w) u1 = w - 1; if (v1 >= h) v1 = h - 1; }
  let s = Math.max(u1 - u0, v1 - v0), l = 0; while (s > 1.5) { s /= 2; l++; } const M = H.maps[l < H.maps.length ? l : H.maps.length - 1], D = M.d, q = M.w, i0 = u0 >> l, i1 = u1 >> l, j1 = v1 >> l; for (let j = v0 >> l; j <= j1; j++) for (let i = i0; i <= i1; i++) if (D[j * q + i] > n) return false; H.left++; return true;
}
folk.hides = (x, y, z) => HIDDEN.at !== null && hiddenBall(x, y + riseAt(x, y, z), z, 1.5);
