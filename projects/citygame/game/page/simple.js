'use strict';
// A second, much plainer way to draw the city: once, straight to the screen, with no picture in between that is worked over afterwards.
// Light has been worked out beforehand and lies in one volume, so that a point asks for it once; bricks and boards are ordinary textures.
// Every layer can be left out by itself (SIMPLE.on), which is what page/ladder.js measures. In the game the menu says which way it is drawn.
const SIMPLE = { on: {}, sets: new Map(), vol: null, volDay: -1, list: null, panes: null };
/** The way it is drawn now. fine: with the surfaces of page/shaders.js instead of the plain ones here; haze: into a picture that haze, glow and corner shade are put over, instead of
 *  straight to the screen; lamps: every lamp by itself. `had`: every material there is, and what it is made of to begin with. */
const LOOK = { fine: true, haze: true, lamps: true, had: new Map(), n: 0 };
/** What stands in the city, for its own vertex shader: a point gets its place, how its surface lies, and where on the pattern it is. */
const PLAIN_VS = GLSL_COMMON + GLSL_AIR + GLSL_RISE + GLSL_STAND + `in vec4 anrm; in vec4 acol; in float room;
out highp vec3 vW; out vec3 vN,vC; out highp vec2 vQ; flat out int vM,vR;
vec2 onto(vec3 p,vec3 n){vec3 a=abs(n);if(a.y>.6)return p.xz;if(a.y<.6&&max(a.x,a.z)<.985)return vec2(dot(p.xz,normalize(vec2(n.z,-n.x)+1e-5)),p.y);return a.x>a.z?p.zy:p.xy;}
void main(){vec4 q=FRAME;vec2 u=UP;vW=position;vN=toCity(q,anrm.xyz);vC=pow(acol.rgb,vec3(2.2));{float k=max(vC.r,max(vC.g,vC.b));vC/=1.+.42*k*k;}vM=int(acol.a*255.+.5);vR=int(room+.5);
#ifdef TEXTURED
vQ=onto(toThing(q,position-vec3(q.z,0,q.w)),anrm.xyz)*SCALES[vM&31];
#endif
vec3 w=(vR&8191)==0?blown(position,anrm.w,vM&31):position;gl_Position=projectionMatrix*viewMatrix*vec4(w.x,w.y+u.x*uUp,w.z,1.);}`;
/** Colours as bright as the eye takes them to be. */
const PLAIN_TONE = `uniform highp sampler2D uL9;
vec3 tone(vec3 c){float e=texelFetch(uL9,ivec2(0),0).r;c*=e>0.?e:1.;return sqrt(clamp(c*(2.31*c+.03)/(c*(2.06*c+.54)+.14),0.,1.));}
`;
/** The one volume of light: 2 m to a cell; the fourth number is how much of the sun gets there. */
/** To the screen, or as bright as it is with the distance beside it, for whoever goes on working on it. */
const PLAIN_OUT = `
vec3 fogged(vec3 c,highp float d){return mix(vec3(.16,.22,.30)*mix(.25,1.,uDay),c,exp(-d*.0016));}
#ifdef RAW
#define OUT(c,a) o=vec4(min(c,vec3(30.)),1./gl_FragCoord.w);
#else
#define OUT(c,a) o=vec4(tone(c),a);
#endif
`;
const PLAIN_LIGHT = `uniform mediump sampler3D uSV;
vec4 lightAt(highp vec3 w){float p=platOf(w.x);highp vec3 q=vec3((clamp((w.x-platX(p))/208.+.5,.003,.997)+p)/PLN,w.z/208.+.5,(w.y+36.)/224.);vec4 c=texture(uSV,q);c.rgb*=c.rgb*10.;return c;}
`;
/** Light in rooms, as in page/shaders.js but for windows, which light each point as if all of their light came from their middle. */
/* The finishes in long numbers: they unpack a colour of 24 bits, and a phone's short ones end at 65504. Beyond that is infinity, which came out as bright red walls that no mist could cover. */
const PLAIN_ROOM = 'precision highp float;' + GLSL_FINISH + `precision mediump float; highp vec3 gA,gB;int gI;
vec3 roomLight(int id,highp vec3 w,highp vec3 p,vec3 ln,vec3 n,bool loose,out float lit){
  highp vec4 A=texelFetch(uRooms,ivec2(0,id),0),B=texelFetch(uRooms,ivec2(1,id),0),C=texelFetch(uRooms,ivec2(2,id),0);bool own=texelFetch(uOpen,ivec2(0,id),0).w>=0.;int rid=id;
  if(!loose&&abs(B.w)>1.5){highp vec3 at=p+ln*.12;if(!((B.w<0.||fract(B.w)>.1)&&all(greaterThan(at,A.xyz))&&all(lessThan(at,B.xyz)))){int id0=int(abs(B.w)-.5),e=id0,nr=0;highp float nd=.1;
    for(int i=0;i<40;i++){highp vec4 a1=texelFetch(uRooms,ivec2(0,e),0),b1=texelFetch(uRooms,ivec2(1,e),0);if(all(greaterThan(at,a1.xyz))&&all(lessThan(at,b1.xyz))){nr=e;break;}if(e!=id0){highp float d=length(max(max(a1.xyz-at,at-b1.xyz),0.));if(d<nd){nd=d;nr=e;}}e=int(-b1.w-.5);if(e<=0||e==id0)break;}
    if(nr>0){A=texelFetch(uRooms,ivec2(0,nr),0);B=vec4(texelFetch(uRooms,ivec2(1,nr),0).xyz,1.);C=texelFetch(uRooms,ivec2(2,nr),0);rid=nr;}}}
  gA=A.xyz;gB=B.xyz;gI=rid;highp vec3 lk9=LAMP9[int(A.w/16.)];A.w=mod(A.w,16.);lit=C.a;float on=A.w*(own?C.a:.05+.95*C.a);vec3 I=vec3(0);Vol v;if(!own){v=vol(w+n*1.25);I=irr(v,n);}
  if(abs(B.w)<=.5)return C.rgb*on*mix(.9,.4,uDay)*(.6+.4*n.y)+I;
  vec3 d0=max(p-A.xyz,0.),d1=max(B.xyz-p,0.),k=1.-abs(ln),K=C.rgb*on;float dir=0.;
  if(loose){d0=d1=vec3(1.5);dir=.35+.55*max(n.y,0.)+.12*n.x;}
  else if(on>.01){highp vec2 sz=max(B.xz-A.xz,vec2(.5)),nn=max(floor(sz/lk9.y+.5),1.),ce=sz/nn,h=(p.xz-A.xz)/ce-.5,i0=floor(h);for(int i=0;i<4;i++){highp vec2 g=i0+vec2(i&1,i>>1);if(g.x<0.||g.y<0.||g.x>=nn.x||g.y>=nn.y)continue;highp vec2 lp=A.xz+(g+.5)*ce;highp vec3 e=vec3(lp.x-p.x,B.y-lk9.x-p.y,lp.y-p.z);highp float r2=dot(e,e)+.12;e*=inversesqrt(r2);vec2 f=1.-smoothstep(.65,1.,abs(h-g));dir+=f.x*f.y*1.12*max(dot(ln,e)*.92+.08,0.)*e.y*max(e.y,0.)*ce.x*ce.y*.5/r2;}dir=min(dir*lk9.z,2.6);}
  vec3 a=exp(-d0*2.6),b=exp(-d1*2.6);float ao=(1.-.45*k.x*a.x)*(1.-.45*k.x*b.x)*(1.-.45*k.z*a.z)*(1.-.45*k.z*b.z)*(1.-.5*k.y*a.y)*(1.-.25*k.y*b.y),ht=clamp(d0.y/max(B.y-A.y,.1),0.,1.),e=n.y>.5?.8:n.y<-.5?.62:mix(.62,.7,ht)+.08*n.x;vec3 L=K*(e*.2*ao+dir*.8*mix(ao,1.,.4));
  if(!own)return L+v.a*dayA()*max(1.+.667*dot(v.da,n),.12)*.4*ao;
  highp vec3 z=max(B.xyz-A.xyz,vec3(1.));float S=2.*(z.x*z.y+z.y*z.z+z.z*z.x);L+=vec3(.0080,.0090,.0108)*(.8+.2*n.y)*ao;
  for(int i=0;i<4;i++){highp vec4 O=texelFetch(uOpen,ivec2(i*2,rid),0),Q=texelFetch(uOpen,ivec2(i*2+1,rid),0);if(Q.w<=0.){if(i<3){i=2;continue;}break;}
    highp vec3 c=O.xyz-w;float d=max(dot(c.xz,Q.xy),0.),g=4.*O.w*Q.z*Q.w,su=0.;highp float r2=dot(c,c);vec3 to=c*inversesqrt(r2+1e-4),sky;highp vec4 X=i==3?texelFetch(uOpen,ivec2(8,rid),0):vec4(1);
    if(X.w>.5){highp float pl,kk,f;highp vec2 u0,u1;volUV(volP(O.xyz+vec3(Q.x,.2,Q.y)*2.3,pl,kk),u0,u1,f);if(f>.5)u0=u1;highp vec4 va=textureLod(uVA,u0,0.);highp float q=1./max(va.a,.02);sky=max(va.rgb*q*1.5,vec3(.12))*dayA()+(textureLod(uVB,u0,0.).rgb*.7+textureLod(uWB,u0,0.).a*lampC(w.x)*.2)*q*lampK();su=max(dot(uSunD.xz,Q.xy),0.)*uDay;if(su>.02)su*=shadow1(O.xyz);}else sky=X.rgb;
    L+=sky*max(dot(n,to)*.85+.15,0.)*d*inversesqrt(r2+1e-4)*g/(3.14*r2+g)*mix(ao,1.,.35)+(sky+SUNC*.5*su)*vec3(1.,.93,.84)*g/S*(1.1+1.9*exp(-d/z.y))*ao*(.85+.15*n.y);}
  highp vec4 O=texelFetch(uOpen,ivec2(9,rid),0);if(O.w>0.&&C.a<1.){highp vec4 Q=texelFetch(uOpen,ivec2(10,rid),0);highp vec3 c=O.xyz-w;highp float g=4.*O.w*Q.z,r2=dot(c,c);L+=texelFetch(uOpen,ivec2(11,rid),0).rgb*(1.-C.a)*(g*max(dot(n,c),0.)*max(dot(c.xz,Q.xy),0.)/((r2+1e-4)*(3.14*r2+g))+g/S)*ao;}
  return L;}
`;
const PLAIN_FS = GLSL_COMMON + GLSL_AIR + GLSL_VOL + GLSL_WET + GLSL_SUN + GLSL_LAMPS + PLAIN_TONE + PLAIN_OUT + PLAIN_LIGHT + `
precision mediump float; uniform highp sampler2D uRooms,uOpen; uniform mediump sampler2DArray uPT; out vec4 o;` + PLAIN_ROOM + `
#ifdef BATCH
in highp vec3 vW; in vec3 vN,vC; in highp vec2 vQ; flat in int vM,vR; uniform highp sampler2D uFrames;
#define ALB vC
#define ROOM9 (vR&8191)
vec3 toThing(highp vec4 q,highp vec3 v){return vec3(q.x*v.x-q.y*v.z,v.y,q.x*v.z+q.y*v.x);}
#else
in highp vec3 vW,vP; in vec3 vN,vC,vL; flat in int vM,vR;
#define ALB pow(vC,vec3(2.2))
#define ROOM9 vR
#endif
void main(){vec3 c=ALB;int m=vM&31,id=ROOM9,w9=m-19;if(w9>0)m=0;float lit=1.;
#ifndef LIT
  o=vec4(sqrt(c)*(.62+.38*vN.y*.6+.1*vN.x),1.);
#else
  highp vec2 q0=vec2(0);
#ifdef TEXTURED
#ifdef BATCH
  highp vec2 q=vQ;q0=q/SCALES[m];
#else
  vec3 a=abs(vL);highp vec2 q=(a.y>.6?vP.xz:a.x>a.z?vP.zy:vP.xy);q0=q;q*=SCALES[m];
#endif
  vec2 pt=texture(uPT,vec3(q,m)).rg;c=mix(c*pt.r*2.,vec3(.42,.38,.32),pt.g);
#endif
  vec3 n=normalize(vN),L=vec3(0),sh=L;vec4 l=vec4(0,0,0,1);float wet=0.,pud=0.;if(uAny.x>.003&&id==0&&vN.y>.6&&m!=7&&m!=12){wet=wetAt(vW,pud);pud*=step(.985,vN.y);c*=mix(1.,.3,wet)*(1.-.65*pud);if(pud>0.){vec2 r=rings(vW.xz)*clamp(1.6-distance(vW,uEye)*.12,0.,1.);n=normalize(n+vec3(r.x,0.,r.y)*.2*pud);}}else if(uAny.x>.3&&id==0&&m!=12&&m!=14&&m!=6&&m!=9)c*=1.-.38*wetOn(vW,vN);
#ifdef DIRECTIONS
  if(id>0){
#ifdef BATCH
    highp vec4 f=texelFetch(uFrames,ivec2(vR>>13,0),0);highp vec3 p8=toThing(f,vW-vec3(f.z,0,f.w));L=roomLight(id,vW,p8,toThing(f,n),n,false,lit);if(w9==1||w9==2){highp float fw=max(max(fwidth(q0.x),fwidth(q0.y))*1.2,1e-4);highp vec4 S9=texelFetch(uOpen,ivec2(12,gI),0);highp vec3 p9=p8;c=w9==1?onWall(c,S9,q0.x,p9.y-gA.y,gB.y-gA.y,fw):onCeiling(c,S9,q0,min(min(p9.x-gA.x,gB.x-p9.x),min(p9.z-gA.z,gB.z-p9.z)),fw);}
#elif defined(NPC)||defined(INST)
    L=roomLight(id,vW,vP,vL,n,true,lit);
#ifdef INST
    if(w9==3)c=onDoor(c,q0,max(max(fwidth(q0.x),fwidth(q0.y))*1.2,1e-4));
#endif
#else
    L=roomLight(id,vW,vP,normalize(vL),n,false,lit);if(w9==1||w9==2){highp float fw=max(max(fwidth(q0.x),fwidth(q0.y))*1.2,1e-4);highp vec4 S9=texelFetch(uOpen,ivec2(12,gI),0);highp vec3 p9=vP;c=w9==1?onWall(c,S9,q0.x,p9.y-gA.y,gB.y-gA.y,fw):onCeiling(c,S9,q0,min(min(p9.x-gA.x,gB.x-p9.x),min(p9.z-gA.z,gB.z-p9.z)),fw);}
#endif
  }else{Vol v=vol(vW+n*1.25);l.rgb=irr(v,n);
#ifdef LAMPS
    vec3 sp;l.rgb+=lamps(vW,n,normalize(uEye-vW),wet>0.?mix(.42,.92,pud)*wet:0.,sp)*v.vis*lampK();sh=sp*v.vis*lampK();
#endif
    if(wet>0.){vec3 V=normalize(uEye-vW),r=reflect(-V,n);float f=.05+.75*pow(1.-max(dot(V,n),0.),4.);sh+=(skyRefl(r)*.3*f*mix(.3,1.,pud)+mirrored(vW,n,V,pud))*wet;}
    L=l.rgb;}
#else
  l=lightAt(vW+n*1.25);l.rgb*=.86+.14*n.y;L=l.rgb;if(id>0){vec4 A=texelFetch(uRooms,ivec2(0,id),0),C=texelFetch(uRooms,ivec2(2,id),0);lit=C.a;L=C.rgb*mod(A.w,16.)*C.a*(.62+.3*n.y)+l.rgb*.3+.012;}
  if(wet>0.)sh+=mirrored(vW,n,normalize(uEye-vW),pud)*wet;
#endif
  float s=max(dot(n,uSunD),0.)*uDay;
#ifdef SHADOW
  if(s>0.)l.a=shadow1(vW+n*.06);
#endif
#ifdef MOVING
  if(s>0.&&l.a>0.)l.a*=shadowD(vW,n);
#endif
  L+=SUNC*.66*s*l.a;
  if(m==8&&abs(vN.y)<.6){highp float b=floor(q0.x/.045);float t=h11(b+floor(q0.y/.4)*17.),h=fract(q0.y/.4);vec3 k=mix(.42+.3*cos(6.28*(t+vec3(0.,.33,.6))+vec3(.4,.2,0.)),vec3(.62,.47,.33)*(.45+.95*h11(b*7.7)),.62);c=mix(c,k*k,step(.09,h)*step(h,.62+.3*h11(b*3.1)));}
  else if(m==10){highp vec2 u=q0*1.7+vC.rg*40.;vec3 k=mix(.5+.4*cos(6.28*(vC.b+vec3(0.,.2,.45))),.5+.45*cos(6.28*(vC.r+vec3(.5,.6,.9))),smoothstep(.01,-.01,length(fract(u*.5)-.5)-.28));c=k*k;}
  c=c*L+(m==14?c*mix(4.5,3.,uDay):m==6||m==9?c*3.4*lit:vec3(0))+sh;
  c=misted(c,vW);
#ifdef FOG
  c=fogged(c,distance(vW,uEye));
#endif
  OUT(c,1.)
#endif
}`;
/** Panes. Near ones let one look through, those further off are as bright as the room behind them. */
const PLAIN_GLASS = GLSL_COMMON + GLSL_AIR + PLAIN_TONE + PLAIN_OUT + `precision mediump float; in highp vec3 vW,vP; in vec3 vN,vL; in vec4 vC; out vec4 o;
void main(){highp vec3 v=vW-uEye;highp float d=length(v);float f=.05+.95*pow(max(1.-abs(dot(v/d,normalize(vN))),0.),4.);vec3 r=vec3(.05,.08,.12)*(.3+uDay);
  float y=fract(vW.y/4.);vec3 l=vC.rgb*vC.rgb*(vC.a>1.-uLit?1.:.12)*(.45+.6*y);l=l*mix(1.7,.75,uDay)+r*(.35+f);
#ifdef FAR
  l=misted(l,vW);
#ifdef FOG
  l=fogged(l,d);
#endif
  OUT(l,1.)
#else
  float t=smoothstep(24.,34.,d);l=misted(mix(r*(1.+f),l,t),vW);
#ifdef FOG
  l=fogged(l,d);
#endif
#ifndef RAW
  l=tone(l);
#endif
  o=vec4(l,mix(.06+f*.6,1.,t));
#endif
}`;
const PLAIN_SIGN = GLSL_COMMON + GLSL_AIR + PLAIN_TONE + PLAIN_OUT + PLAIN_LIGHT + GLSL_VOL + `precision mediump float; uniform mediump sampler2D uT; uniform highp sampler2D uRooms; in vec2 vU; in float vE; in highp vec3 vW; flat in int vR; out vec4 o;
void main(){vec3 c=texture(uT,vU).rgb;c*=c;vec3 l=vec3(vE*1.4);if(vE<=1.01){highp vec3 w=vW+normalize(uEye-vW);
#ifdef DIRECTIONS
  Vol v=vol(w);l=v.a*dayA()+v.b+v.lm*lampC(vW.x)*.5;
#else
  l=lightAt(w).rgb;
#endif
  l=clamp(l,vec3(mix(.3,.42,uDay)),vec3(1.6));}if(vR>0&&vE<1.01)l*=mix(.2,1.,texelFetch(uRooms,ivec2(2,vR),0).a);OUT(misted(c*l,vW),1.)}`;
