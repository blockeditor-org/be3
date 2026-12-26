'use strict';
// What stands behind something else. From every picture or two a small one of its depths is kept, about fifty points across, each the
// furthest that was seen there. It comes back from the graphics card two or three pictures later, without anybody waiting for it, and
// whatever would lie behind it everywhere is not even sent. Because the eye has moved on by then, each point also stands for those around it.
const HIDDEN = { w: 0, h: 0, rt: null, q: [], free: [], maps: [], at: null, tick: 0, use: true, left: 0, asked: 0 };
const HIDE_FS = `precision highp float; precision highp int; uniform highp sampler2D uZ; uniform vec3 uNF; uniform float uS; out vec4 o;
void main(){ivec2 a=ivec2(floor((gl_FragCoord.xy-.5)*uS)),b=min(ivec2(ceil((gl_FragCoord.xy+.5)*uS)),textureSize(uZ,0));float m=0.;bool open=a.x>=b.x||a.y>=b.y;
  for(int y=a.y;y<b.y;y++)for(int x=a.x;x<b.x;x++){float d=texelFetch(uZ,ivec2(x,y),0).r;if(d<.05||d>=1.)open=true;else m=max(m,d);}
  bool far=m>=.5;vec2 r=far?vec2(40.,uNF.z):uNF.xy;float k=r.x*r.y/(r.y-(far?m*2.-1.:(m-.05)/.45)*(r.y-r.x));
  float v=open?1.:clamp(log2(max(k,1.))/12.,0.,.9999);v=ceil(v*65535.);o=vec4(floor(v/256.),mod(v,256.),0.,255.)/255.;}`;
const hidePass = { src: HIDE_FS };
/** Some browsers (Chrome 159 for one) wait for the graphics card in getBufferSubData even when what is asked for has long been there, which costs far more
 *  than is won by leaving out what is hidden. Whoever waits twice as long as it is worth, over a few pictures, does without from then on. */
