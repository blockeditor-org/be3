// The weather of game/days/weather.js to look at and to hear: wet ground, drops round the eye, drips from what juts out, mist in the
// streets, and everything that hangs or grows moving in the breeze. Where the sky is open is looked up in a picture of the city from above.
const AIR9 = { n: 1024, lo: -40, span: 300, of: PS.map(() => ({ wet: 0, rain: 0, mist: 0, wind: 0 })), drip: null, slice: 0, top: null, near: 0 };
/** The mist between the eye and a point w: thick in the streets, thin a few metres up, none below them and none between the platforms, where there is no air. Whatever is drawn asks
 *  here and nowhere else, the sky too (skyVeil), and all that counts is where it is: otherwise things stand out from what is beside them. Of the way through the house one is in
 *  only two fifths count: uHome is the middle of that and which way it lies, uHalf half its size and from which height to which, uShut how much of that holds, for doorways. The circle is wide enough for all that stands out over the edge. */
const GLSL_MIST = `uniform vec4 uAir[int(PLN)],uHome,uHalf; uniform vec2 uAny; uniform float uShut;
/** How much of it there is over a stretch of the way, which climbs by h from end to end. */
highp float mistOver(highp float t0,highp float t1,highp float h){highp float a=max(uEye.y+h*t0,-1.)*.2,b=max(uEye.y+h*t1,-1.)*.2;return (t1-t0)*(abs(a-b)<.02?exp(-a):(exp(-a)-exp(-b))/(b-a));}
highp float mistTo(highp vec3 w){highp vec3 d=w-uEye;highp float D=length(d),s=0.,in0=0.;
  if(uShut>.001){highp vec2 o=uEye.xz-uHome.xy;highp mat2 R=mat2(uHome.z,-uHome.w,uHome.w,uHome.z);highp vec3 e=vec3(R*d.xz,d.y),p=vec3(R*o,uEye.y);e+=vec3(lessThan(abs(e),vec3(1e-3)))*2e-3;
    highp vec3 k=(mix(vec3(-uHalf.xy,uHalf.z),vec3(uHalf.xy,uHalf.w),greaterThan(e,vec3(0)))-p)/e;in0=clamp(min(k.x,min(k.y,k.z)),0.,1.);}
  for(int i=0;i<int(PLN);i++){highp float m=uAir[i].z;if(m<.004)continue;highp vec2 o=uEye.xz-vec2(platX(float(i)),0.);highp float A=dot(d.xz,d.xz)+1e-4,B=dot(o,d.xz),q=B*B-A*(dot(o,o)-1.5e4);if(q<=0.)continue;
    q=sqrt(q);highp float t0=max((-B-q)/A,0.),t1=min((q-B)/A,1.),y=abs(d.y)<1e-3?1e-3:d.y,k=(-1.2-uEye.y)/y;if(y>0.)t0=max(t0,k);else t1=min(t1,k);if(t1<=t0)continue;
    highp float l=mistOver(t0,t1,d.y)-uShut*.6*mistOver(t0,max(t0,min(t1,in0)),d.y);s+=m*max(l*D-2.5*exp(-max(uEye.y+d.y*t0,-1.)*.2),0.);}
  if(s<=0.)return 0.;highp vec2 u=uEye.xz+d.xz*min(1.,18./max(D,.01));return 1.-exp(-s*.062*(.55+.9*vn(u*.09+vec2(uTime*.03,uTime*.012))));}
vec3 mistC(){return mix(vec3(.10,.105,.125),vec3(.66,.73,.82),uDay);}
vec3 misted(vec3 c,highp vec3 w){return uAny.y<.004?c:mix(c,mistC(),mistTo(w));}
`;
/** The same for a shader that has nothing to do with the city, whose points are called w: what floats far out. */
const throughMist = f => GLSL_COMMON + GLSL_MIST + f.replace(/uniform [^;]+;/g, '').replace('void main()', 'void main8()') + '\nvoid main(){main8();o.rgb=misted(o.rgb,w);}';
/** uAir: for each platform how wet, how hard it rains, how thick the mist is and how strong the breeze. uAny: the most there is of the first and third anywhere. */
const GLSL_AIR = GLSL_MIST + `uniform highp sampler2D uTops;
/** Where a point hangs that the wind can move by k; leaves are moved as they are. */
vec3 blown(vec3 w,float k,int m){if(k<=0.&&m!=7)return w;float W=uAir[int(platOf(w.x))].w,t=uTime,a=dot(w.xz,vec2(.7,.9))+w.y*1.3,g=W*(.6+.4*sin(t*.55+dot(w.xz,vec2(.07,.05))));
  if(k>0.){w.xz+=k*g*(vec2(.8,.6)*.2*(.55+.45*sin(t*1.7+a))+.07*vec2(sin(t*4.1+a*2.),cos(t*3.6+a*1.7)));w.y+=k*g*.035*sin(t*3.1+a*2.3);}
  else w+=g*.022*vec3(sin(t*2.3+w.x*2.9+w.y*2.),.6*sin(t*2.9+w.z*3.1),cos(t*2.6+w.z*2.7+w.y*1.7));return w;}
/** How high the uppermost thing at a place reaches, as things stand before they rise. */
float topAt(vec2 q){vec4 c=texelFetch(uTops,ivec2(q),0);return (c.r*255.*256.+c.g*255.)/65535.*${AIR9.span}.+${AIR9.lo}.;}
vec2 topP(vec3 w){float p=platOf(w.x);return (clamp(vec2((w.x-platX(p))/208.+.5,.5-w.z/208.),.001,.999)+vec2(p,0))*${AIR9.n}.;}
/** Whether the sky is open over a point, 0 to 1. */
float openTo(vec3 w){vec2 q=topP(w)-.5,f=fract(q),b=floor(q);vec4 o=vec4(topAt(b),topAt(b+vec2(1,0)),topAt(b+vec2(0,1)),topAt(b+vec2(1,1)));o=step(o,vec4(w.y+.35));return mix(mix(o.x,o.y,f.x),mix(o.z,o.w,f.x),f.y);}
/** How wet flat ground is: hollows stay wet longest, and hold puddles. */
float wetAt(vec3 w,out float pud){vec4 A=uAir[int(platOf(w.x))];pud=0.;if(A.x<=.003)return 0.;float a=vn(w.xz*.8),b=vn(w.xz*.33+9.),o=openTo(w+vec3(vn(w.xz*3.)-.5,0,vn(w.zx*3.+7.)-.5)*.3),f=a*.45+(1.-b)*.45;
  float k=o*smoothstep(f,f+.22,A.x*1.15);pud=k*smoothstep(.54,.58,b+.1*a)*smoothstep(.25,.6,A.x);return k;}
/** How wet a wall is, whose normal is n, or a leaf: what runs down it leaves streaks, and it dries sooner than the ground. */
float wetOn(vec3 w,vec3 n){float x=uAir[int(platOf(w.x))].x;if(x<.3)return 0.;vec3 u=w+vec3(n.x,0.,n.z)*.3;return openTo(u)*smoothstep(.3,.9,x)*(.55+.45*vn(vec2(dot(w.xz,vec2(-n.z,n.x))*4.+w.x,w.y*.35)));}
/** Rings where drops fall into it, as a tilt of the surface. */
vec2 rings(vec2 q){float R=uAir[int(platOf(uEye.x))].y;vec2 s=vec2(0);if(R<=.01)return s;for(int i=0;i<2;i++){vec2 u=q*(i==0?7.3:10.7)+float(i)*3.7,c=floor(u);float t=uTime*1.7+h21(c)*7.,k=floor(t),h=h21(c+k*1.7);if(h>R*.5)continue;t-=k;vec2 d=fract(u)-.5-(vec2(h21(c+k),h21(c+k+5.))-.5)*.4;float l=length(d),r=t*.45;s+=d/(l+.01)*sin((l-r)*38.)*smoothstep(.1,.0,abs(l-r))*(1.-t)*.5;}return s;}
`;
/** What wet ground mirrors, on top of the lamps themselves: the light that hangs in the street along the mirrored ray, so that lit walls and shop fronts stand on their heads in it.
    In a puddle that ray is followed through the picture from above until it meets a house; where it meets none there is black sky. */
