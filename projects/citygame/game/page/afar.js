// The other platforms as one sees them from here. They hang more than a hundred metres off, and yet they have more triangles than the
// street one stands in. So each is painted into a picture of its own, a bit with every picture of the game, and that hangs in its place
// until one has walked far enough to see it from another side. The picture knows how far off each of its points is, and so
// trains and people still pass before and behind what they should.
/** `at`: the finished picture of each platform; `next`: the one being painted; `want`, `shown`: a bit for each platform that is in view, and that hangs there as a picture. */
const AFAR = { on: false /* see applyPicture() */, size: 768, bits: 36000 /* triangles at a time */, at: [], next: null, spare: [], want: 0, shown: 0, n: 0, box: [], quads: [], painted: 0, scene: null, index: null };
const AFAR_VS = `uniform vec3 uE,uO,uX,uY;uniform float uK;out vec2 vU;out vec2 zwB;flat out vec2 zwA;
void main(){vU=uv;vec3 d=uO+uX*uv.x+uY*uv.y;vec4 b=projectionMatrix*viewMatrix*vec4(d,0.),a=projectionMatrix*viewMatrix*vec4(uE,1.);zwA=a.zw;zwB=b.zw;gl_Position=a+b*uK;}`;
const AFAR_FS = `precision highp float;uniform highp sampler2D uT;uniform vec2 uN;in vec2 vU;in vec2 zwB;flat in vec2 zwA;out vec4 o;
void main(){vec2 p=vU*uN-.5,f=fract(p);ivec2 i=ivec2(floor(p)),z=ivec2(uN)-1;vec3 c=vec3(0);float w=0.,m=0.,k=0.;
  for(int j=0;j<4;j++){ivec2 e=ivec2(j&1,j>>1);vec4 t=texelFetch(uT,clamp(i+e,ivec2(0),z),0);float q=(e.x==1?f.x:1.-f.x)*(e.y==1?f.y:1.-f.y);if(t.a<=0.)continue;c+=t.rgb*q;w+=q;if(q>m){m=q;k=t.a;}}
  if(w<.5)discard;vec2 zw=zwA+zwB*k;gl_FragDepth=clamp(.75+.25*zw.x/zw.y,.5,.99999);o=vec4(c/w,zw.y);}`;
