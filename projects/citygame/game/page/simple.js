'use strict';
// A second, much plainer way to draw the city: once, straight to the screen, with no picture in between that is worked over afterwards.
// Light has been worked out beforehand and lies in one volume, so that a point asks for it once; bricks and boards are ordinary textures.
// Every layer can be left out by itself (SIMPLE.on), which is what page/ladder.js measures.
const SIMPLE = { on: {}, sets: new Map(), vol: null, volDay: -1, E: { value: 1 } /* how bright: for tests as the full picture had it */, U: null, list: null, panes: null };
/** What stands in the city, for its own vertex shader: a point gets its place, how its surface lies, and where on the pattern it is. */
const PLAIN_VS = GLSL_COMMON + GLSL_RISE + GLSL_STAND + `in vec3 anrm; in vec4 acol; in float room;
out highp vec3 vW; out vec3 vN,vC; out highp vec2 vQ; flat out int vM,vR;
vec2 onto(vec3 p,vec3 n){vec3 a=abs(n);if(a.y>.6)return p.xz;if(a.y<.6&&max(a.x,a.z)<.985)return vec2(dot(p.xz,normalize(vec2(n.z,-n.x)+1e-5)),p.y);return a.x>a.z?p.zy:p.xy;}
void main(){vec4 q=FRAME;vec2 u=UP;vW=position;vN=toCity(q,anrm);vC=acol.rgb*acol.rgb;vM=int(acol.a*255.+.5);vR=int(ROOM+.5);
#ifdef TEXTURED
vQ=onto(toThing(q,position-vec3(q.z,0,q.w)),anrm)*SCALES[vM&31];
#endif
gl_Position=projectionMatrix*viewMatrix*vec4(position.x,position.y+u.x*uUp,position.z,1.);}`;
/** Colours as bright as the eye takes them to be. */
const PLAIN_TONE = `uniform float uE1;
vec3 tone(vec3 c){c*=uE1;return sqrt(clamp(c*(2.31*c+.03)/(c*(2.06*c+.54)+.14),0.,1.));}
`;
/** The one volume of light: 2 m to a cell; the fourth number is how much of the sun gets there. */
const PLAIN_LIGHT = `uniform mediump sampler3D uSV;
vec4 lightAt(highp vec3 w){float p=platOf(w.x);highp vec3 q=vec3((clamp((w.x-platX(p))/208.+.5,.003,.997)+p)/PLN,w.z/208.+.5,(w.y+36.)/224.);vec4 c=texture(uSV,q);c.rgb*=c.rgb*10.;return c;}
`;
const PLAIN_FS = GLSL_COMMON + GLSL_VOL + GLSL_SUN + GLSL_LAMPS + PLAIN_TONE + PLAIN_LIGHT + `
precision mediump float; uniform highp sampler2D uRooms; uniform mediump sampler2DArray uPT; out vec4 o;
#ifdef BATCH
in highp vec3 vW; in vec3 vN,vC; in highp vec2 vQ; flat in int vM,vR;
#define ALB vC
#else
in highp vec3 vW,vP; in vec3 vN,vC,vL; flat in int vM,vR;
#define ALB vC*vC
#endif
void main(){vec3 c=ALB;int m=vM&31;
#ifndef LIT
  o=vec4(sqrt(c)*(.62+.38*vN.y*.6+.1*vN.x),1.);
#else
#ifdef TEXTURED
#ifdef BATCH
  highp vec2 q=vQ;
#else
  vec3 a=abs(vL);highp vec2 q=(a.y>.6?vP.xz:a.x>a.z?vP.zy:vP.xy)*SCALES[m];
#endif
  c*=texture(uPT,vec3(q,m)).r*2.;
#endif
  vec3 n=normalize(vN),L;vec4 l=lightAt(vW+n*1.25);
#ifdef DIRECTIONS
  if(vR==0){Vol v=vol(vW+n*1.25);l.rgb=irr(v,n);
#ifdef LAMPS
  vec3 sp;l.rgb+=lamps(vW,n,normalize(uEye-vW),.0,sp)*v.vis*lampK();
#endif
  }else l.rgb*=.86+.14*n.y;
#else
  l.rgb*=.86+.14*n.y;
#endif
  float s=max(dot(n,uSunD),0.)*uDay;
#ifdef SHADOW
  if(s>0.)l.a=shadow1(vW+n*.06);
#endif
#ifdef MOVING
  if(s>0.&&l.a>0.)l.a*=shadowD(vW,n);
#endif
  L=l.rgb+SUNC*.66*s*l.a;
  if(vR>0){vec4 A=texelFetch(uRooms,ivec2(0,vR),0),C=texelFetch(uRooms,ivec2(2,vR),0);L=C.rgb*A.w*C.a*(.62+.3*n.y)+l.rgb*.3+.012;}
  c=m==6||m==9||m==14?c*3.4:c*L;
#ifdef FOG
  highp float d=distance(vW,uEye);c=mix(vec3(.16,.22,.30)*mix(.25,1.,uDay),c,exp(-d*.0016));
#endif
  o=vec4(tone(c),1.);
#endif
}`;
/** Panes. Near ones let one look through, those further off are as bright as the room behind them. */
const PLAIN_GLASS = GLSL_COMMON + PLAIN_TONE + `precision mediump float; in highp vec3 vW,vP; in vec3 vN,vL; in vec4 vC; out vec4 o;
void main(){vec3 v=normalize(vW-uEye);float f=.05+.95*pow(1.-abs(dot(v,normalize(vN))),4.);vec3 r=vec3(.05,.08,.12)*(.3+uDay);
#ifdef FAR
  float y=fract(vW.y/4.);vec3 l=vC.rgb*vC.rgb*(vC.a>1.-uLit?1.:.12)*(.5+.6*y);o=vec4(tone(l*mix(1.7,.75,uDay)+r*(.35+f)),1.);
#else
  o=vec4(tone(r*(1.+f)),.06+f*.6);
#endif
}`;
const PLAIN_SIGN = GLSL_COMMON + PLAIN_TONE + PLAIN_LIGHT + `precision mediump float; uniform mediump sampler2D uT; uniform highp sampler2D uRooms; in vec2 vU; in float vE; in highp vec3 vW; flat in int vR; out vec4 o;
void main(){vec3 c=texture(uT,vU).rgb;c*=c;vec3 l=vE>1.01?vec3(vE*1.4):clamp(lightAt(vW+normalize(uEye-vW)).rgb,vec3(.4),vec3(1.6));if(vR>0&&vE<1.01)l*=mix(.2,1.,texelFetch(uRooms,ivec2(2,vR),0).a);o=vec4(tone(c*l),1.);}`;
/** Lays the light of the four volumes that page/light.js has worked out into one, a layer at a time. It is only done again when day turns to night. */
const PLAIN_LAY = GLSL_COMMON + GLSL_VOL + GLSL_SUN + `uniform float uLayer; in vec2 vU; out vec4 o;
void main(){float x=vU.x*PLN,p=floor(x);vec3 w=vec3((fract(x)-.5)*208.+platX(p),uLayer*2.+1.-36.,(vU.y-.5)*208.);Vol v=vol(w);
  vec3 L=v.a*dayA()+v.b*lampK()+v.lm*lampC(w.x)*.35*lampK();float s=0.;for(int i=0;i<8;i++)s+=shadow1(w+(vec3(i&1,(i>>1)&1,i>>2)-.5)*1.1);o=vec4(sqrt(min(L/10.,1.)),s/8.);}`;