const GLSL_WET = `vec3 mirrored(vec3 w,vec3 n,vec3 V,float pud){vec3 r=reflect(-V,n);r.y=max(r.y,.03);float f=.13+.87*pow(1.-max(dot(V,n),0.),2.5);vec3 s=vec3(0);for(int i=0;i<3;i++){float t=i==0?1.8:i==1?4.5:9.;Vol v=vol(w+r*t+vec3(0,.4,0));s+=(v.a*dayA()*.16+v.b*lampK()*1.5+v.lm*lampC(w.x)*lampK()*1.8)*(i==0?.3:.35);}
  if(pud>0.){vec2 u=w.xz*7.;r.xz+=(vec2(vn(u+uTime*.9),vn(u.yx-uTime*.8+5.))-.5)*.09;float t=.5,a=0.;vec3 k=vec3(0);for(int i=0;i<14;i++){vec3 q=w+r*t;if(topAt(topP(q))>q.y){for(int j=0;j<4;j++){float h=(a+t)*.5;q=w+r*h;if(topAt(topP(q))>q.y)t=h;else a=h;}Vol v=vol(w+r*a*.96);k=(v.a*dayA()*1.2+v.b*lampK()+v.lm*lampC(w.x)*lampK())*.34*(1.-openTo(w+r*(t+.32)-vec3(0,.35,0)));break;}a=t;t*=1.28;}s=mix(s,s*.6+k,pud);}
  return s*(pud>0.?mix(f*.6,.03+.95*f,pud):f*.6);}
`;
/** The mist before the sky: a shell further out than all else, of which only what nothing stands before is drawn. */
function skyVeil() {
  const m = AIR9.veil = new THREE.Mesh(new THREE.SphereGeometry(1700, 24, 16), new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, side: THREE.BackSide, transparent: true, depthWrite: false, uniforms: { ...U }, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor,
    vertexShader: 'out vec3 vW;void main(){vW=(modelMatrix*vec4(position,1.)).xyz;gl_Position=projectionMatrix*viewMatrix*vec4(vW,1.);}', fragmentShader: GLSL_COMMON + GLSL_AIR + 'in vec3 vW;out vec4 o;void main(){float f=mistTo(vW);o=vec4(mistC()*f,f);}' })); m.frustumCulled = false; m.renderOrder = -7; m.visible = false; sky.add(m);
}
/** Looks at the city from above, once. What is seen of each place is only how high it lies. Leaves let the rain through, and so does whatever is
    narrower than half a metre, such as a rail or a lamp: each point takes the lowest of those round it. */