/** Lays the light of the four volumes that page/light.js has worked out into one, a layer at a time. It is only done again when day turns to night. */
const PLAIN_LAY = GLSL_COMMON + GLSL_VOL + GLSL_SUN + `uniform float uLayer; in vec2 vU; out vec4 o;
void main(){float x=vU.x*PLN,p=floor(x);vec3 w=vec3((fract(x)-.5)*208.+platX(p),uLayer*2.+1.-36.,(vU.y-.5)*208.);Vol v=vol(w);
  vec3 L=v.a*dayA()+v.b*lampK()+v.lm*lampC(w.x)*.35*lampK();float s=0.;for(int i=0;i<8;i++)s+=shadow1(w+(vec3(i&1,(i>>1)&1,i>>2)-.5)*1.1);o=vec4(sqrt(min(L/10.,1.)),s/8.);}`;
function layLight() {
  const S = SIMPLE, W = 104 * PLAT.length; if (S.vol && Math.abs(S.volDay - U.uDay.value) < .02) return; S.volDay = U.uDay.value;
  if (!S.vol) { S.vol = new THREE.WebGL3DRenderTarget(W, 104, 112, { depthBuffer: false }); const t = S.vol.texture; t.minFilter = t.magFilter = THREE.LinearFilter; t.format = THREE.RGBAFormat; t.type = THREE.UnsignedByteType; t.generateMipmaps = false; U.uSV.value = t; }
  S.lay ??= new THREE.Mesh(quadGeo(), new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: QVS, fragmentShader: PLAIN_LAY, uniforms: { ...U, uLayer: { value: 0 } }, depthTest: false, depthWrite: false })); S.lay.frustumCulled = false; S.layS ??= new THREE.Scene(); if (!S.lay.parent) S.layS.add(S.lay);
  const cam = new THREE.Camera(); for (let k = 0; k < 112; k++) { S.lay.material.uniforms.uLayer.value = k; renderer.setRenderTarget(S.vol, k); renderer.render(S.layS, cam); } renderer.setRenderTarget(null);
}
/** For each material that has a pattern: how large what repeats is, how large one piece of it, how far every other row is shifted, how wide the joints are and how
 *  dark, how much one piece differs from the next, and how rough all of it is. In metres. */