function layLight() {
  const S = SIMPLE, W = 104 * PLAT.length; if (S.vol && Math.abs(S.volDay - U.uDay.value) < .02) return; S.volDay = U.uDay.value;
  if (!S.vol) { S.vol = new THREE.WebGL3DRenderTarget(W, 104, 112, { depthBuffer: false }); const t = S.vol.texture; t.minFilter = t.magFilter = THREE.LinearFilter; t.format = THREE.RGBAFormat; t.type = THREE.UnsignedByteType; t.generateMipmaps = false; S.U.uSV.value = t; }
  S.lay ??= new THREE.Mesh(quadGeo(), new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: QVS, fragmentShader: PLAIN_LAY, uniforms: { ...U, uLayer: { value: 0 } }, depthTest: false, depthWrite: false })); S.lay.frustumCulled = false; S.layS ??= new THREE.Scene(); if (!S.lay.parent) S.layS.add(S.lay);
  const cam = new THREE.Camera(); for (let k = 0; k < 112; k++) { S.lay.material.uniforms.uLayer.value = k; renderer.setRenderTarget(S.vol, k); renderer.render(S.layS, cam); } renderer.setRenderTarget(null);
}
/** For each material that has a pattern: how large what repeats is, how large one piece of it, how far every other row is shifted, how wide the joints are and how
 *  dark, how much one piece differs from the next, and how rough all of it is. In metres. */