function lookDownOn() {
  const n = AIR9.n, N = PLAT.length, rt = AIR9.rt = new THREE.WebGLRenderTarget(n * N, n, { minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter }), cam = new THREE.OrthographicCamera(-104, 104, 104, -104, 1, 320), hide = scene.children.filter(o => !(o.isCity && /^(main|glass)/.test(o.name)) && o.visible); hide.forEach(o => o.visible = false); allBatches(m => m.shell); cam.layers.mask = FAR; cam.up.set(0, 0, -1);
  const cast = scene.overrideMaterial = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: GLSL_STAND + 'in float room;in vec4 acol;out float y;flat out int k;void main(){STAND k=int(acol.a*255.+.5)&31;vec4 w=stand*vec4(position,1.);y=w.y;gl_Position=projectionMatrix*viewMatrix*w;}', fragmentShader: `precision highp float;in float y;flat in int k;out vec4 o;void main(){if(k==7)discard;float h=clamp((y-(${AIR9.lo}.))/${AIR9.span}.,0.,1.)*65535.;o=vec4(floor(h/256.)/255.,mod(h,256.)/255.,0.,1.);}`, uniforms: U, defines: { BATCH: 1 }, side: THREE.DoubleSide }), old = renderer.getClearColor(new THREE.Color()), oa = renderer.getClearAlpha();
  renderer.setClearColor(0x000000, 1); renderer.setRenderTarget(rt); renderer.clear(); for (const p of PS) { if (!WEATHER[p]) continue; cam.position.set(PLAT[p].cx, AIR9.lo + AIR9.span, 0); cam.lookAt(PLAT[p].cx, 0, 0); cam.updateMatrixWorld(); rt.viewport.set(p * n, 0, n, n); rt.scissor.set(p * n, 0, n, n); rt.scissorTest = true; renderer.setRenderTarget(rt); renderer.render(scene, cam); }
  scene.overrideMaterial = null; cast.dispose();
  const low = new THREE.WebGLRenderTarget(n * N, n, { minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, depthBuffer: false }), sift = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, depthTest: false, depthWrite: false, uniforms: { t: { value: rt.texture } }, vertexShader: 'void main(){gl_Position=vec4(position.xy*2.,0.,1.);}', fragmentShader: `precision highp float;uniform highp sampler2D t;out vec4 o;void main(){ivec2 q=ivec2(gl_FragCoord.xy);vec2 b=vec2(1);for(int x=-1;x<2;x++)for(int y=-1;y<2;y++){vec2 c=texelFetch(t,clamp(q+ivec2(x,y),ivec2(0),ivec2(${n * N - 1},${n - 1})),0).rg;if(c.x<b.x||c.x==b.x&&c.y<b.y)b=c;}o=vec4(b,0.,1.);}` }), page9 = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), sift), S9 = new THREE.Scene(); page9.frustumCulled = false; page9.layers.mask = FAR; S9.add(page9);
  renderer.setRenderTarget(low); renderer.render(S9, cam); rt.dispose(); sift.dispose(); page9.geometry.dispose(); AIR9.rt = low; renderer.setRenderTarget(null); renderer.setClearColor(old, oa); hide.forEach(o => o.visible = true); U.uTops.value = low.texture; AIR9.top = new Float32Array(n * N * n).fill(-99); AIR9.slice = 0; AIR9.drip = new Map();
}
/** Brings the same picture to where the game can ask it, a strip at a time, and notes the edges that will drip. */
function topsHome() {
  const A = AIR9, n = A.n, W = n * PLAT.length, H = 32; if (!A.rt || A.slice >= n) return; const y0 = A.slice, B = A.buf ??= new Uint8Array(W * H * 4); renderer.readRenderTargetPixels(A.rt, 0, y0, W, H, B); for (let i = 0; i < W * H; i++) A.top[y0 * W + i] = (B[i * 4] * 256 + B[i * 4 + 1]) / 65535 * A.span + A.lo; A.slice += H;
  const c = 208 / n; for (let y = Math.max(2, y0 - 2); y < Math.min(n, A.slice) - 2; y++) for (const p of PS) if (WEATHER[p]) for (let x = 2 + (y * 5 & 3); x < n - 2; x += 1) { const i = y * W + p * n + x, h = A.top[i]; if (h < 1.6) continue; let low = 0, dx = 0, dy = 0; for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const q = A.top[i + a * 2 + b * 2 * W]; if (h - q > 1.7 && h - q < 13 && q > -4) { low = q; dx = a; dy = b; break; } } if (!dx && !dy || hash1(x * 3.1 + y * 17.7) > .3) continue; const X = PLAT[p].cx + (x + .5 + dx * .7) * c - 104, Z = 104 - (y + .5 + dy * .7) * c, k = Math.floor(X / 8) * 4096 + Math.floor(Z / 8); let L = A.drip.get(k); if (!L) A.drip.set(k, L = []); if (L.length < 90 * 4) L.push(X, h, Z, low); }
  if (A.slice >= n) A.buf = null;
}
/** Which height stands over a place; -99 where nothing is known. */
function topOver(x, z) { const A = AIR9, p = platAt(x), n = A.n, a = Math.floor(((x - PLAT[p].cx) / 208 + .5) * n), b = Math.floor((.5 - z / 208) * n); return A.top && a >= 0 && b >= 0 && a < n && b < n ? A.top[b * n * PLAT.length + p * n + a] : -99; }
/** Whether rain would reach somebody whose feet are here. */
const inTheRain = (x, y, z) => AIR9.of[platAt(x)].rain > .05 && topOver(x, z) < y + 1.2 && topOver(x + .3, z) < y + 1.2 && topOver(x, z + .3) < y + 1.2;
// ---------- drops
const RAIN_VS = () => GLSL_COMMON + GLSL_VOL + GLSL_AIR.replace(/\/\*\* Rings[^\n]*\n[^\n]*\n/, '') + `in vec4 dr; uniform float uLift; uniform vec3 uRight; out vec3 vK; out vec2 vU; out float vA; flat out int vT;
void main(){int i=gl_InstanceID;vec2 q=position.xy*.5+.5;vU=q;float n=float(i),t=uTime;vec4 r=vec4(h11(n*.71+3.),h11(n*1.37+11.),h11(n*2.11+5.),h11(n*.53+17.));vec3 at;vec4 A=uAir[int(platOf(uEye.x))];gl_Position=vec4(2.,2.,2.,1.);vA=0.;vK=vec3(0);vT=0;
  if(i<2500){bool far=i>=1400;if(r.w>A.y)return;float L=far?32.:9.5,H=far?17.:9.,v=far?9.:7.5,len=far?.75:.4;vec2 c=uEye.xz+mod(r.xy*L-uEye.xz,L)-L*.5;float y=uEye.y-H*.4+mod(r.z*H-t*v*(.9+.2*r.w)-uEye.y,H),d=distance(vec3(c.x,y,c.y),uEye),top=topAt(topP(vec3(c.x,0,c.y)));
    if(d<(far?6.:.5)||y+len<top)return;at=vec3(c.x,max(y+len*q.y,top),c.y);at.x+=(at.y-y)*.05*A.w;at+=uRight*(q.x-.5)*max(far?.014:.008,d*.0019);vA=(far?.42:.6)*smoothstep(far?17.:5.5,far?11.:3.5,d)*smoothstep(.4,1.2,d);}
  else if(i<3200){if(r.w>A.y)return;float T=t*2.6+r.z*9.,k=floor(T);T-=k;vec2 c=vec2(h11(n*3.1+k*.77),h11(n*1.9+k*1.31))*13.;c=uEye.xz+mod(c-uEye.xz,13.)-6.5;float top=topAt(topP(vec3(c.x,0,c.y))),s=.022+.06*T;if(top>uEye.y+.3||top<uEye.y-9.)return;
    at=vec3(c.x,top+.008+(q.y)*s*.8,c.y)+uRight*(q.x-.5)*s*2.;vA=.8*(1.-T)*smoothstep(6.5,4.,distance(c,uEye.xz));vT=1;}
  else{if(dr.w<-90.)return;float k=max(A.y,A.x*A.x*.6),per=mix(3.4,.5,k)*(.7+.6*r.x),T=t/per+r.y*7.,n9=floor(T);if(h11(n9*1.7+n)>k*1.6)return;T=(T-n9)*per;float y=dr.y-4.9*T*T;if(y<dr.w)return;float l=.03+min(T*.35,.2);at=vec3(dr.x,max(y+l*(q.y-.5),dr.w),dr.z)+uRight*(q.x-.5)*.011;vA=.6*smoothstep(15.,9.,distance(at,uEye));}
  if(vA<=0.)return;Vol v=vol(at);vK=v.a*dayA()*.8+v.b*lampK()+v.lm*lampC(at.x)*.9*lampK()+vec3(.03)+vec3(.22,.25,.28)*uDay;gl_Position=projectionMatrix*viewMatrix*vec4(at+vec3(0,uLift,0),1.);}`;
