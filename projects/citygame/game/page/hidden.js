'use strict';
// What stands behind something else is not even sent to the graphics card. A worker (page/cover.js) draws the large walls of the city into a
// small picture of depths, about fifty points across, each the furthest that is to be seen there. It is a picture or two old when it
// comes back, so it reaches further than the view does, and each point also stands for those around it.
if (TOUCH) { FINE9 = FIT9.least; FIT9.on = true; } // not in page/choose.js: the worker runs that too, and knows no screen
/** The worker that says what is hidden and draws up the lists, or null if the browser allows none. */
function helper9() {
  const H = HIDDEN; if (H.worker !== undefined) return H.worker; const no = e => { H.use = false; H.at = H.got = H.worker = null; H.busy = 0; ORDER.busy = false; jot('nobody helps to choose what is drawn: ' + (e?.message || 'no worker')); };
  try { H.worker = new Worker('page/cover.js'); H.worker.onerror = no; H.worker.onmessage = ({ data }) => { if (data.shot) { if (AFAR.next?.n === data.shot) AFAR.next.got = data; return; } if (data.list) { const o = ORDER; if (data.n === o.n && o.busy) o.got = data; else o.spare = data.list; return; } H.busy = 0; H.cost = H.cost ? H.cost * .9 + data.took * .1 : data.took; H.got = data; }; } catch (e) { no(e); } return H.worker;
}
/** Notes the large faces of what is being put into the buffers: P9 where its points are, U what they rise by, I which make a triangle, counting from v0; Q its patches. */
function coverFrom(P9, U9, I, v0, n, Q, pane) {
  const w = helper9(); if (!w) return;
  let L = new Float32Array(20480), k = 0; const at = (v, i) => P9[v * 3 + i] + (i === 1 ? U9[v * 2] / 4095.875 : 0), go = (i, e) => { for (; i < e; i += 3) {
    const a = I[i] - v0, b = I[i + 1] - v0, c = I[i + 2] - v0, ax = P9[a * 3], ay = at(a, 1), az = P9[a * 3 + 2], bx = P9[b * 3] - ax, by = at(b, 1) - ay, bz = P9[b * 3 + 2] - az, cx = P9[c * 3] - ax, cy = at(c, 1) - ay, cz = P9[c * 3 + 2] - az, two = Math.sqrt((by * cz - bz * cy) ** 2 + (bz * cx - bx * cz) ** 2 + (bx * cy - by * cx) ** 2); if (two < WALLS9.least) continue; if (k === L.length) { const M = new Float32Array(k * 2); M.set(L); L = M; }
    let four = false; if (i + 5 < e && I[i + 3] - v0 === a && I[i + 4] - v0 === c) { const d = I[i + 5] - v0; four = Math.abs(P9[d * 3] - ax - cx + bx) + Math.abs(at(d, 1) - ay - cy + by) + Math.abs(P9[d * 3 + 2] - az - cz + bz) < .004; } // the fourth corner lies across from b
    if (!four && two < WALLS9.least * 2) continue; L[k] = ax; L[k + 1] = ay; L[k + 2] = az; L[k + 3] = bx; L[k + 4] = by; L[k + 5] = bz; L[k + 6] = four ? cx - bx : cx; L[k + 7] = four ? cy - by : cy; L[k + 8] = four ? cz - bz : cz; L[k + 9] = pane ? 2 : four ? 1 : 0; if (pane && !four) continue; k += 10; if (four) i += 3; } };
  if (!Q) go(0, n); else for (let q = 0; q < Q.rows.length; q += PATCH.row) if (Q.rows[q + 6] > .3 && Q.rows[q + 13] >= 0) go(Q.rows[q], Q.rows[q] + Q.rows[q + 1]); if (k) { L = L.slice(0, k); w.postMessage({ L }, [L.buffer]); }
}
/** Once the city lies in its buffers. */
function hiddenStart() { HIDDEN.worker?.postMessage({ all: 1 }); }
/** Asks for the depths around the eye as the picture was just drawn. `gone` is how far it may have moved by the time they are used. */
function hiddenAsk(gone = 0) {
  const H = HIDDEN, V = VIEW9; if (!gone && PIECES.tris < 8e4) return; /* too little to be worth it */ const now = performance.now(), dt = now - H.t, moved = Math.hypot(V.x - H.x, V.y - H.y, V.z - H.z); if (!H.use || !H.worker || H.busy && now - H.busy < 3000) return; H.speed = dt > 0 && moved < 6 ? Math.max(moved / dt, H.speed * .8) : 0; const yaw = Math.atan2(V.e[8], V.e[10]), turned = Math.atan2(Math.sin(yaw - H.yaw), Math.cos(yaw - H.yaw)), on = gone || dt > 200 ? 0 : clamp(turned, -.35, .35) /* it will be used about as long from now as the last one was asked for before */; H.yaw = yaw; H.x = V.x; H.y = V.y; H.z = V.z; H.t = now; if (H.at?.still && !moved && !gone) { H.at.t = now; return; }
  gone ||= H.speed * 150 + .02; if (gone > 4) return; const s = Math.min(V.tw0, V.th0) / 28, w = Math.ceil(2 * (V.tw0 + .2) / s), h = Math.ceil(2 * (V.th0 + .08) / s), n = coverSize(w, h), D = H.spare?.length === n ? H.spare : new Float32Array(n); H.spare = null; H.busy = now;
  H.worker.postMessage({ x: V.x, y: V.y, z: V.z, e: turnedBy(V.e, on), tw: w * s / 2, th: h * s / 2, w, h, near: gone * 32 /* a step to the side shows what was behind the nearest things */, gone, t: now, D }, [D.buffer]);
}
/** The same eye, turned about the upright by so much. */
function turnedBy(e, a) { const o = Float32Array.from(e), c = Math.cos(a), s = Math.sin(a); for (const i of [0, 4, 8]) { o[i] = e[i] * c + e[i + 2] * s; o[i + 2] = e[i + 2] * c - e[i] * s; } return o; }
folk.hides = (x, y, z) => HIDDEN.at !== null && hiddenBall(x, y + riseAt(x, y, z), z, 1.5);