const PLAIN_PATTERN = { 0: [4, 4, 4, 4, 0, 0, 0, 0, .05], 1: [10.96, 8, 2.74, 1, 0, .025, .4, .1, .06], 2: [4.8, 4.8, 1.2, .6, 0, .02, .45, .28, .1], 3: [2.56, 3.8, .16, 1.9, 0, .008, .35, .32, .14], 4: [2, 2, .015, .015, 0, 0, 0, .3, .1], 5: [2.4, 2.4, .3, .3, 0, .012, .3, .1, .02], 7: [2, 2, .1, .1, 0, 0, 0, .3, .6], 11: [4, 4, 4, 4, 0, 0, 0, 0, .14], 13: [4, 4, .03, .03, 0, 0, 0, .3, .4], 15: [3.52, 2.4, .44, .15, .5, .016, -.3, .4, .15], 16: [2.72, 3.36, .34, .42, .5, .05, .4, .35, .1], 17: [6, 6, 6, 6, 0, 0, 0, 0, .16], 18: [5.2, 6.4, 1.3, 1.6, 0, .025, .35, .2, .05], 19: [3.04, 2.4, .38, .3, .37, .035, .5, .4, .15] };
function layPatterns() {
  const N = 512, K = 20, D = new Uint8Array(N * N * K).fill(128), h = (a, b, c) => { let t = Math.imul(a + 1, 374761393) + Math.imul(b + 1, 668265263) + Math.imul(c + 1, 1274126177) | 0; t = Math.imul(t ^ t >>> 13, 1274126177); return ((t ^ t >>> 16) >>> 0) / 4294967296; };
  for (const k in PLAIN_PATTERN) { const [W, H, sx, sy, shift, joint, dark, vary, rough] = PLAIN_PATTERN[k], cols = Math.round(W / sx), rows = Math.round(H / sy), at = k * N * N, soft = W / N;
    const G = [8, 32, 128].map(n => Float32Array.from({ length: n * n }, (_, i) => h(i % n, i / n | 0, n + +k))), noise = (x, y) => { let s = 0; G.forEach((g, i) => { const n = [8, 32, 128][i], u = x * n / N, v = y * n / N, a = u | 0, b = v | 0, f = u - a, t = v - b, a1 = (a + 1) % n, b1 = (b + 1) % n; s += ((g[b * n + a] * (1 - f) + g[b * n + a1] * f) * (1 - t) + (g[b1 * n + a] * (1 - f) + g[b1 * n + a1] * f) * t - .5) * [.4, .35, .25][i]; }); return s * 2; };
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const v = (y + .5) / N * H, r = Math.floor(v / sy), u = (x + .5) / N * W + (r & 1) * shift * sx, c = Math.floor(u / sx) % cols, d = Math.min(u % sx, sx - u % sx, v % sy, sy - v % sy); let t = 1 + (h(c, r % rows, +k) - .5) * vary + noise(x, y) * rough; if (joint) t *= 1 - dark * clamp((joint * .5 + soft - d) / soft, 0, 1); D[at + y * N + x] = clamp(t * 128, 0, 255); } }
  const t = new THREE.DataArrayTexture(D, N, N, K); t.format = THREE.RedFormat; t.type = THREE.UnsignedByteType; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.minFilter = THREE.LinearMipmapLinearFilter; t.magFilter = THREE.LinearFilter; t.generateMipmaps = true; t.anisotropy = 2; t.unpackAlignment = 1; t.needsUpdate = true; return t;
}
const PLAIN_SCALES = `const vec2 SCALES[20]=vec2[20](${Array.from({ length: 20 }, (_, k) => { const p = PLAIN_PATTERN[k]; return p ? `vec2(${(1 / p[0]).toFixed(5)},${(1 / p[1]).toFixed(5)})` : 'vec2(.25)'; }).join(',')});\n`;
/** Everything there is to draw, with the material it has by itself and what it is. */
function plainKinds() {
  const S = SIMPLE, L = [], kind = new Map([...Object.entries(MAT)].map(([k, m]) => [m, k])); for (const b of batches) for (const m of b.sides) kind.set(m.mat9 || m.material, b.name.split(' ')[0].replace('rooms', 'main').replace('names', 'sign') + '+');
  scene.traverse(o => { if (!o.material) return; const m = o.mat9 ??= o.material; let k = kind.get(m) || (m.fragmentShader === SFS ? 'board' : 'other'); if (k === 'other') for (let q = o; q; q = q.parent) if (q === sky) k = 'sky'; L.push([o, m, k]); }); S.list = L;
}
/** What a thing is drawn with in the plain picture, or null if it is left out. */
function plainOf(m, k) {
  const S = SIMPLE, q = S.on, key = k + JSON.stringify(q) + m.id; if (S.sets.has(key)) return S.sets.get(key); const batch = k.endsWith('+'), n = batch ? k.slice(0, -1) : k; let r = null; const D = {}; for (const [a, b] of [['LIT', q.light], ['TEXTURED', q.textures], ['FOG', q.fog], ['SHADOW', q.shadow], ['MOVING', q.moving], ['DIRECTIONS', q.directions], ['LAMPS', q.lamps]]) if (b) D[a] = 1;
  const make = (v, f, o = {}) => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: v, fragmentShader: f, uniforms: { ...S.U, ...m.uniforms }, defines: { ...m.defines, ...D }, side: m.side, ...o });
  /** The shader it always has, but for the screen itself. */ const toned = () => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: m.vertexShader, fragmentShader: m.fragmentShader.replace('void main()', 'void main9()') + '\n' + PLAIN_TONE + 'void main(){main9();o.rgb=tone(o.rgb);' + (m.transparent ? '}' : 'o.a=1.;}'), uniforms: { ...m.uniforms, uE1: S.E }, defines: { ...m.defines }, side: m.side, transparent: m.transparent, depthWrite: m.depthWrite, depthTest: m.depthTest, blending: m.blending, blendSrc: m.blendSrc, blendDst: m.blendDst, blendSrcAlpha: m.blendSrcAlpha, blendDstAlpha: m.blendDstAlpha });
  if (['main', 'inst', 'many', 'rigid', 'npc'].includes(n)) { if (n === 'npc' || n === 'inst' || n === 'many' ? q.people : true) r = q.today ? toned() : make(batch ? PLAIN_SCALES + PLAIN_VS : m.vertexShader, PLAIN_SCALES + PLAIN_FS); }
  else if (n === 'glass' || n === 'glassFar' || n === 'glassRigid') { if (q.windows) r = q.today ? toned() : make(m.vertexShader, PLAIN_GLASS, n === 'glassFar' ? {} : { transparent: true, depthWrite: false }); }
  else if (n === 'sign' || n === 'board') { if (q.signs) r = q.today ? toned() : make(m.vertexShader, PLAIN_SIGN); }
  else if (q.sky) r = toned();
  S.sets.set(key, r); return r;
}
/** Every thing gets the material for the layers that are on. */
function plainDress() {
  const S = SIMPLE; S.U ??= { ...U, uE1: S.E, uSV: { value: null }, uPT: { value: null } }; plainKinds(); if (S.on.light) layLight(); if (S.on.textures) S.U.uPT.value ??= layPatterns();
  const none = S.none ??= Object.assign(new THREE.MeshBasicMaterial(), { visible: false }); S.panes = new Set(); for (const [o, m, k] of S.list) { const r = plainOf(m, k); o.material = r || none; if (r?.transparent && k !== 'sky') S.panes.add(r); if (r && !S.on.today && k === 'glassFar+' && o.layers.mask === NEAR || r && !S.on.today && k === 'glass+' && o.layers.mask === FAR) o.material = none; } if (post.panes) post.panes.n = 0;
}
/** Everything as it was. */
function plainUndress() { const S = SIMPLE; if (S.list) for (const [o, m] of S.list) { o.material = m; o.mat9 = undefined; } S.list = null; post.plain = null; if (post.panes) post.panes.n = 0; }
/** One picture. */
function plainDraw(dt) {
  const S = SIMPLE, c = camera, N = c.near, Fa = c.far, gl = renderer.getContext(); renderer.info.reset(); U.uUp.value = 0; if (S.on.moving) dyn.render(); U.uUp.value = 1; c.updateMatrixWorld(); DEEP.on = hideUnseen(); post.choose(c); if (S.on.sky) afarStep();
  renderer.setRenderTarget(null); gl.depthRange(0, 1); renderer.setClearColor(0x05070a, 1); renderer.clear(); const go = (n, f, a, b, mask, what = scene) => { c.near = n; c.far = f; c.updateProjectionMatrix(); c.layers.mask = mask; gl.depthRange(a, b); renderer.render(what, c); scene.matrixWorldAutoUpdate = false; }, panes = v => { for (const m of S.panes) m.visible = v; };
  const P9 = S.panes.size ? post.panesNow() : null; panes(false); sky.visible = false; go(N, 42, 0, .5, BOTH | NEAR); sky.visible = !!S.on.sky; go(40, Fa, .5, 1, BOTH | FAR); panes(true); if (P9) go(N, 42, 0, .5, BOTH | NEAR, P9.scene);
  sky.visible = true; c.near = N; c.far = Fa; c.updateProjectionMatrix(); c.layers.mask = 1; U.uUp.value = 0; scene.matrixWorldAutoUpdate = true; gl.depthRange(0, 1); gl.invalidateFramebuffer(gl.FRAMEBUFFER, [gl.DEPTH]); if (!post.kept && !DEEP.on) hiddenAsk(); game.info = { ...renderer.info.render };
}