const RAIN_FS = `precision highp float; in vec3 vK; in vec2 vU; in float vA; flat in int vT; out vec4 o;
void main(){float a=vA;if(vT==1){vec2 q=vec2(vU.x*2.-1.,vU.y);float d=min(min(length(q-vec2(-.62,.5)),length(q-vec2(.12,.82))),length(q-vec2(.68,.38)));a*=max(smoothstep(.2,.06,d),.4*smoothstep(.12,.0,q.y)*smoothstep(1.,.5,abs(q.x)));}else a*=smoothstep(0.,.5,1.-abs(vU.x*2.-1.));o=vec4(vK,a);}`;
function rainMesh() {
  const g = new THREE.InstancedBufferGeometry(), n = 3400; g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3)); g.setIndex([0, 1, 2, 0, 2, 3]); g.instanceCount = n; const d = new THREE.InstancedBufferAttribute(new Float32Array(n * 4).fill(-99), 4); d.setUsage(THREE.DynamicDrawUsage); g.setAttribute('dr', d);
  const m = AIR9.mesh = new THREE.Mesh(g, new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: RAIN_VS(), fragmentShader: RAIN_FS, transparent: true, depthWrite: false, side: THREE.DoubleSide, blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor, uniforms: { ...U, uLift: { value: 0 }, uRight: { value: new THREE.Vector3(1, 0, 0) } } })); m.frustumCulled = false; m.visible = false; m.layers.enable(NEAR); m.renderOrder = 6; scene.add(m); AIR9.uniforms = m.material.uniforms; /* the performance test puts other materials on everything */
}
/** The edges nearby that something may drip from. */
function dripsNear(x, z) { const D = AIR9.mesh.geometry.attributes.dr, A = D.array, o = []; if (AIR9.drip) for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) { const L = AIR9.drip.get((Math.floor(x / 8) + a) * 4096 + Math.floor(z / 8) + b); if (L) for (let i = 0; i < L.length; i += 4) { const d = (L[i] - x) ** 2 + (L[i + 2] - z) ** 2; if (d < 170) o.push([d, L, i]); } } o.sort((p, q) => p[0] - q[0]); for (let i = 0; i < 200; i++) { const q = o[Math.floor(i * Math.max(1, o.length / 200))], k = (3200 + i) * 4; if (q && i < o.length) for (let j = 0; j < 4; j++) A[k + j] = q[1][q[2] + j]; else A[k + 3] = -99; } D.needsUpdate = true; }
// ---------- once a picture
/** The building one is in, if there is a room round one: not on its open roof. */
const housed = () => P.in && P.in.rooms[Math.floor(P.y / FH + .1)] ? P.in : null;
/** Tells the mist which walls keep it out; going through a door takes a moment. */
function shutIn(shut, dt) {
  const v = U.uShut.value; U.uShut.value = dt > .2 ? +shut : shut ? Math.min(1, v + dt * 2.5) : Math.max(0, v - dt * 2.5); if (!shut) return; const b = housed(), h = P.house, C = U.uHome.value, H = U.uHalf.value;
  if (b) { const F = b.F, E = ext(b, clamp(Math.floor(P.y / FH + .1), b.lo, b.hi - 1)), [ox, oz] = toW(F, 0, 0), [ax, az] = toW(F, 1, 0), [x, z] = toW(F, (E[0] + E[2]) / 2, (E[1] + E[3]) / 2); C.set(x, z, ax - ox, az - oz); H.set((E[2] - E[0]) / 2, (E[3] - E[1]) / 2, b.lo * FH - 1, b.hi * FH + 1); }
  else if (h && !P.train) { let a = 1e9, c = 1e9, d = -1e9, e = -1e9; for (const [x, z] of h.fp) { a = Math.min(a, x); d = Math.max(d, x); c = Math.min(c, z); e = Math.max(e, z); } C.set((a + d) / 2, (c + e) / 2, 1, 0); H.set((d - a) / 2, (e - c) / 2, h.y - .5, h.y + h.n * h.fh + 1); }
  else { const q = camera.position, r = P.train ? 9 : 12; C.set(q.x, q.z, 1, 0); H.set(r, r, q.y - 6, q.y + 6); }
}
function weatherStep(dt) {
  const A = AIR9, x = camera.position.x, z = camera.position.z, y = camera.position.y, p = platAt(x); let any = 0, fog = 0; if (!A.mesh) rainMesh(); if (!A.veil) skyVeil(); topsHome();
  for (const q of PS) { const w = A.of[q]; Object.assign(w, airOf(q)); U.uAir.value[q].set(w.wet, w.rain, Math.max(w.mist, w.rain * .1 /* the veil of the rain itself */), w.wind); any = Math.max(any, w.wet); fog = Math.max(fog, w.mist, w.rain * .1); } U.uAny.value.set(any, fog); A.veil.visible = fog > .004; const N = A.of[p], shut = !!(housed() || P.house || P.train || y < -1 || roomBelow(x, y - 1.5, z)); shutIn(shut, dt);
  WETTING.over = inTheRain; WETTING.rain = N.rain > .05; WETTING.wet = N.wet > .35;
  A.mesh.visible = N.wet > .06 && y > -1 && !P.hull; if (A.mesh.visible) { const u = A.uniforms; u.uRight.value.set(1, 0, 0).applyQuaternion(camera.quaternion).setY(0).normalize(); u.uLift.value = game.eyeUp || 0; A.near -= dt; if (A.near <= 0 || Math.hypot(x - A.x, z - A.z) > 3) { A.near = 1; A.x = x; A.z = z; dripsNear(x, z); } }
  // what it sounds like: hissing on stone out of doors, drumming on a roof close above, a murmur behind the wall
  if (sound.rain && y > -1) { const top = topOver(x, z), open = top < y + .2, roof = !open && top < y + 9; sound.rain.g.value = lerp(sound.rain.g.value, N.rain * (open ? .05 : roof ? .085 : .02), .05); sound.rain.f.value = lerp(sound.rain.f.value, open ? 5200 : shut ? 620 : 1700, .05); sound.wind.g.value = lerp(sound.wind.g.value, N.wind * (shut ? .012 : .05) * (.6 + .4 * Math.sin(game.time * .55)), .05); } else if (sound.rain) { sound.rain.g.value *= .9; sound.wind.g.value *= .9; }
}
// ---------- the timetable on its boards beside the streets
const airTime = v => String(Math.floor(v)).padStart(2, '0') + ':' + String(Math.round(v % 1 * 60 / 5) * 5 % 60).padStart(2, '0'), BOARDS9 = { L: null, t: 0 };
function weatherBoards(dt) {
  const B9 = BOARDS9; if ((B9.t -= dt) > 0) return; B9.t = .5; B9.L ??= TRACES.filter(o => o.k === 'air').map(o => { const D = B9[o.p] ??= new Display(800, 502, .95), m = D.mesh(AIRW, AIRH); m.position.set(o.x + Math.sin(o.a) * .034, o.y, o.z + Math.cos(o.a) * .034); m.rotation.y = o.a; scene.add(m); return { o, D }; });
  const h = mod(clk) / HOUR; for (const p of PS) { const W = WEATHER[p], D = B9[p]; if (!W || !D) continue; const A = AIR9.of[p], rows = [['Rain', W.rain, 0x3f7fb8, A.rain > 0], ['Mist', [W.mist], 0x8a97a0, A.mist > .05], ['Breeze', W.breeze, 0x2f8f7c, A.wind > .3]], left = n => { const m = Math.max(5, Math.ceil(n * 12) * 5); return m < 60 ? m + ' minutes' : Math.floor(m / 60) + ' h ' + (m % 60 ? m % 60 + ' min' : ''); };
    const next = Math.min(...W.rain.map(([a]) => (a - h + 24) % 24)), end = W.rain.find(([a, b]) => h >= a && h < b), now = end ? 'Rain for another ' + left(end[1] - h) : next < 6 ? 'Rain in ' + left(next) : A.wet > .1 ? 'Dry again soon' : 'Dry until ' + airTime((h + next) % 24);
    D.draw([now, Math.floor(h * 6), ...rows.map(r => r[3])].join(), (x, w, H) => {
      x.fillStyle = PAPER; x.fillRect(0, 0, w, H); x.fillStyle = TEAL; x.fillRect(0, 0, w, 92); x.fillStyle = PAPER; font(x, 700, 50); x.fillText('The air of ' + PLAT[p].name, 32, 64); const X = v => 190 + v / 24 * 570; font(x, 500, 24); x.textAlign = 'center'; x.fillStyle = INK; for (const q of [0, 6, 12, 18, 24]) { x.fillText(q, X(q), 128); x.fillRect(X(q) - 1, 136, 2, 210); }
      rows.forEach(([n, L, c, on], i) => { const y = 142 + i * 70; x.textAlign = 'left'; x.fillStyle = INK; font(x, on ? 700 : 500, 38); x.fillText(n, 32, y + 42); for (const [a, b] of L) { x.fillStyle = '#' + c.toString(16).padStart(6, '0'); x.globalAlpha = on ? 1 : .72; x.fillRect(X(a), y + 8, X(b) - X(a), 44); x.globalAlpha = 1; } });
      x.fillStyle = CORAL; x.fillRect(X(h) - 3, 134, 6, 216); x.fillStyle = INK; font(x, 700, 42); x.fillText(now, 32, 410); font(x, 500, 28); x.fillStyle = '#4a555c'; x.fillText(W.rain.map(([a, b]) => airTime(a) + ' to ' + airTime(b)).join(', ') + '. Beds first, then streets.', 32, 460);
    }); }
}