const PLAIN_PATTERN = { 0: [4, 4, 4, 4, 0, 0, 0, 0, .05], 1: [10.96, 8, 2.74, 1, 0, .025, .4, .1, .06], 2: [4.8, 4.8, 1.2, .6, 0, .02, .45, .28, .1], 3: [2.56, 3.8, .16, 1.9, 0, .008, .35, .32, .14], 4: [2, 2, .015, .015, 0, 0, 0, .3, .1], 5: [2.4, 2.4, .3, .3, 0, .012, .3, .1, .02], 7: [2, 2, .1, .1, 0, 0, 0, .3, .6], 11: [4, 4, 4, 4, 0, 0, 0, 0, .14], 13: [4, 4, .03, .03, 0, 0, 0, .3, .4], 15: [3.52, 2.4, .44, .15, .5, .016, .3, .4, .15], 16: [2.72, 3.36, .34, .42, .5, .05, .4, .35, .1], 17: [6, 6, 6, 6, 0, 0, 0, 0, .16], 18: [5.2, 6.4, 1.3, 1.6, 0, .025, .35, .2, .05], 19: [3.04, 2.4, .38, .3, .37, .035, .5, .4, .15] };
function layPatterns() {
  const N = 512, K = 20, D = new Uint8Array(N * N * K * 2).fill(128) /* how bright, and how much of it is mortar */, h = (a, b, c) => { let t = Math.imul(a + 1, 374761393) + Math.imul(b + 1, 668265263) + Math.imul(c + 1, 1274126177) | 0; t = Math.imul(t ^ t >>> 13, 1274126177); return ((t ^ t >>> 16) >>> 0) / 4294967296; };
  for (const k in PLAIN_PATTERN) { const [W, H, sx, sy, shift, joint, dark, vary, rough] = PLAIN_PATTERN[k], cols = Math.round(W / sx), rows = Math.round(H / sy), at = k * N * N, soft = W / N;
    const G = [8, 32, 128].map(n => Float32Array.from({ length: n * n }, (_, i) => h(i % n, i / n | 0, n + +k))), noise = (x, y) => { let s = 0; G.forEach((g, i) => { const n = [8, 32, 128][i], u = x * n / N, v = y * n / N, a = u | 0, b = v | 0, f = u - a, t = v - b, a1 = (a + 1) % n, b1 = (b + 1) % n; s += ((g[b * n + a] * (1 - f) + g[b * n + a1] * f) * (1 - t) + (g[b1 * n + a] * (1 - f) + g[b1 * n + a1] * f) * t - .5) * [.4, .35, .25][i]; }); return s * 2; };
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const v = (y + .5) / N * H, r = Math.floor(v / sy), u = (x + .5) / N * W + (r & 1) * shift * sx, c = Math.floor(u / sx) % cols, d = Math.min(u % sx, sx - u % sx, v % sy, sy - v % sy); let t = 1 + (h(c, r % rows, +k) - .5) * vary + noise(x, y) * rough; const j = joint ? clamp((joint * .5 + soft - d) / soft, 0, 1) : 0; if (+k !== 15) t *= 1 - dark * j; const o = (at + y * N + x) * 2; D[o] = clamp(t * 128, 0, 255); D[o + 1] = +k === 15 ? j * 190 : 0; } }
  const t = new THREE.DataArrayTexture(D, N, N, K); t.format = THREE.RGFormat; t.type = THREE.UnsignedByteType; t.wrapS = t.wrapT = THREE.RepeatWrapping; t.minFilter = THREE.LinearMipmapLinearFilter; t.magFilter = THREE.LinearFilter; t.generateMipmaps = true; t.anisotropy = 2; t.unpackAlignment = 1; t.needsUpdate = true; return t;
}
const PLAIN_SCALES = `const vec2 SCALES[24]=vec2[24](${Array.from({ length: 24 }, (_, k) => { const p = PLAIN_PATTERN[k < 20 ? k : 0]; return p ? `vec2(${(1 / p[0]).toFixed(5)},${(1 / p[1]).toFixed(5)})` : 'vec2(.25)'; }).join(',')});\n`;
const has9 = (m, f) => m.fragmentShader === f;
/** What it takes to draw a material `h`, as it was to begin with, with these layers: [vertex shader, fragment shader, defines, uniforms]. */
function plainMade(h, q) {
  const D = { ...h.defines }, batch = h.defines.BATCH, solid = has9(h, FS), glass = has9(h, GFS), sign = has9(h, SFS), pick = [['LIT', q.light], ['TEXTURED', q.textures], ['FOG', q.fog], ['SHADOW', q.shadow], ['MOVING', q.moving], ['DIRECTIONS', q.directions], ['LAMPS', q.lamps], ['RAW', q.raw]], all = { uL9: U.uL9, uSV: U.uSV, uPT: U.uPT, ...h.uniforms };
  if (q.today || !solid && !glass && !sign) return q.raw ? [h.vertexShader, h.fragmentShader, D, h.uniforms] : [h.vertexShader, h.fragmentShader.replace('void main()', 'void main9()') + '\n' + PLAIN_TONE + 'void main(){main9();o.rgb=tone(o.rgb);' + (h.transparent ? '}' : 'o.a=1.;}'), D, all];
  for (const [k, on] of pick) if (on) D[k] = 1; return [solid ? PLAIN_SCALES + (batch ? PLAIN_VS : h.vertexShader) : h.vertexShader, solid ? PLAIN_SCALES + PLAIN_FS : glass ? PLAIN_GLASS : PLAIN_SIGN, D, all];
}
/** Every layer the plain picture has in the game. */
const plainAll = () => ({ light: 1, textures: 1, fog: !LOOK.haze, shadow: 1, moving: 1, directions: 1, lamps: LOOK.lamps, today: LOOK.fine, raw: LOOK.haze });
/** What a material is made of to begin with, whatever has become of it since. */
function madeOf(m) { let h = LOOK.had.get(m); if (!h) LOOK.had.set(m, h = { vertexShader: m.vertexShader, fragmentShader: m.fragmentShader, defines: { ...m.defines }, uniforms: m.uniforms, transparent: m.transparent }); return h; }
/** Makes a material what the present way of drawing takes. */
function wear(m) { if (!m.isShaderMaterial || m.plain) return; const h = madeOf(m); [m.vertexShader, m.fragmentShader, m.defines, m.uniforms] = plainMade(h, plainAll()); m.needsUpdate = true; }
/** All that is new since the last time: things come and go, and some bring a material of their own. */
function wearNew() { const go = o => { if (o.material?.isShaderMaterial && !LOOK.had.has(o.material) && !o.material.plain) wear(o.material); }; scene.traverse(go); handScene?.traverse(go); }
/** Changes the way of drawing. The picture's own shaders, page/afar.js included, all come from here. */
function pictureWay({ fine, haze, lamps }) {
  const L = LOOK, same = L.set && L.fine === fine && L.haze === haze && L.lamps === lamps; if (same) return; Object.assign(L, { fine, haze, lamps, set: true }); if (!fine) U.uPT.value ??= layPatterns();
  wearNew(); for (const m of L.had.keys()) wear(m); for (const b of batches) for (const m of b.sides) { m.never = !fine && b.name.startsWith('glassFar') && m.layers.mask === NEAR; if (m.never) m.visible = false; } if (post.panes) post.panes.n = 0; afarAnew();
}
/** For the pictures of other platforms: as bright as it is, with the distance, whichever way the rest is drawn. */
function rawOf(m) { const [v, f, D, u] = plainMade(madeOf(m), { ...plainAll(), moving: 0, raw: 1 }), r = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: v, fragmentShader: f, defines: D, uniforms: u, side: m.side }); r.plain = true; return r; }
// ---------- for page/ladder.js: other layers than the game itself has, on materials of their own that are given back afterwards
/** Everything there is to draw, with the material it has by itself and what it is. */
function plainKinds() {
  const S = SIMPLE, L = [], kind = new Map(Object.entries(MAT).map(([k, m]) => [m, k])); for (const b of batches) for (const m of b.sides) kind.set(m.mat9 || m.material, b.name.split(' ')[0].replace('rooms', 'main').replace('names', 'sign') + '+');
  scene.traverse(o => { if (!o.material) return; const m = o.mat9 ??= o.material; let k = kind.get(m) || (m.isShaderMaterial && has9(madeOf(m), SFS) ? 'board' : 'other'); if (k === 'other') for (let q = o; q; q = q.parent) if (q === sky) k = 'sky'; L.push([o, m, k]); }); S.list = L;
}
/** What a thing is drawn with in the plain picture, or null if it is left out. */
function plainOf(m, k) {
  const S = SIMPLE, q = S.on, key = k + JSON.stringify(q) + m.id; if (S.sets.has(key)) return S.sets.get(key); const n = k.replace('+', ''), on = ['npc', 'inst', 'many'].includes(n) ? q.people : ['main', 'rigid'].includes(n) ? true : n.startsWith('glass') ? q.windows : n === 'sign' || n === 'board' ? q.signs : q.sky; let r = null;
  if (on && m.isShaderMaterial) { const [v, f, D, u] = plainMade(madeOf(m), q); r = new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: v, fragmentShader: f, defines: D, uniforms: u }); for (const k of ['side', 'transparent', 'depthWrite', 'depthTest', 'blending', 'blendSrc', 'blendDst', 'blendSrcAlpha', 'blendDstAlpha']) r[k] = m[k]; r.plain = true; } S.sets.set(key, r); return r;
}
/** Every thing gets the material for the layers that are on. */
function plainDress() {
  const S = SIMPLE; plainKinds(); if (S.on.light && !S.on.directions) layLight(); if (S.on.textures) U.uPT.value ??= layPatterns();
  const none = S.none ??= Object.assign(new THREE.MeshBasicMaterial(), { visible: false }); for (const [o, m, k] of S.list) o.material = !S.on.today && k === 'glassFar+' && o.layers.mask === NEAR ? none : plainOf(m, k) || none; if (post.panes) post.panes.n = 0;
}
/** Everything as it was. */
function plainUndress() { const S = SIMPLE; if (S.list) for (const [o, m] of S.list) { o.material = m; o.mat9 = undefined; } S.list = null; post.plain = null; if (post.panes) post.panes.n = 0; }
/** One picture, straight to the screen. */
function plainDraw(dt) {
  const c = camera, N = c.near, Fa = c.far, gl = renderer.getContext(), skies = !SIMPLE.list || !!SIMPLE.on.sky; let t9 = bench && performance.now(); const did = name => { if (t9) { const t = performance.now(); took('of it: ' + name, t - t9); t9 = t; } };
  if (!SIMPLE.list && LOOK.n++ % 30 === 0) wearNew(); renderer.info.reset(); if (!SIMPLE.list || SIMPLE.on.moving) { U.uUp.value = 0; dyn.render(); did('shadows of people'); } U.uUp.value = 1; U.uL9.value = post.l[0].texture; c.updateMatrixWorld(); DEEP.on = hideUnseen(); post.choose(c); did('choosing what is in view'); if (skies) afarStep(); did('the other platforms'); post.leaveOut();
  renderer.setRenderTarget(null); gl.depthRange(0, 1); renderer.setClearColor(0x000000, 1); renderer.clear(); const go = (n, f, a, b, mask, what = scene) => { c.near = n; c.far = f; c.updateProjectionMatrix(); c.layers.mask = mask; gl.depthRange(a, b); renderer.render(what, c); scene.matrixWorldAutoUpdate = false; };
  const P9 = post.panesNow(); for (const m of P9.mats) m.visible = false; sky.visible = false; go(N, 42, .05, .5, BOTH | NEAR); for (const m of P9.mats) m.visible = true; sky.visible = skies; go(40, Fa, .5, 1, BOTH | FAR); go(N, 42, .05, .5, BOTH | NEAR, P9.scene);
  sky.visible = true; c.near = N; c.far = Fa; c.updateProjectionMatrix(); U.uUp.value = 0; scene.matrixWorldAutoUpdate = true; if (started && !SIMPLE.list) { gl.depthRange(0, .05); renderer.render(handScene, handCam); } gl.depthRange(0, 1); gl.invalidateFramebuffer(gl.FRAMEBUFFER, [gl.DEPTH]); did('drawing the city'); if (!post.kept && !DEEP.on) hiddenAsk(); game.info = { ...renderer.info.render }; if (!SIMPLE.list) plainEye(dt); did('getting used to the light');
}
/** The eye gets used to the light by what has been drawn: now and then a hundred points of it are looked at, undoing what tone() has done to them. */
const PLAIN_EXP = { src: `precision highp float; uniform sampler2D uT,uL; uniform float uK; out vec4 o;
void main(){float p=texelFetch(uL,ivec2(0),0).r,E=p>0.?p:1.,s=0.,w=0.,m=0.;for(int y=0;y<9;y++)for(int x=0;x<12;x++){vec3 y2=texelFetch(uT,ivec2(x,y),0).rgb;y2*=y2;vec3 a=2.31-2.06*y2,b=.03-.54*y2,c=min((sqrt(b*b+.56*a*y2)-b)/(2.*a)/E,vec3(6.));
  vec2 q=(vec2(x,y)+.5)/vec2(12.,9.)-vec2(.5,.45);float k=exp(-dot(q,q)*5.),l=dot(c,vec3(.25,.6,.15));k*=smoothstep(.0008,.01,l)*.97+.03;s+=k*log(l+.004);m+=k*l;w+=k;}
 float e=clamp(.30*pow(mix(exp(s/w),m/w,.6),-.62),.13,3.3);o=vec4(p>0.?mix(p,e,uK):e);}` };
function plainEye(dt) {
  const S = SIMPLE, gl = renderer.getContext(); S.eyeT = (S.eyeT || 0) + dt; const jump = post.at.distanceTo(camera.position) > 6; post.at.copy(camera.position); if (jump) S.eyeN = 8; if (S.eyeN > 0) S.eyeN--; else if (S.eyeT < .05) return;
  if (!S.eye) { S.eye = new THREE.WebGLRenderTarget(12, 9, { depthBuffer: false, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter }); } renderer.setRenderTarget(S.eye); gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null) /* three.js would believe that it is */; gl.blitFramebuffer(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, 0, 0, 12, 9, gl.COLOR_BUFFER_BIT, gl.NEAREST);
  pass(PLAIN_EXP, { uT: { value: S.eye.texture }, uL: { value: post.l[0].texture }, uK: { value: S.eyeN > 0 ? .7 : 1 - Math.exp(-S.eyeT * 1.8) } }, post.l[1]); post.l.reverse(); S.eyeT = 0; renderer.setRenderTarget(null);
}