function waits(d) { const H = HIDDEN; H.cost = (H.cost || 0) * .9 + Math.min(d, 8) * .1; if (++H.asked < 4 || H.cost < .35) return false; H.use = false; H.at = null; jot(`reading depths back holds the picture up by ${d.toFixed(1)} ms: hidden things are drawn from now on`); return true; }
/** After the city has been drawn, with the eye as it was drawn from. */
function hiddenAsk(rt, c, now = false) {
  const H = HIDDEN, gl = renderer.getContext(); if (!H.use || !now && (!game.brisk && ++H.tick % 2 || H.q.length > 2)) return; const s = Math.max(6, Math.round(Math.min(rt.width, rt.height) / 56)), w = Math.ceil(rt.width / s), h = Math.ceil(rt.height / s);
  if (w !== H.w || h !== H.h) { H.rt?.dispose(); H.rt = new THREE.WebGLRenderTarget(w, h, { depthBuffer: false, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter }); for (const f of [...H.q, ...H.free]) { if (f.s) gl.deleteSync(f.s); gl.deleteBuffer(f.b); } H.q.length = H.free.length = 0; H.at = null; H.w = w; H.h = h; H.maps = []; for (let a = w, b = h; ; a = a + 1 >> 1, b = b + 1 >> 1) { H.maps.push({ w: a, h: b, d: new Float32Array(a * b) }); if (a < 2 && b < 2) break; } H.px = new Uint8Array(w * h * 4); H.t = new Float32Array(w * h); }
  pass(hidePass, { uZ: { value: rt.depthTexture }, uNF: { value: new THREE.Vector3(c.near, 42, c.far) }, uS: { value: s } }, H.rt); const f = H.free.pop() || { b: null, s: null, e: new Float32Array(16) }, V = VIEW9; f.e.set(V.e); f.x = V.x; f.y = V.y; f.z = V.z; f.tw = V.tw0; f.th = V.th0; f.wide = rt.width / s / w; f.high = rt.height / s / h;
  if (now) { gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, H.px); hiddenMap(f); H.free.push(f); return; }
  if (!f.b) { f.b = gl.createBuffer(); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, f.b); gl.bufferData(gl.PIXEL_PACK_BUFFER, w * h * 4, gl.STREAM_READ); } else gl.bindBuffer(gl.PIXEL_PACK_BUFFER, f.b); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, 0); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); f.s = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); H.q.push(f);
}
/** Before the next picture: the newest that has come back is the one to go by, unless the eye has jumped since. */
function hiddenTake() {
  const H = HIDDEN, gl = renderer.getContext(), V = VIEW9; let got = null; while (H.q.length && gl.getSyncParameter(H.q[0].s, gl.SYNC_STATUS) === gl.SIGNALED) { const f = H.q.shift(); gl.deleteSync(f.s); f.s = null; if (got) H.free.push(got); got = f; }
  if (got) { const t = performance.now(); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, got.b); gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, H.px); const d = performance.now() - t; if (bench) took('of it: fetching the depths', d); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null); H.free.push(got); if (waits(d)) return; hiddenMap(got); }
  const a = H.at; if (!a) return; if (!H.use || performance.now() - a.t > 400 || (a.x - V.x) ** 2 + (a.y - V.y) ** 2 + (a.z - V.z) ** 2 > a.gone ** 2) { H.at = null; return; } a.still = a.e[8] * V.e[8] + a.e[9] * V.e[9] + a.e[10] * V.e[10] > .99999;
}
/** Metres from the bytes, each point the furthest of the 25 around it, and then coarser and coarser ones. */
function hiddenMap(f) {
  const H = HIDDEN, { w, h, px, t } = H, D = H.maps[0].d, V = VIEW9, gone = Math.hypot(f.x - V.x, f.y - V.y, f.z - V.z) * 2 + .01, near = gone * 32; /* a step to the side shows what was behind the nearest things */
  for (let i = 0, n = w * h; i < n; i++) { const d = LOG12[px[i * 4] << 4 | px[i * 4 + 1] >> 4]; D[i] = d < near ? 1e6 : d; }
  for (let y = 0; y < h; y++) for (let x = 0, o = y * w; x < w; x++) { let m = 0; for (let k = x > 2 ? x - 2 : 0, e = x + 2 < w ? x + 2 : w - 1; k <= e; k++) if (D[o + k] > m) m = D[o + k]; t[o + x] = m; }
  for (let y = 0; y < h; y++) { const a = y > 2 ? y - 2 : 0, e = y + 2 < h ? y + 2 : h - 1; for (let x = 0; x < w; x++) { let m = 0; for (let k = a; k <= e; k++) if (t[k * w + x] > m) m = t[k * w + x]; D[y * w + x] = m; } }
  for (let l = 1; l < H.maps.length; l++) { const A = H.maps[l - 1], B2 = H.maps[l]; for (let y = 0; y < B2.h; y++) for (let x = 0; x < B2.w; x++) { let m = 0; for (let j = y * 2; j < y * 2 + 2 && j < A.h; j++) for (let i = x * 2; i < x * 2 + 2 && i < A.w; i++) if (A.d[j * A.w + i] > m) m = A.d[j * A.w + i]; B2.d[y * B2.w + x] = m; } }
  H.at = { x: f.x, y: f.y, z: f.z, e: Float32Array.from(f.e), tw: f.tw, th: f.th, wide: f.wide, high: f.high, t: performance.now(), still: false, gone };
}
/** What the upper twelve bits stand for, rounded up. */
const LOG12 = new Float32Array(4096).map((_, i) => i > 4093 ? 1e6 : 2 ** ((i + 1) / 4096 * 12) * 1.002 + .05);
/** Whether a ball, where it is drawn, lies behind what was seen. Only for what has stood there all along. */
function hiddenBall(X, Y, Z, r) {
  const H = HIDDEN, a = H.at; if (a === null) return false; const e = a.e, x = X - a.x, y = Y - a.y, z = Z - a.z, k = -(x * e[8] + y * e[9] + z * e[10]), n = k - r; if (n < 2) return false; const u = x * e[0] + y * e[1] + z * e[2], v = x * e[4] + y * e[5] + z * e[6], w = H.w, h = H.h, mu = .5 * w * a.wide, mv = .5 * h * a.high, su = mu / a.tw, sv = mv / a.th, f = k + r;
  let u0 = (u - r) / (u < r ? n : f) * su + mu, u1 = (u + r) / (u > -r ? n : f) * su + mu, v0 = (v - r) / (v < r ? n : f) * sv + mv, v1 = (v + r) / (v > -r ? n : f) * sv + mv; if (u1 < 0 || v1 < 0 || u0 >= w || v0 >= h) return false;
  if (u0 < 0 || v0 < 0 || u1 >= w || v1 >= h) { if (!a.still) return false; if (u0 < 0) u0 = 0; if (v0 < 0) v0 = 0; if (u1 >= w) u1 = w - 1; if (v1 >= h) v1 = h - 1; }
  let s = Math.max(u1 - u0, v1 - v0), l = 0; while (s > 1.5) { s /= 2; l++; } const M = H.maps[l < H.maps.length ? l : H.maps.length - 1], D = M.d, q = M.w, i0 = u0 >> l, i1 = u1 >> l, j1 = v1 >> l; for (let j = v0 >> l; j <= j1; j++) for (let i = i0; i <= i1; i++) if (D[j * q + i] > n) return false; H.left++; return true;
}
folk.hides = (x, y, z) => HIDDEN.at !== null && hiddenBall(x, y + riseAt(x, y, z), z, 1.5);