/** How far one may walk before the picture of platform p is off by more than about a point of the screen. */
function afarStride(p) { const d = Math.abs(VIEW9.x - PLAT[p].cx), n = Math.max(30, d - 105); return 1.3 / (VIEW9.points * (1 / n - 1 / (d + 105)) / 2); }
const afarMoved = q => Math.hypot(q.x - VIEW9.x, q.y - VIEW9.y, q.z - VIEW9.z);
/** The platforms that need not be drawn, since their pictures will do. */
function afarReady() { const A = AFAR; let k = 0; if (A.on && !DEEP.on && HIDDEN.worker) for (const p of PS) if (A.at[p] && VIEW9.afar >> p & 1 && afarMoved(A.at[p]) < afarStride(p) * 7) k |= 1 << p; return k; }
/** A new picture of platform p: where it is painted from, what fits into it, and what has to be drawn for it. */
function afarBegin(p) {
  const A = AFAR, V = VIEW9; A.box[p] ??= (() => { const o = new THREE.Box3(); for (const m of FIXED) if (m.lies?.p === p) o.union(new THREE.Box3().setFromCenterAndSize(m.ball.center, new THREE.Vector3(1, 1, 1).multiplyScalar(m.ball.radius * 2))); for (const k of ['x', 'z']) { const c = k === 'x' ? PLAT[p].cx : 0; o.min[k] = Math.max(o.min[k], c - 125); o.max[k] = Math.min(o.max[k], c + 125); } o.min.y = Math.max(o.min.y, -60); return o; })(); const b = A.box[p];
  const cam = new THREE.PerspectiveCamera(), q = new THREE.Vector3(), eye = new THREE.Vector3(V.x, V.y, V.z); cam.position.copy(eye); b.getCenter(q); cam.lookAt(q); cam.updateMatrixWorld(); const e = cam.matrixWorld.elements; let l = 9, r = -9, u = 9, t = -9, n = 1e9, f = 0;
  for (let i = 0; i < 8; i++) { const x = (i & 1 ? b.max.x : b.min.x) - V.x, y = (i & 2 ? b.max.y : b.min.y) - V.y, z = (i & 4 ? b.max.z : b.min.z) - V.z, k = -(x * e[8] + y * e[9] + z * e[10]), a = (x * e[0] + y * e[1] + z * e[2]) / k, c = (x * e[4] + y * e[5] + z * e[6]) / k; if (k < 10) return; l = Math.min(l, a); r = Math.max(r, a); u = Math.min(u, c); t = Math.max(t, c); n = Math.min(n, k); f = Math.max(f, k); }
  const s = Math.min(V.points * 1.4, A.size / (r - l), A.size / (t - u)), w = Math.floor((r - l) * s), h = Math.floor((t - u) * s); n = Math.max(8, n - 3); f += 3; cam.projectionMatrix.makePerspective(l * n, r * n, t * n, u * n, n, f); cam.projectionMatrixInverse.copy(cam.projectionMatrix).invert(); cam.updateProjectionMatrix = () => {};
  const tw = Math.max(-l, r), th = Math.max(-u, t), view = { x: V.x, y: V.y, z: V.z, e: Float32Array.from(e), tw, th, tw0: tw, th0: th, lw: Math.hypot(1, tw), lh: Math.hypot(1, th), points: s, afar: 1 << p };
  const plan = batches.map(() => [[], []]); for (const m of FIXED) { const L = m.lies; if (!L || L.p !== p || !m.visible || L.b.name.startsWith('glass ') || L.b === batches.rooms || L.b === batches.names) continue; plan[batches.indexOf(L.b)][0].push(L.id); }
  let rt = A.spare.pop(); if (!rt) { rt = new THREE.WebGLRenderTarget(A.size, A.size, { type: THREE.HalfFloatType, magFilter: THREE.NearestFilter, minFilter: THREE.NearestFilter, depthBuffer: true }); rt.scissorTest = true; } rt.viewport.set(0, 0, w, h); rt.scissor.set(0, 0, w, h);
  A.next = { p, x: V.x, y: V.y, z: V.z, eye: U.uEye.value.clone(), cam, rt, w, h, l, r, u, t, k: 2 / (1 / n + 1 / f), n: ++A.n, got: null, b: 0, done: 0, day: U.uDay.value, since: performance.now() };
  HIDDEN.worker.postMessage({ shot: A.n, plan, view, fine: 1.4, hide: false, now: performance.now() });
}
const afarMat = b => { const m = b.sides[0].mat9 || b.sides[0].material, A = AFAR.mats ??= new Map(), k = m.id + '-' + LOOK.fine + LOOK.lamps; if (!A.has(k)) A.set(k, rawOf(m)); return A.get(k); };
/** The surfaces look different from now on: all of them have to be painted again. */
function afarAnew() { const A = AFAR; A.scene?.children.forEach((m, i) => { m.material = afarMat(batches[i]); }); for (const q of A.at) if (q) q.day = -9; if (A.next) { A.spare.push(A.next.rt); A.next = null; } }
/** Paints a bit more of it. */
function afarPaint() {
  const A = AFAR, q = A.next, { list, table } = q.got, gl = renderer.getContext();
  if (!A.scene) { A.scene = new THREE.Scene(); A.scene.matrixWorldAutoUpdate = false; const b = gl.createBuffer(), was = gl.getParameter(gl.VERTEX_ARRAY_BINDING); gl.bindVertexArray(null); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, null); gl.bindVertexArray(was); A.index = new THREE.GLBufferAttribute(b, gl.UNSIGNED_INT, 1, 4, 0); for (const c of batches) { const g = new THREE.BufferGeometry(); for (const k in c.g.attributes) g.setAttribute(k, c.g.attributes[k]); g.setIndex(A.index); g.boundingSphere = c.g.boundingSphere; const m = new THREE.Mesh(g, afarMat(c)); m.frustumCulled = false; m.matrixAutoUpdate = m.matrixWorldAutoUpdate = false; A.scene.add(m); } }
  const from = q.done; let n = 0; for (const m of A.scene.children) m.visible = false; for (; q.b < table.length && n < A.bits * 3; q.b++) { const [at, far] = table[q.b], a = Math.max(at, q.done), c = Math.min(at + far - a, A.bits * 3 - n); if (c > 0) { const m = A.scene.children[q.b]; m.visible = true; m.geometry.setDrawRange(a - from, c); n = a + c - from; q.done = a + c; } if (q.done < at + far) break; }
  gl.bindBuffer(gl.COPY_WRITE_BUFFER, A.index.buffer); gl.bufferData(gl.COPY_WRITE_BUFFER, list, gl.DYNAMIC_DRAW, from, Math.max(1, n)); gl.bindBuffer(gl.COPY_WRITE_BUFFER, null); A.index.count = n;
  const eye = U.uEye.value.clone(); U.uEye.value.copy(q.eye); renderer.setRenderTarget(q.rt); if (!from) { renderer.setClearColor(0, 0); renderer.clear(); } if (n) renderer.render(A.scene, q.cam); U.uEye.value.copy(eye); if (q.b < table.length) return; gl.invalidateFramebuffer(gl.FRAMEBUFFER, [gl.DEPTH_ATTACHMENT]);
  const old = A.at[q.p]; if (old) A.spare.push(old.rt); A.at[q.p] = q; A.next = null; A.painted++; HIDDEN.worker?.postMessage({ back: list }, [list.buffer]); q.got = null;
  const m = A.quads[q.p] ??= (() => { const m = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: AFAR_VS, fragmentShader: AFAR_FS, blending: THREE.NoBlending, side: THREE.DoubleSide, uniforms: { uT: { value: null }, uN: { value: new THREE.Vector2() }, uE: { value: new THREE.Vector3() }, uO: { value: new THREE.Vector3() }, uX: { value: new THREE.Vector3() }, uY: { value: new THREE.Vector3() }, uK: { value: 1 } } })); m.frustumCulled = false; m.matrixAutoUpdate = false; m.layers.mask = FAR; m.visible = false; m.name = 'platform ' + q.p + ' from afar'; scene.add(m); wear(m.material); return m; })(), v = m.material.uniforms, e = q.cam.matrixWorld.elements, X = new THREE.Vector3(e[0], e[1], e[2]), Y = new THREE.Vector3(e[4], e[5], e[6]);
  v.uT.value = q.rt.texture; v.uN.value.set(q.w, q.h); v.uE.value.set(q.x, q.y, q.z); v.uK.value = q.k; v.uO.value.set(-e[8], -e[9], -e[10]).addScaledVector(X, q.l).addScaledVector(Y, q.u); v.uX.value.copy(X).multiplyScalar(q.r - q.l); v.uY.value.copy(Y).multiplyScalar(q.t - q.u);
}
/** With every picture, between choosing what is in view and drawing it. */
function afarStep() {
  const A = AFAR; if (A.on && HIDDEN.worker && !DEEP.on) { const q = A.next;
    if (q) { if (!(VIEW9.afar >> q.p & 1) || afarMoved(q) > afarStride(q.p) * 6 || !q.got && performance.now() - q.since > 1500) { A.spare.push(q.rt); A.next = null; } else if (q.got) afarPaint(); }
    else { let best = 0, p9 = -1; for (const p of PS) { if (!(A.want >> p & 1)) continue; const a = A.at[p], due = a ? Math.max(afarMoved(a) / afarStride(p), Math.abs(a.day - U.uDay.value) / .04, (performance.now() - a.since) / 6000) : 99; if (due > 1 && due > best) { best = due; p9 = p; } } if (p9 >= 0) afarBegin(p9); }
  }
  A.quads.forEach((m, p) => { m.visible = !post.bare && (A.shown >> p & 1) === 1; });
}
