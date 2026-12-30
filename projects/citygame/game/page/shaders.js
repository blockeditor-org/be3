// All GLSL. Everything is lit by one shader: sun + static shadow map outside, analytic room light inside.
/** A phone or a tablet: less memory, a smaller screen, and a graphics card to match. */
const TOUCH = matchMedia('(pointer:coarse)').matches;
/** Finer light, shadows and effects, which are laid down while the page loads: the menu asks for it, and without a word a phone does without (SET.rich in page/menu.js). */
const RICH = (() => { try { return JSON.parse(localStorage.getItem('lm-state'))?.set?.rich ?? !TOUCH; } catch (e) { return !TOUCH; } })();
/** Every platform has its own part of the light volumes and of the shadow map, side by side: which one a place is in, and its middle. */
const GLSL_PLAT = `const float PLN=${PLAT.length}.;
float platOf(float x){float b=0.,d=1e9,e;${PS.map(p => `e=abs(x-(${PLAT[p].cx.toFixed(1)}));if(e<d){d=e;b=${p}.;}`).join('')}return b;}
float platX(float p){return ${PS.slice(1).map(p => `p>${p - .5}?${PLAT[p].cx.toFixed(1)}:`).reverse().join('')}${PLAT[0].cx.toFixed(1)};}
`;
/** What is drawn rises from the third floor up: game/city/rise.js. Light, shadows and patterns are looked up where things would be without it. */
const RISELV = Math.max(...LEVELS.map(L => L.length)), GLSL_RISE = `uniform highp sampler2D uRise; uniform float uUp,uCar;
const float LV[${PLAT.length * RISELV}]=float[](${LEVELS.flatMap((L, p) => Array.from({ length: RISELV }, (_, k) => ((p === GIANT.p ? 999 : L[k] ?? 999) * FH).toFixed(1))).join(',')});
vec2 riseHere(vec3 w,float p,int k){if(k<0)return vec2(0);vec2 q=(vec2(w.x-platX(p),w.z)/${RISE.cell.toFixed(2)}+${(RISE.n / 2).toFixed(1)})/${RISE.n}.;if(min(q.x,q.y)<=.003||max(q.x,q.y)>=.997)return vec2(0);return textureLod(uRise,vec2((q.x+p)/PLN,(q.y+float(k))/${RISELV}.),0.).rg;}
/** What a point rises by; x is what the band there takes up. With s, the whole storey under a band stretches. */
vec2 risen(vec3 w,float s){float p=platOf(w.x);int k=-1,o=int(p)*${RISELV};float d=s>.5?${FH.toFixed(1)}:${RISE.band.toFixed(2)};for(int i=0;i<${RISELV};i++)if(w.y>=LV[o+i]-d-.005)k=i;if(k<0)return vec2(0);float h=riseHere(w,p,k).x,t=(w.y-LV[o+k])/d+1.;if(t>1.02)return vec2(0,h);float l=riseHere(w,p,k-1).x;return vec2(h-l,mix(l,h,clamp(t,0.,1.)));}
`;
const GLSL_COMMON = `
precision highp float; precision highp int; precision highp sampler3D; precision highp usampler3D;
${GLSL_PLAT}uniform vec3 uSunD, uEye; uniform float uDay, uTime, uLit;
const vec3 PD = normalize(vec3(-.22,-.34,-.91));
float h11(float p){p=fract(p*.1031);p*=p+33.33;p*=p+p;return fract(p);}
float h21(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float vn(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y);}
vec3 skyRefl(vec3 d){float c=dot(d,PD);vec3 k=vec3(.012,.014,.02)+vec3(.13,.32,.5)*smoothstep(.70,.86,c)*(.25+.75*uDay);
  k+=vec3(.05,.07,.09)*uDay*smoothstep(-.2,.5,d.y);return k+vec3(1.,.9,.75)*uDay*6.*pow(max(dot(d,uSunD),0.),350.);}
`;
// The baked light volume: 2 m cells, 112 layers laid out in one picture. A = daylight, B = lamp light, W = main direction.
const GLSL_VOL = `
uniform sampler2D uVA,uWA,uVB,uWB;
struct Vol{vec3 a,da,b,db;float vis,lm;};
const vec3 SUNC=vec3(1.,.86,.68)*5.2;
vec3 volP(vec3 w,out float pl,out float k){pl=platOf(w.x);vec3 q=vec3(w.x-platX(pl)+104.,w.z+104.,w.y+36.)*.5;vec3 e=min(q,vec3(104.,104.,112.)-q);k=smoothstep(0.,4.,min(e.x,min(e.y,e.z)));q.xy=clamp(q.xy,.51,103.49);q.x+=pl*104.;q.z=clamp(q.z-.5,0.,111.);return q;}
void volUV(vec3 q,out vec2 u0,out vec2 u1,out float f){float l=floor(q.z),m=min(l+1.,111.);f=q.z-l;u0=(vec2(mod(l,8.),floor(l/8.))*vec2(PLN*104.,104.)+q.xy)/vec2(PLN*832.,1456.);u1=(vec2(mod(m,8.),floor(m/8.))*vec2(PLN*104.,104.)+q.xy)/vec2(PLN*832.,1456.);}
Vol vol(vec3 w){float pl,k,f;vec2 u,v;volUV(volP(w,pl,k),u,v,f);vec4 a=mix(textureLod(uVA,u,0.),textureLod(uVA,v,0.),f),b=mix(textureLod(uVB,u,0.),textureLod(uVB,v,0.),f),c=mix(textureLod(uWA,u,0.),textureLod(uWA,v,0.),f),d=mix(textureLod(uWB,u,0.),textureLod(uWB,v,0.),f);
  float n=1./max(a.a,.02);Vol r;r.a=mix(vec3(.16,.24,.36),a.rgb*n,k);r.da=mix(PD*.8,c.rgb*n,k);r.b=b.rgb*n*k;r.db=d.rgb*n*k;r.vis=mix(1.,c.a*n,k);r.lm=d.a*n*k;return r;}
vec3 dayA(){return mix(vec3(.035,.05,.085),vec3(3.1,3.5,4.1),uDay);}
float lampK(){return mix(1.,.34,uDay);}
vec3 irr(Vol v,vec3 n){return v.a*dayA()*max(1.+.667*dot(v.da,n),.12)+v.b*lampK()*max(1.+.667*dot(v.db,n),.12);}
vec3 lampC(float x){float p=platOf(x);return ${PS.slice(1).map(p => `p>${p - .5}?vec3(${PLAT[p].lamp}):`).reverse().join('')}vec3(${PLAT[0].lamp});}
`;
const GLSL_SUN = `
uniform highp sampler2DShadow uS,uDS; uniform mat4 uSM,uDM; uniform float uTx;
/** How deep a flat surface with normal n lies, per step across a shadow map: without it every texel compares a whole patch of a
 * slanting wall with the depth at its middle, and the wall shades itself in stripes. */
vec2 slope(mat4 m,vec3 n){vec3 a=vec3(m[0][0],m[1][0],m[2][0]),b=vec3(m[0][1],m[1][1],m[2][1]),c=vec3(m[0][2],m[1][2],m[2][2]);float k=dot(n,c),l=length(c);k=(k<0.?-1.:1.)*max(abs(k),l*.07);return -vec2(dot(n,a),dot(n,b))/k*l*l/dot(a,a);}
/** Three by three texels, smoothly weighted, each compared with where the surface itself is at the middle of that texel. */
float soft(highp sampler2DShadow S,vec3 c,vec2 dz,float N,vec2 o,vec2 k,float bias){
  vec2 p=c.xy*N,b=floor(p)+.5,f=p-b,w0=.5*(.5-f)*(.5-f),w1=.75-f*f,w2=.5*(.5+f)*(.5+f);float s=0.,z=c.z-bias-(abs(dz.x)+abs(dz.y))/N*.12;
  for(int j=0;j<3;j++)for(int i=0;i<3;i++){vec2 q=b+vec2(i-1,j-1);float w=(i==0?w0.x:i==1?w1.x:w2.x)*(j==0?w0.y:j==1?w1.y:w2.y);s+=w*texture(S,vec3((q/N+o)*k,z+dot(dz,(q-p)/N)));}
  return s;}
/** Sunlight past everything that stands still. n: how the surface really lies, not how it is shaded. */
float shadow(vec3 w,vec3 n){
  float pl=platOf(w.x); vec3 c=(uSM*vec4(w-vec3(platX(pl),0,0),1.)).xyz*.5+.5;
  if(c.x<.002||c.y<.002||c.x>.998||c.y>.998||c.z>1.) return 1.;
  return soft(uS,c,slope(uSM,n),1./uTx,vec2(pl,0),vec2(1./PLN,1),.00022);}
float shadow1(vec3 w){float pl=platOf(w.x);vec3 c=(uSM*vec4(w-vec3(platX(pl),0,0),1.)).xyz*.5+.5;if(c.x<.002||c.y<.002||c.x>.998||c.y>.998||c.z>1.)return 1.;c.x=(c.x+pl)/PLN;c.z-=.0006;return texture(uS,c);}
float shadowD(vec3 w,vec3 n){vec3 c=(uDM*vec4(w+n*.03,1.)).xyz*.5+.5;vec2 e=abs(c.xy-.5);if(max(e.x,e.y)>.495||c.z>1.)return 1.;
  return mix(soft(uDS,c,slope(uDM,n),float(textureSize(uDS,0).x),vec2(0),vec2(1),.0003),1.,smoothstep(.42,.49,max(e.x,e.y)));}
`;
const GLSL_LAMPS = `
uniform highp usampler3D uLC; uniform highp sampler2D uLD;
/** Direct light from the lamps near a point, with highlights. */
vec3 lamps(vec3 w,vec3 n,vec3 V,float gl,out vec3 sp){
  vec3 L=vec3(0);sp=vec3(0);float pl=platOf(w.x);vec3 q=vec3(w.x-platX(pl)+104.,w.z+104.,w.y+36.)*.25;if(q.x<-3.||q.y<-3.||q.z<0.||q.x>=55.||q.y>=55.||q.z>=56.)return L;q.xy=clamp(q.xy,0.,51.9);/* what hangs over the edge is lit by the lamps next to it */ivec3 c=ivec3(q);c.x=(c.x+int(pl)*52)*2;
  for(int j=0;j<2;j++){uvec4 id=texelFetch(uLC,c+ivec3(j,0,0),0);for(int k=0;k<4;k++){int i=int(id[k]);if(i==0)return L;vec4 a=texelFetch(uLD,ivec2(0,i),0);vec3 d=a.xyz-w;float r2=dot(d,d),x=r2/(a.w*a.w);if(x>=1.)continue;vec3 I=texelFetch(uLD,ivec2(1,i),0).rgb*(1.-x)*(1.-x)/(r2+.35);d*=inversesqrt(r2+1e-4);float nl=dot(n,d);
    L+=I*max(nl*.9+.1,0.);if(gl>.03&&nl>0.){float s=mix(12.,220.,gl);sp+=I*pow(max(dot(n,normalize(d+V)),0.),s)*(s+8.)*.04*gl*nl;}}}
  return L;}
`;
/** Which way and where a thing stands: its own matrix, or in a batch (page/batch.js) the frame that its vertices name. */
const GLSL_STAND = `
uniform float uSince; // s since people, and what they carry, were last moved
#ifdef BATCH
uniform highp sampler2D uFrames;
in vec2 up;
#define UP (up*8.)
#define STAND mat4 stand=mat4(1.);
#define FRAME texelFetch(uFrames,ivec2(int(room/8192.),0),0)
#define ROOM mod(room,8192.)
vec3 toCity(vec4 q,vec3 v){return vec3(q.x*v.x+q.y*v.z,v.y,q.x*v.z-q.y*v.x);}
vec3 toThing(vec4 q,vec3 v){return vec3(q.x*v.x-q.y*v.z,v.y,q.x*v.z+q.y*v.x);}
#else
#define STAND mat4 stand=modelMatrix;
#define ROOM room
#endif
`;
const VS = GLSL_COMMON + GLSL_AIR + GLSL_RISE + GLSL_STAND + `
in vec4 anrm; in vec4 acol;
#ifndef NPC
in float room;
#else
// People: game/player/bodies.js has the parts, game/life/looks.js what each look wears, game/life/gestures.js the angles.
uniform highp sampler2D uLook;
in vec4 part,iP,iL,iR,iM,iB,iH,iA,iV;
vec4 lk(int k){int i=int(iA.x+.5);return texelFetch(uLook,ivec2((i&15)*12+k,i>>4),0);}
vec2 fwd(vec2 q,float a){float c=cos(a),s=sin(a);return vec2(q.x*c+q.y*s,q.y*c-q.x*s);}
vec2 rot(vec2 q,float a){float c=cos(a),s=sin(a);return vec2(q.x*c-q.y*s,q.x*s+q.y*c);}
/** A limb hanging from its joint: bent by b around l below it, then swung forward by a. */
void limb(inout vec3 q,inout vec3 n,float l,float a,float b){float w=b*smoothstep(.05,-.05,q.y+l);q.y+=l;q.yz=fwd(q.yz,w);n.yz=fwd(n.yz,w);q.y-=l;q.yz=fwd(q.yz,a);n.yz=fwd(n.yz,a);}
#endif
#ifdef BATCH
// what the pixels can work out for themselves is not handed on: that is memory to go through for each of a million corners
out vec4 vWH; out vec3 vN; out mediump vec3 vC; flat out int vM,vR9;
void main(){vec3 w=position;vec2 u=UP;vWH=vec4(w,u.y);vN=toCity(FRAME,anrm.xyz);vC=acol.rgb;vM=int(acol.a*255.+.5);vR9=int(room+.5);if((vR9&8191)==0)w=blown(w,anrm.w,vM&31);gl_Position=projectionMatrix*viewMatrix*vec4(w.x,w.y+u.x*uUp,w.z,1.);}
#else
out vec3 vW,vP,vN,vC,vL,vV; flat out int vM; flat out int vR; out float vH;
void main(){
  vec3 p=position,n=anrm.xyz,c=acol.rgb; float rm=0.; vM=int(acol.a*255.+.5);
#ifndef NPC
  rm=ROOM;
#else
  int bone=int(part.x+.5),bit=int(part.y+.5),slot=int(part.z+.5),code=int(part.w+.5); vec4 M7=lk(7),M8=lk(8); int heads=int(M7.a); float ly=iA.z,h=lk(0).a; bool bed=ly>.5&&bone!=5;
  if(bit>0&&((((bit>24?int(M8.a):heads)>>((bit-1)%24))&1)==0||bed||ly>.5&&(bit>24||bit>15&&bit!=22)||bit==47&&iR.x+iR.z>1. /* a cane, only in a hand that hangs down */)){gl_Position=vec4(2.,2.,2.,1.);return;}
  float y0=p.y,bw=lk(2).a,wide=mix(lk(4).a,lk(3).a,smoothstep(.98,1.28,y0))*bw,li=lk(9).a,ft=smoothstep(-.01,.05,p.z),up=bone==0?smoothstep(.9,1.1,y0):bone==3||bone==4||bone==5?1.:0.;
  if(bone==0||bone==6){float t=(y0-1.07)/.115,b=(y0-1.255)/.062;p.z*=mix(1.,bw,.7);p.z+=ft*(lk(5).a*exp(-t*t)+lk(6).a*exp(-b*b)*smoothstep(.17,.08,abs(p.x)));p.x*=wide;}
  if(bone==1||bone==2){float s=bone==1?-.08:.08;p.xz=vec2(s*wide+(p.x-s)*(y0<.12?1.:li),p.z*(y0<.12?1.:li));vec3 q=p-vec3(0,.9,0);vec2 a=bone==1?iL.xy:iL.zw;limb(q,n,.43,a.x,-a.y);p=q+vec3(0,.9,0);}
  else if(bone==6){float s=smoothstep(-.1,.1,p.x),k=smoothstep(.99,.8,y0);vec2 a=mix(iL.xy,iL.zw,s);vec3 q=p-vec3(0,.9,0);limb(q,n,.43,a.x*k,-a.y*.9);p=q+vec3(0,.9,0);}
  else if(bone==3||bone==4){float s=bone==3?-1.:1.,X=s*.196;vec4 a=bone==3?iR:iM;vec3 q=vec3((p.x-X)*li,p.y-1.355,p.z*li);float w=smoothstep(.04,-.04,q.y+.262);q.y+=.262;q.yz=fwd(q.yz,a.z*w);n.yz=fwd(n.yz,a.z*w);q.xz=rot(q.xz,s*a.w*w);n.xz=rot(n.xz,s*a.w*w);q.y-=.262;q.xy=rot(q.xy,s*a.y);n.xy=rot(n.xy,s*a.y);q.yz=fwd(q.yz,a.x);n.yz=fwd(n.yz,a.x);p=q+vec3(X*mix(1.,wide,.8),1.355,0);}
  else if(bone==5){vec3 q=p-vec3(0,1.46,0);bool hat=(heads&(15<<16|1<<20))!=0;if(hat&&bit>0&&bit<13&&q.y>.2)q=vec3(q.xz*.93,min(q.y,.262)).xzy;float hd=lk(1).a;
    if(code==1){float t=uTime+iA.x*.37,k=fract(t*.23+h11(iA.x)),sh=smoothstep(.0,.012,k)*smoothstep(.034,.022,k);q.y=mix(q.y,.151,sh*.94);if(ly>.5)q.y=mix(q.y,.147,.95);}
    else if(code==2||code==3||code==5){float u=q.x/.027,o=ly>0.?0.:iA.w*(1.-u*u);q.y+=iH.w*.011*(u*u-.35);if(code==3)q.y-=o*.02;if(code==5&&y0<1.534)q.y-=o*.019;}
    else if(code==4)q.y+=iH.w*.004;
    if(q.y>.0){q*=hd;}else q.xz*=mix(1.,hd,.5); q.xy=rot(q.xy,iH.z);n.xy=rot(n.xy,iH.z);q.yz=fwd(q.yz,-iH.y);n.yz=fwd(n.yz,-iH.y);q.xz=rot(q.xz,-iH.x);n.xz=rot(n.xz,-iH.x);p=q+vec3(0,1.46,0);}
  if(up>0.){vec3 q=p-vec3(0,.95,0);q.xz=rot(q.xz,-iB.y*up);n.xz=rot(n.xz,-iB.y*up);q.xy=rot(q.xy,iB.z*up);n.xy=rot(n.xy,iB.z*up);q.yz=fwd(q.yz,-iB.x*up);n.yz=fwd(n.yz,-iB.x*up);p=q+vec3(0,.95,0);}
  p*=h; p.y-=iB.w; float hip=.9*h-iB.w;
  if(ly>0.){float a=ly*1.5708;if(bed){p.xz*=vec2(bone>2?.8:1.55,.62);if(bone==1||bone==2)p.x*=.66;}vec2 q=fwd(vec2(p.y-hip,p.z),a);n.yz=fwd(n.yz,a);p.y=q.x+mix(hip,bone==5?.17:.1,ly);p.z=q.y+.7*ly;}
  vM=int(acol.a*255.+.5); if(slot!=255)c=lk(slot).rgb*(code==4?.72:1.)*acol.r; if(bed){c=vec3(floor(iA.w/65536.),mod(floor(iA.w/256.),256.),mod(iA.w,256.))/255.;vM=4;}
  float cy=cos(iP.w),sy=sin(iP.w); p=vec3(p.x*cy+p.z*sy,p.y,-p.x*sy+p.z*cy)+iP.xyz+iV.xyz*uSince; n=vec3(n.x*cy+n.z*sy,n.y,-n.x*sy+n.z*cy); rm=iA.y;
#endif
  vec4 w=vec4(p,1.);
#ifdef USE_INSTANCING
  w=instanceMatrix*w; w=vec4(w.xyz+vec3(instanceMatrix[0].w,instanceMatrix[1].w,instanceMatrix[2].w)*uSince,1.); n=mat3(instanceMatrix)*n; n=normalize(n); // the row that a matrix has no use for says how fast the thing moves
  // patterns stick to the thing itself, in its own size, wherever it is carried
  vP=position*vec3(length(instanceMatrix[0].xyz),length(instanceMatrix[1].xyz),length(instanceMatrix[2].xyz)); vL=anrm.xyz;
#elif defined(NPC)
  vP=position*lk(0).a; vL=anrm.xyz;
#else
  vP=w.xyz; vL=n;
#endif
  STAND w=stand*w; vV=transpose(mat3(stand))*(uEye-w.xyz); vW=w.xyz; vN=normalize(mat3(stand)*n); vC=c; vR=int(rm+.5);
#if defined(NPC)
  float cr=riseHere(iP.xyz,platOf(iP.x),0).y; float up2=risen(iP.xyz+vec3(0,cr>.5?0.:.5,0),cr).y; vH=0.;
#elif defined(USE_INSTANCING)
  vec3 q0=(modelMatrix*vec4(instanceMatrix[3].xyz,1.)).xyz; float up2=risen(q0,0.).y; vH=0.;
#elif defined(RIGID)
  float up2=uCar; vH=0.;
#else
  vec2 hr=risen(vW,vM>=224?1.:0.); float up2=hr.y; vH=hr.x; if(vR==0)w.xyz=blown(w.xyz,anrm.w,vM&31);
#endif
  w.y+=up2*uUp; gl_Position=projectionMatrix*viewMatrix*w;
}
#endif`;
const FS = GLSL_COMMON + GLSL_AIR + GLSL_VOL + GLSL_WET + GLSL_SUN + GLSL_LAMPS + GLSL_FINISH + `
uniform int uTest; // what to leave out, for page/bench.js to see what it costs
uniform highp sampler2D uRooms,uOpen;
out vec4 o;
#ifdef BATCH
uniform highp sampler2D uFrames; in vec4 vWH; in vec3 vN; in mediump vec3 vC; flat in int vM,vR9; vec3 vP,vL,vV;
#define vW vWH.xyz
#define vH vWH.w
#define vR (vR9&8191)
vec3 toThing(vec4 q,vec3 v){return vec3(q.x*v.x-q.y*v.z,v.y,q.x*v.z+q.y*v.x);}
#else
in vec3 vW,vP,vN,vC,vL,vV; flat in int vM; flat in int vR; in float vH;
#endif
vec2 gw2;
float grid(vec2 q,vec2 s,float w,float fw){vec2 d=abs(fract(q/s-.5)-.5)*s,f=gw2*.9+1e-4;
  vec2 l=(1.-smoothstep(vec2(w)-f*.2,vec2(w)+f,d))*min(vec2(1.),w*2.6/f)*clamp(s/(f*5.)-.3,0.,1.);return max(l.x,l.y);}
float vn3(vec3 p){float z=floor(p.z),f=p.z-z;f=f*f*(3.-2.*f);vec2 o=vec2(37.13,17.71);return mix(vn(p.xy+o*z),vn(p.xy+o*(z+1.)),f);}
float jt(vec2 q,vec2 s,float w,float e){vec2 d=abs(fract(q/s-.5)-.5)*s;return smoothstep(w+e,w,min(d.x,d.y));}
/** Relief in metres. Worked out from the pattern itself, so it is sharp at every pixel. */
float relief(int m,vec2 q,float e){
  if(m==1)return -.008*jt(q,vec2(2.74,1.),.01,e);
  if(m==2)return -.006*jt(q,vec2(1.2,.6),.008,e)+.0012*vn(q*22.);
  if(m==3)return -.005*jt(q,vec2(.16,50.),.003,e)+.0009*vn(q*vec2(60.,3.));
  if(m==5)return -.003*jt(q,vec2(.3),.004,e);
  if(m==15){float rw=floor(q.y/.15);return -.010*jt(vec2(q.x+mod(rw,2.)*.22,q.y),vec2(.44,.15),.007,e)+.003*vn(q*17.);}
  if(m==16){float rw=floor(q.y/.42);vec2 f=fract(vec2(q.x+mod(rw,2.)*.17,q.y)/vec2(.34,.42));return -.03*smoothstep(0.,.1+e,f.y)*(f.y*.7+.3)+.022*sin(f.x*3.14159);}
  if(m==18){vec2 s=vec2(1.3,1.6);return -.007*jt(q,s,.01,e);}
  float rw=floor(q.y/.3);vec2 f=abs(fract(vec2(q.x/.38+h11(rw)*3.,q.y/.3))-.5);return -.016*smoothstep(.40,.5+e,max(f.x,f.y))+.004*vn(q*9.);}
// ---- light that comes in: windows, open doors, emergency lamps. game/city/windows.js says where they are.
vec3 edge(vec3 a,vec3 b){float x=dot(a,b),y=abs(x),v=(.8543985+(.4965155+.0145206*y)*y)/(3.4175940+(4.1616724+y)*y);return cross(a,b)*(x>0.?v:.5*inversesqrt(max(1.-x*x,1e-7))-v);}
/** How much of what a surface at the origin sees is a rectangle around c, half sizes h, whose face lies across o. */
float seenOf(vec3 c,vec2 o,vec2 h,vec3 n){if(dot(c.xz,o)<=.005)return 0.;vec3 t=vec3(o.y,0,-o.x)*h.x,u=vec3(0,h.y,0),a=normalize(c-t-u),b=normalize(c+t-u),d=normalize(c+t+u),e=normalize(c-t+u),F=edge(a,b)+edge(b,d)+edge(d,e)+edge(e,a);
  float l=length(F),z=dot(F,n)*sign(dot(F,c)+1e-6);return max(0.,(l*l+z)/(l+1.));}
/** What it is like outside an opening: by day, by night, and which way it comes from. */
void outside(vec3 c,vec2 o,out vec4 a,out vec3 da,out vec3 b){float pl,k,f;vec2 u,v;vec3 q=volP(c+vec3(o.x,.2,o.y)*2.3,pl,k);volUV(q,u,v,f);vec2 w=f>.5?v:u;a=textureLod(uVA,w,0.);float g=1./max(a.a,.02);a.rgb=max(a.rgb*g*1.5,vec3(.12,.118,.115));da=textureLod(uWA,w,0.).rgb*g;b=(textureLod(uVB,w,0.).rgb*.7+textureLod(uWB,w,0.).a*lampC(c.x)*.2)*g*lampK();}
/** All of it. S: the walls of the room in square metres; m: a glossy floor mirrors windows by so much. */
vec3 openLight(int id,float S,float H,vec3 n,float on,float ao,float m,vec3 V,inout vec3 em){
  vec3 L=vec3(0);vec3 r=reflect(-V,vec3(0,1,0));
  for(int i=0;i<4;i++){vec4 A=texelFetch(uOpen,ivec2(i*2,id),0),B=texelFetch(uOpen,ivec2(i*2+1,id),0);if(B.w<=0.){if(i<3){i=2;continue;}break;}
    vec3 c=A.xyz-vW;vec2 o=B.xy,h=vec2(A.w,B.z);float d=max(dot(c.xz,o),0.);vec3 R,sky,dir=normalize(c);vec4 a=vec4(0);vec3 da,b;float su=0.;vec4 X=i==3?texelFetch(uOpen,ivec2(8,id),0):vec4(1);
    if(X.w>.5){outside(A.xyz,o,a,da,b);R=a.rgb*dayA()*max(1.+dot(da,dir),.15)+b;sky=a.rgb*dayA()*max(1.+dot(da,vec3(o.x,0,o.y)),.15)+b;su=max(dot(uSunD.xz,o),0.)*uDay;if(su>.02)su*=(shadow1(A.xyz+vec3(o.y,0,-o.x)*h.x*.6)+shadow1(A.xyz-vec3(o.y,0,-o.x)*h.x*.6))*.5;}else R=sky=X.rgb;
    float g=4.*h.x*h.y*B.w;L+=R*B.w*seenOf(c,o,h,n)*mix(ao,1.,.35);
    // what the room itself throws back: more of it near the opening
    L+=(sky+SUNC*.5*su)*vec3(1.,.93,.84)*g/S*(1.6+2.1*exp(-d/H))*ao*(.85+.15*n.y);
    if(m>0.&&dot(r.xz,o)>.01){vec3 p=r*(d/dot(r.xz,o))-c;float e=.05+.05*d;vec2 q=smoothstep(h+e,h-e,abs(vec2(dot(p.xz,vec2(o.y,-o.x)),p.y)));em+=R*B.w*q.x*q.y*m*.45;}}
  vec4 A=texelFetch(uOpen,ivec2(9,id),0);if(A.w>0.&&on<1.){vec4 B=texelFetch(uOpen,ivec2(10,id),0);vec3 C=texelFetch(uOpen,ivec2(11,id),0).rgb*(1.-on);L+=C*(seenOf(A.xyz-vW,B.xy,vec2(A.w,B.z),n)*mix(ao,1.,.5)+4.*A.w*B.z/S*ao);}
  return L;}
void main(){
#ifdef BATCH
  {vec4 q=texelFetch(uFrames,ivec2(vR9>>13,0),0);vP=toThing(q,vW-vec3(q.z,0,q.w));vL=toThing(q,vN);vV=toThing(q,uEye-vW);}
#endif
  if(uTest==5){o=vec4(vC*(.5+.3*vN.y),1./gl_FragCoord.w);return;}
  vec3 n=normalize(vN), ln=normalize(vL), a=abs(ln), V=normalize(uEye-vW), alb=pow(vC,vec3(2.2)), em=vec3(0); int m=vM&31,w9=m-19; if(w9>0||uTest==4)m=0; float ag=vM>=224?0.:float(vM>>5)/6.; vec3 p=vP; if(vH>.01){float u=mod(vW.y,4.);if(u>3.7)p.y+=vH*(u-3.7)/.3;} /* the deep band keeps the size of its pattern */
  vec3 qT,qB=vec3(0,1,0),dl=fwidth(ln),dp=fwidth(p); bool curved=dl.x+dl.y+dl.z>.03*(dp.x+dp.y+dp.z)+.002; vec2 q; if(a.y>.6){q=p.xz;qT=vec3(1,0,0);qB=vec3(0,0,1);}else if(a.x>a.z){q=p.zy;qT=vec3(0,0,1);}else{q=p.xy;qT=vec3(1,0,0);}
  if(a.y<.99&&!curved&&(m==16||max(a.x,a.z)<.985&&a.y<.6)){vec2 t=normalize(vec2(ln.z,-ln.x)+1e-5);float ys=m==16?1.5:1.;q=vec2(dot(p.xz,t),p.y*ys);qT=vec3(t.x,0,t.y);qB=vec3(0,ys,0);} if(m==18){vec2 c=vec2(p.x-platX(platOf(p.x)),p.z);float r=length(c),k=floor(r/1.6)*1.6+.8;q=vec2(atan(c.y,c.x)*k,r);c/=r;qT=vec3(-c.y,0,c.x);qB=vec3(c.x,0,c.y);} vec2 g=m==18?dp.xz:fwidth(q); gw2=g; vec3 wx=dFdx(vW),wy=dFdy(vW); vec2 qx=dFdx(q),qy=dFdy(q); float fw=max(g.x,g.y)*1.2+1e-4, far=clamp(.05/fw,0.,1.), gl=.04;
  if(m==0) alb*=.96+.08*vn(q*7.)*far;
  else if(m==1){vec2 s=vec2(2.74,1.0);alb*=.93+.12*h21(floor(q/s-.5))*clamp(1.5/(fw*6.),0.,1.);alb*=1.-.4*grid(q,s,.012,fw);alb*=.92+.1*vn(q*.6);}
  else if(m==2){vec2 s=vec2(1.2,.6);alb*=.8+.3*h21(floor(q/s-.5))*far+.1*vn(q*.35);alb*=1.-.45*grid(q,s,.012,fw);gl=.1;}
  else if(m==3){vec2 c=floor(q/vec2(.16,1.9)+vec2(0,h11(floor(q.x/.16))*3.));alb*=.78+.35*h21(c);alb*=.9+.2*vn(q*vec2(60.,3.))*far;alb*=1.-.35*grid(q,vec2(.16,50.),.004,fw);gl=.25;}
  else if(m==4) alb*=.82+.36*h21(floor(q*70.))*clamp(.012/fw,0.,1.)+.1*vn(q*2.);
  else if(m==5){alb*=.94+.1*h21(floor(q/.3-.5))*far;alb*=1.-.3*grid(q,vec2(.3),.006,fw);gl=.35;}
  else if(m==6) em=alb*3.4;
  else if(m==7){float l3=vn3(p*9.),l4=far>.05?vn3(p*27.):.5;alb*=.45+1.1*l3*mix(1.,l4*1.7,far);n=normalize(n+(vec3(vn3(p*13.+31.),vn3(p*13.+57.),l3)-.5)*.9*far);}
  else if(m==8){float b=floor(q.x/.045);float t=h11(b+floor(q.y/.4)*17.);vec3 bk=.42+.3*cos(6.28*(t+vec3(0.,.33,.6))+vec3(.4,.2,.0));bk=mix(bk,vec3(.62,.47,.33)*(.45+.95*h11(b*7.7)),.62);float sh=fract(q.y/.4);alb=mix(alb,pow(bk,vec3(1.8)),step(.09,sh)*step(sh,.62+.3*h11(b*3.1)));alb*=1.-.4*grid(q,vec2(.045,9.),.003,fw);if(a.y>.6)alb=pow(vC,vec3(2.2));}
  else if(m==9){float l=step(.35,h21(floor(q*vec2(9.,16.)+vec2(0.,floor(uTime*.6)))));em=alb*(.5+1.3*l*far)*1.1;alb*=.1;}
  else if(m==10){vec2 u=q*1.7+vC.rg*40.;vec3 k1=.5+.4*cos(6.28*(vC.b+vec3(0.,.2,.45))),k2=.5+.45*cos(6.28*(vC.r+vec3(.5,.6,.9)));float d=length(fract(u*.5)-.5)-.28;alb=mix(k1,k2,smoothstep(.01,-.01,d));alb=mix(alb,vec3(.92,.88,.8),step(.5,fract(u.x+u.y*.6))*step(d,0.)*.8);alb*=alb;}
  else if(m==11){alb*=.9+.16*vn(q*vec2(3.,40.))*far;gl=.4;}
  else if(m==12){float w=vn(q*2.+uTime*.5)+vn(q*3.3-uTime*.4);n=normalize(n+vec3(dFdx(w),0.,dFdy(w))*.0+vec3(w-1.,0.,vn(q*2.6+9.+uTime*.3)-.5)*.09);alb*=.8+.4*smoothstep(.9,1.3,w);gl=.8;}
  else if(m==13){alb*=.6+.7*vn(q*14.)*mix(.8,h21(floor(q*40.))+.4,far)+.3*vn(q*.7);}
  else if(m==15){float rw=floor(q.y/.15);vec2 u=vec2(q.x+mod(rw,2.)*.22,q.y),s=vec2(.44,.15);float lod=clamp(.09/fw,0.,1.);alb*=mix(.95,.68+.55*h21(floor(u/s)+3.),lod);alb*=.88+.22*vn(q*.5);vec2 e=abs(fract(u/s)-.5)*s;alb=mix(alb,vec3(.42,.38,.32),smoothstep(.009+fw*.6,.009-fw*.3,min(s.x*.5-e.x,s.y*.5-e.y))*lod*.75);}
  else if(m==16){float rw=floor(q.y/.42);vec2 u=vec2(q.x+mod(rw,2.)*.17,q.y),s=vec2(.34,.42),f=fract(u/s);float lod=clamp(.2/fw,0.,1.);alb*=mix(.92,(.7+.45*h21(floor(u/s)))*(.62+.5*smoothstep(0.,.35,f.y))*(.8+.25*sin(f.x*3.14)),lod);}
  else if(m==17){alb*=.86+.14*vn(q*.45)+.08*vn(q*3.1);alb*=1.-.16*smoothstep(.55,.8,vn(vec2(q.x*2.2,q.y*.22)));}
  else if(m==18){float k=floor(q.y/1.6);vec2 s=vec2(1.3,1.6);float dk=mod(k,7.)<1.?.72:1.;alb*=dk*(.88+.2*h21(vec2(floor(q.x/1.3),k)));vec2 e=abs(fract(q/s)-.5)*s;alb*=1.-.35*smoothstep(.014+fw*.6,.014-fw*.3,min(s.x*.5-e.x,s.y*.5-e.y))*clamp(.05/fw,0.,1.);gl=.16;}
  else if(m==19){float rw=floor(q.y/.3);vec2 u=vec2(q.x/.38+h11(rw)*3.,q.y/.3),f=fract(u)-.5;float lod=clamp(.12/fw,0.,1.);alb*=mix(.9,(.66+.5*h21(floor(u)))*(1.1-1.5*pow(max(abs(f.x),abs(f.y))*1.7,6.)*.4),lod);alb*=.85+.25*vn(q*.3);}
  else if(m==14) em=alb*mix(4.5,3.,uDay);
  alb*=1./(1.+.42*pow(max(alb.r,max(alb.g,alb.b)),2.)); // nothing real is pure white
  if(ag>0.&&a.y<.6){ // an old wall: faded, streaked by what runs down it, dark under each floor, and here and there the plaster is off
    float h=fract(p.y/4.),run=vn(vec2(q.x*1.9,q.y*.17)+7.),pat=vn(q*.19+3.); if(m==17){float k=smoothstep(.0,.03,vn(q*.5+11.)+.22*vn(q*4.)-1.13+.2*ag);if(k>0.){float rw=floor(q.y/.15);vec2 u=vec2(q.x+mod(rw,2.)*.22,q.y),s=vec2(.44,.15),e=abs(fract(u/s)-.5)*s;vec3 bk=vec3(.30,.105,.06)*(.7+.5*h21(floor(u/s)));bk=mix(bk,vec3(.36,.32,.27),step(min(s.x*.5-e.x,s.y*.5-e.y),.008));alb=mix(alb,bk,k*.9);}}
    alb=mix(alb,vec3(dot(alb,vec3(.3,.6,.1)))*vec3(1.05,.98,.86),.22*ag); alb*=1.-ag*(.34*smoothstep(.45,.9,run)*(.4+.6*h)+.24*smoothstep(.45,.8,pat)+.22*smoothstep(.72,.93,h));}
  if(m==1||m==2||m==3||m==5||m==15||m==16||m==18||m==19){ // joints and grain catch the light
float k=clamp(.03/fw-.05,0.,1.);if(k>0.){float e=max(fw*.5,.002),b=max(fw,.006),h=relief(m,q,b);vec2 hq=vec2(relief(m,q+vec2(e,0),b)-h,relief(m,q+vec2(0,e),b)-h)/e*k;
#if defined(NPC)||defined(INST)
vec3 r1=cross(wy,n),r2=cross(n,wx);float dt=dot(wx,r1);vec3 gr=(r1*dot(hq,qx)+r2*dot(hq,qy))*sign(dt)/max(abs(dt),1e-12);
#else
vec3 gr=hq.x*qT+hq.y*qB;
#endif
vec3 bn=normalize(n-(gr-n*dot(gr,n)));if(dot(bn,V)>0.)n=bn;}}
  float pud=0.,wet=0.;if(uAny.x>.003&&vR==0&&ln.y>.6&&m!=7&&m!=12){float k=wet=wetAt(vW,pud);if(k>0.){pud*=step(.985,ln.y);alb*=mix(1.,.3,k)*(1.-.65*pud);gl=mix(gl,max(gl,.6),k);if(pud>0.){vec2 r=rings(vW.xz)*clamp(1.6-distance(vW,uEye)*.12,0.,1.);n=normalize(mix(n,vec3(r.x*.2,1.,r.y*.2),pud));gl=mix(gl,.92,pud);}}}
  else if(uAny.x>.3&&vR==0&&m!=12&&m!=14&&m!=6&&m!=9){float k=wetOn(vW,ln);alb*=1.-.38*k;gl=mix(gl,max(gl,m==7?.55:.35),k);}
  // round things are made of flat pieces, and those are what the shadow map has seen
  vec3 L=vec3(0),spc=vec3(0); vec3 gn=normalize(vN),fn=curved?normalize(cross(wx,wy)):gn; float sun=max(dot(n,uSunD),0.)*smoothstep(0.,.07,dot(gn,uSunD)); float s=sun*uDay>0.?uTest==1?1.:shadow(vW,fn):0.; if(s>0.&&uTest!=1)s*=shadowD(vW,fn*sign(dot(fn,gn)+1e-4));
  bool own=vR!=0&&texelFetch(uOpen,ivec2(0,vR),0).w>=0.; Vol v; vec3 I=vec3(0); float oc=0.; if((!own||m==12)&&uTest!=2){v=vol(vW+gn*1.25);I=irr(v,n);oc=clamp(dot(v.a*dayA()+v.b*lampK(),vec3(.33))*2.5,0.,1.);}
#ifdef INST
  if(w9==3)alb=onDoor(alb,q,fw);
#endif
  if(vR==0){
    vec3 sp=vec3(0),D=sp;if(uTest!=3)D=lamps(vW,n,V,gl,sp); float vs=v.vis*lampK(); L+=I+D*vs; spc+=sp*vs;
  } else {
    vec4 A=texelFetch(uRooms,ivec2(0,vR),0),B=texelFetch(uRooms,ivec2(1,vR),0),C=texelFetch(uRooms,ivec2(2,vR),0); int rid=vR;
#if !defined(NPC)&&!defined(INST)
    // see chainRooms(): each point of a storey's walls takes the light of the room it looks into
    vec3 at=p+ln*.12;if(abs(B.w)>1.5&&!((B.w<0.||fract(B.w)>.1)&&all(greaterThan(at,A.xyz))&&all(lessThan(at,B.xyz)))){int id0=int(abs(B.w)-.5),id=id0,nr=0;float nd=.1;for(int i=0;i<40;i++){vec4 a1=texelFetch(uRooms,ivec2(0,id),0),b1=texelFetch(uRooms,ivec2(1,id),0);if(all(greaterThan(at,a1.xyz))&&all(lessThan(at,b1.xyz))){A=a1;B=vec4(b1.xyz,1.);C=texelFetch(uRooms,ivec2(2,id),0);rid=id;nr=0;break;}
      if(id!=id0){float d9=length(max(max(a1.xyz-at,at-b1.xyz),0.));if(d9<nd){nd=d9;nr=id;}} /* a sample at an edge may lie a hair inside the wall: the nearest room, not the whole storey's light */
      id=int(-b1.w-.5);if(id<=0||id==id0)break;}
      if(nr>0){A=texelFetch(uRooms,ivec2(0,nr),0);B=vec4(texelFetch(uRooms,ivec2(1,nr),0).xyz,1.);C=texelFetch(uRooms,ivec2(2,nr),0);rid=nr;}}
#endif
    vec3 lk9=LAMP9[int(A.w/16.)];A.w=mod(A.w,16.);
#if !defined(NPC)&&!defined(INST)
    if(w9==1||w9==2){vec4 S9=texelFetch(uOpen,ivec2(12,rid),0);alb=w9==1?onWall(alb,S9,q.x,p.y-A.y,B.y-A.y,fw):onCeiling(alb,S9,q,min(min(p.x-A.x,B.x-p.x),min(p.z-A.z,B.z-p.z)),fw);if((int(S9.x+.5)&15)==3&&w9==1)gl=.3;}
#endif
    A.w*=own?C.a:.05+.95*C.a; if(m==6||m==9)em*=C.a;
    if(abs(B.w)>.5){
      vec3 d0=max(p-A.xyz,0.),d1=max(B.xyz-p,0.),k=1.-a; vec3 K=C.rgb*A.w; float dir=0.;
#if defined(NPC)||defined(INST)
      d0=d1=vec3(1.5); dir=.35+.55*max(n.y,0.)+.12*n.x;
#else
      // the ceiling panels, one every three metres or so: light the nearest four for real
      vec2 sz=max(B.xz-A.xz,vec2(.5)),nn=max(floor(sz/lk9.y+.5),1.),ce=sz/nn; vec2 h=(p.xz-A.xz)/ce-.5,i0=floor(h);
      for(int i=0;i<4;i++){vec2 g2=i0+vec2(i&1,i>>1);if(g2.x<0.||g2.y<0.||g2.x>=nn.x||g2.y>=nn.y)continue;vec2 lp=A.xz+(g2+.5)*ce;vec3 dd=vec3(lp.x-p.x,B.y-lk9.x-p.y,lp.y-p.z);float r2=dot(dd,dd)+.12;dd*=inversesqrt(r2);vec2 fd=1.-smoothstep(.65,1.,abs(h-g2));dir+=fd.x*fd.y*1.12*max(dot(ln,dd)*.92+.08,0.)*dd.y*max(dd.y,0.)*ce.x*ce.y*.5/r2;}
      dir=min(dir*lk9.z,2.6);
#endif
      float ao=1.;
      ao*=1.-.45*k.x*exp(-d0.x*2.6);ao*=1.-.45*k.x*exp(-d1.x*2.6);ao*=1.-.45*k.z*exp(-d0.z*2.6);ao*=1.-.45*k.z*exp(-d1.z*2.6);ao*=1.-.5*k.y*exp(-d0.y*2.6);ao*=1.-.25*k.y*exp(-d1.y*3.);
      float ht=clamp(d0.y/max(B.y-A.y,.1),0.,1.); float e=n.y>.5?.8:n.y<-.5?.62:mix(.62,.7,ht)+.08*n.x;
      L+=K*(e*.2*ao+dir*.8*mix(ao,1.,.4));
      if(own){vec3 s3=max(B.xyz-A.xyz,vec3(1.));L+=openLight(rid,2.*(s3.x*s3.y+s3.y*s3.z+s3.z*s3.x),s3.y,n,C.a,ao,n.y>.9?gl*(.25+2.2*pow(1.-max(dot(V,n),0.),3.)):0.,V,em)+vec3(.0080,.0090,.0108)*(.8+.2*n.y)*ao;}
      else L+=v.a*dayA()*max(1.+.667*dot(v.da,n),.12)*.4*ao;
#if !defined(NPC)&&!defined(INST)
      if(n.y>.9&&gl>.09){ vec3 r=reflect(-normalize(vV),ln); float t=max(d1.y-lk9.x,.1)/max(r.y,.05); vec2 h=(p+r*t).xz, sz=B.xz-A.xz, nn=max(floor(sz/lk9.y+.5),1.), ce=sz/nn;
        vec2 f=abs(fract((h-A.xz)/ce)-.5)*ce; float bl=.06+t*.05; float lm=(1.-smoothstep(.35-bl,.35+bl,f.x))*(1.-smoothstep(.35-bl,.35+bl,f.y));
        vec2 inr=step(A.xz,h)*step(h,B.xz); em+=K*lm*inr.x*inr.y*gl*(.2+pow(1.-max(dot(V,n),0.),3.)*2.2);}
#endif
    } else L+=C.rgb*A.w*mix(.9,.4,uDay)*(.6+.4*n.y)+I;
  }
  L+=SUNC*.66*uDay*sun*s; if(s>0.&&gl>.03){float q=mix(16.,260.,gl);spc+=SUNC*uDay*s*sun*pow(max(dot(n,normalize(uSunD+V)),0.),q)*(q+8.)*.02*gl;}
  if(m==7)L+=SUNC*uDay*.12*max(dot(-V,uSunD),0.)*shadow1(vW+uSunD*1.2); // sun through leaves
  vec3 col=alb*L+em+spc;
  if(vR==0||m==12){float f=pow(1.-max(dot(V,n),0.),5.);vec3 r=reflect(-V,n);col+=skyRefl(r)*(gl*(.25+.75*f))*(m==12?1.4:.8)*max(oc,s);if(wet>0.)col+=mirrored(vW,n,V,pud)*wet;}
  col=misted(col,vW);
  o=vec4(min(col,vec3(30.)),1./gl_FragCoord.w);
}`;
// Windows: opaque lit panes far away, real transparent glass up close.
const GVS = GLSL_COMMON + GLSL_RISE + GLSL_STAND + `in vec4 anrm; in vec4 acol;
#ifdef BATCH
in float room;
#endif
out vec3 vW,vN,vP,vL; out vec4 vC;
void main(){
#ifdef BATCH
  vec4 q=FRAME;vW=position;vP=toThing(q,position-vec3(q.z,0,q.w));vL=anrm.xyz;vN=toCity(q,anrm.xyz);vC=acol;
#else
  STAND vP=position;vL=anrm.xyz;vW=(stand*vec4(position,1.)).xyz;vN=mat3(stand)*anrm.xyz;vC=acol;
#endif
#ifdef BATCH
  float up2=UP.x;
#elif defined(RIGID)
  float up2=uCar;
#else
  float up2=risen(vW,0.).y;
#endif
  gl_Position=projectionMatrix*viewMatrix*vec4(vW+vec3(0,up2*uUp,0),1.);}`;
const GFS = GLSL_COMMON + GLSL_AIR + GLSL_VOL + `in vec3 vW,vN,vP,vL; in vec4 vC; out vec4 o;
void main(){ vec3 v=vW-uEye; float d=length(v),t=smoothstep(24.,34.,d); v/=d; vec3 n=normalize(vN),ln=normalize(vL); if(dot(v,n)>0.){n=-n;ln=-ln;}
#ifdef FAR
  if(t<1.)discard;
#else
  if(t>=1.)discard;
#endif
  float f=.05+.95*pow(1.-abs(dot(v,n)),5.); vec3 rd=reflect(v,n),r=skyRefl(rd);
#ifndef FAR
  // what stands before the pane is mirrored faintly, blurred to its light; streaks of wiping catch the light and slide past as one walks
  vec3 th=vec3(n.z,0,-n.x);vec2 g=vec2(dot(vP,vec3(ln.z,0,-ln.x)),vP.y);Vol V=vol(vW+rd*2.2);vec3 near=irr(V,rd)*.16;float hz=step(abs(n.y),.7),sl=g.x+g.y*.55+dot(v,th)*1.3,
    band=(smoothstep(.0,.05,fract(sl*.37))*smoothstep(.20,.13,fract(sl*.37))+.6*smoothstep(.26,.28,fract(sl*.37))*smoothstep(.34,.31,fract(sl*.37)))*hz,wipe=vn(vec2(g.x*2.1+g.y*.7,g.y*.5-g.x*.3))*vn(g*9.);
  float body=.06+.04*band+.02*wipe; vec3 bodyC=near*(1.+.7*band+.4*wipe)+vec3(.012,.02,.022);
#endif
  float y=fract(vW.y/4.); vec3 lit=pow(vC.rgb,vec3(2.2))*mix(.12,1.,smoothstep(-.02,.02,vC.a-1.+uLit))*(.45+.75*smoothstep(.0,.9,y));
  float cur=step(.72,fract(vC.a*13.7))*step(.45,y); lit*=1.-.5*cur;
  vec3 fc=lit*mix(1.7,.75,uDay)+r*(.35+f*1.2)+vec3(.015,.025,.035);
#ifdef FAR
  o=vec4(misted(fc,vW),1./gl_FragCoord.w);
#else
  float al=body+f*.6;o=vec4(misted(mix((r*f*1.5+near*f*2.+bodyC*(.35+body*3.))/al,fc,t),vW),mix(al,1.,t)); // what is seen through it has its own mist already
#endif
}`;
const SVS = GLSL_COMMON + GLSL_RISE + GLSL_STAND + `in vec2 auv; in float em,room; out vec2 vU; out float vE; out vec3 vW; flat out int vR; void main(){STAND vU=auv;vR=int(ROOM+.5);vE=em;vec4 w=stand*vec4(position,1.);vW=w.xyz;
#ifdef BATCH
w.y+=UP.x*uUp;
#elif defined(RIGID)
w.y+=uCar*uUp;
#else
w.y+=risen(vW,0.).y*uUp;
#endif
gl_Position=projectionMatrix*viewMatrix*w;}`;
const SFS = GLSL_COMMON + GLSL_AIR + GLSL_VOL + `uniform sampler2D uT; uniform highp sampler2D uRooms,uOpen; in vec2 vU; in float vE; in vec3 vW; flat in int vR; out vec4 o;
void main(){vec3 c=texture(uT,vU).rgb;Vol v=vol(vW+normalize(uEye-vW)*1.);vec3 l=v.a*dayA()+v.b+v.lm*lampC(vW.x)*.5;l=vE>1.01?vec3(vE*mix(1.5,1.3,uDay)):clamp(l,vec3(mix(.3,.42,uDay)),vec3(1.6));if(vR>0&&vE<1.01)l*=mix(.07+(texelFetch(uOpen,ivec2(1,vR),0).w>0.?.28*uDay:0.),1.,texelFetch(uRooms,ivec2(2,vR),0).a);o=vec4(misted(pow(c,vec3(2.2))*l,vW),1./gl_FragCoord.w);}`;
const PLANET_FS = GLSL_COMMON + `in vec2 vU; out vec4 o; uniform vec3 uL;
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);float z=i.z*57.;return mix(mix(mix(h21(i.xy+z),h21(i.xy+vec2(1,0)+z),f.x),mix(h21(i.xy+vec2(0,1)+z),h21(i.xy+vec2(1,1)+z),f.x),f.y),mix(mix(h21(i.xy+z+57.),h21(i.xy+vec2(1,0)+z+57.),f.x),mix(h21(i.xy+vec2(0,1)+z+57.),h21(i.xy+vec2(1,1)+z+57.),f.x),f.y),f.z);}
float fb(vec3 p){float s=0.,a=.5;for(int i=0;i<8;i++){s+=a*n3(p);p=p*2.03+7.1;a*=.52;}return s;}
void main(){vec2 p=(vU*2.-1.)*1.12;float r=length(p);vec3 at=vec3(.25,.55,1.);
  if(r>1.){float k=exp(-(r-1.)*42.)*smoothstep(1.12,1.04,r);float l=max(dot(normalize(vec3(p,.1)),uL)+.25,0.);o=vec4(at*k*l*1.1,k*.5);return;}
  vec3 n=vec3(p,sqrt(1.-r*r));vec3 s=n*2.1+vec3(3.7,1.3,8.2);float la=fb(s+fb(s*1.7)*.35);float land=smoothstep(.53,.55,la);
  vec3 sea=mix(vec3(.008,.05,.12),vec3(.02,.16,.24),smoothstep(.40,.54,la));vec3 ld=mix(vec3(.10,.15,.05),vec3(.32,.23,.12),smoothstep(.55,.68,la+.2*n3(s*6.)-.1));
  vec3 c=mix(sea,ld,land);vec3 w=n*3.+vec3(1.,5.,2.);w.y*=1.8;float cl=fb(w+vec3(fb(w*1.3+3.),0.,fb(w*.9))*1.3);cl=smoothstep(.52,.74,cl);c=mix(c,vec3(.8),cl*.93);
  float l=max(dot(n,uL),0.);float ra=pow(1.-n.z,2.6);c=c*l*1.55+at*ra*(l*.9+.03)+(1.-land)*(1.-cl)*pow(max(dot(reflect(-uL,n),vec3(0,0,1)),0.),22.)*vec3(.7,.6,.45);
  o=vec4(c,1.);}`;
const QVS = `out vec2 vU; void main(){vU=position.xy*.5+.5;gl_Position=vec4(position.xy,0.,1.);}`;
const DOWN_FS = `precision highp float; uniform sampler2D uT; uniform vec2 uP; uniform float uB; in vec2 vU; out vec4 o;
void main(){vec3 c=vec3(0);for(int i=0;i<4;i++){vec2 d=vec2(i%2,i/2)*2.-1.;vec3 s=min(texture(uT,vU+d*uP).rgb,vec3(12.));if(uB>0.){float l=max(s.r,max(s.g,s.b));s*=smoothstep(1.3*uB,3.*uB,l);}c+=s;}o=vec4(c*.25,1.);}`;
const UP_FS = `precision highp float; uniform sampler2D uT,uA; uniform vec2 uP; in vec2 vU; out vec4 o;
void main(){vec3 c=texture(uT,vU).rgb*4.;for(int i=0;i<4;i++){vec2 d=vec2(i%2,i/2)*2.-1.;c+=texture(uT,vU+d*uP).rgb;c+=texture(uT,vU+(i<2?vec2(d.x,0.):vec2(0.,d.x))*uP*1.5).rgb*2.;}o=vec4(c/16.+texture(uA,vU).rgb,1.);}`;
// ---------- baking the light volume
const BAKE_FS = GLSL_COMMON + GLSL_VOL + GLSL_SUN + GLSL_LAMPS + `
uniform sampler3D uOcc,uEm; uniform float uPass,uPasses; layout(location=0) out vec4 o0; layout(location=1) out vec4 o1; layout(location=2) out vec4 o2; layout(location=3) out vec4 o3;
vec3 occP(vec3 w){float pl=platOf(w.x);return vec3((clamp((w.x-platX(pl))/208.+.5,.002,.998)+pl)/PLN,w.z/208.+.5,(w.y+36.)/223.6);}
vec3 skyL(vec3 d){float c=dot(d,PD);return vec3(.13,.20,.34)*(.55+.45*d.y)+vec3(.34,.72,1.05)*1.5*smoothstep(.62,.88,c);}
void main(){
  ivec2 px=ivec2(gl_FragCoord.xy);const int TW=int(PLN)*104;int l=(px.y/104)*8+px.x/TW;vec2 c=vec2(px.x%TW,px.y%104)+.5;float pl=floor(c.x/104.);vec3 w=vec3((c.x-pl*104.)*2.-104.+platX(pl),float(l)*2.+1.-36.,c.y*2.-104.);
  vec4 pa=texelFetch(uVA,px,0),pb=texelFetch(uWA,px,0),pc=texelFetch(uVB,px,0),pd=texelFetch(uWB,px,0);o0=o1=o2=o3=vec4(0);if(length(vec2(w.x-platX(pl),w.z))>104.){o0=vec4(.2,.26,.36,1.);return;}
  float own=textureLod(uOcc,occP(w),0.).a,val=clamp(1.02-own*own,.02,1.);
  // light straight from the lamps here, and how much of it gets past what is in between
  float su=1e-4,sv=0.;{vec3 q=vec3(w.x-platX(pl)+104.,w.z+104.,w.y+36.)*.25;ivec3 g=ivec3(q);g.x=(g.x+int(pl)*52)*2;for(int j=0;j<2;j++){uvec4 id=texelFetch(uLC,g+ivec3(j,0,0),0);for(int k=0;k<4;k++){int i=int(id[k]);if(i==0)break;vec4 a=texelFetch(uLD,ivec2(0,i),0);vec3 d=a.xyz-w;float r=length(d),x=r/a.w;if(x>=1.)continue;float I=dot(texelFetch(uLD,ivec2(1,i),0).rgb,vec3(.33))*(1.-x*x)*(1.-x*x)/(r*r+1.);d/=r+1e-4;float T=1.;for(float t=1.2;t<r-1.;t+=1.1)T*=1.-textureLod(uOcc,occP(w+d*t),0.).a*.85;su+=I;sv+=I*T;}}}
  vec3 A=vec3(0),B=vec3(0),DA=vec3(0),DB=vec3(0);const int N=14;float tot=uPasses*float(N);
  for(int i=0;i<N;i++){float k=float(i)*uPasses+uPass+.5,z=1.-2.*k/tot,ph=k*2.39996323,sr=sqrt(1.-z*z);vec3 d=vec3(cos(ph)*sr,z,sin(ph)*sr);float T=1.,t=1.5;vec3 a=vec3(0),b=vec3(0);
    for(int j=0;j<22;j++){float st=max(1.15,t*.27);vec3 p=w+d*t,u=occP(p);if(u.z<0.||u.z>1.||u.y<0.||u.y>1.||abs(p.x-platX(pl))>104.)break;float ld=log2(max(st/1.3,1.));vec4 h=textureLod(uOcc,u,ld);b+=T*textureLod(uEm,u,max(ld-1.,0.)).rgb*4.*min(st/2.,1.);
      if(h.a>.02){vec3 al=h.rgb/h.a;vec3 q=p-d*min(st,2.);float f,kk,pp;vec2 u0,u1;volUV(volP(q,pp,kk),u0,u1,f);vec4 va=mix(textureLod(uVA,u0,0.),textureLod(uVA,u1,0.),f),vb=mix(textureLod(uVB,u0,0.),textureLod(uVB,u1,0.),f);float n=1./max(va.a,.05),lm=mix(textureLod(uWB,u0,0.).a,textureLod(uWB,u1,0.).a,f)*n;
        float sn=max(dot(-d,uSunD),0.)*.8+.12;sn*=shadow1(q+uSunD*.6);float o=min(h.a*1.15,1.);a+=T*o*al*(SUNC*sn+va.rgb*n);b+=T*o*al*(vb.rgb*n+lm*lampC(w.x));T*=1.-o;if(T<.03)break;}
      t+=st;}
    a+=T*skyL(d);A+=a;B+=b;DA+=d*dot(a,vec3(.33));DB+=d*dot(b,vec3(.33));}
  A/=float(N);B/=float(N);DA/=float(N);DB/=float(N);float k=1./(uPass+1.);
  // directions are kept unnormalised while adding up passes, then divided by brightness here
  vec3 la=mix(pa.rgb/max(pa.a,.02),A,k),lb=mix(pc.rgb/max(pa.a,.02),B,k);float ma=dot(pa.rgb,vec3(.33))/max(pa.a,.02),mb=dot(pc.rgb,vec3(.33))/max(pa.a,.02);
  vec3 ga=mix(pb.rgb/max(pa.a,.02)*ma/3.,DA,k),gb=mix(pd.rgb/max(pa.a,.02)*mb/3.,DB,k);
  o0=vec4(la,1.)*val;o1=vec4(ga*3./max(dot(la,vec3(.33)),1e-4),sv/su)*val;o2=vec4(lb,1.)*val;o3=vec4(gb*3./max(dot(lb,vec3(.33)),1e-4),sv)*val;
}`;
// ---------- screen: contact shade (alpha) and light caught in the air (colour), at half size
const GLSL_DEPTH = `uniform highp sampler2D uZ; uniform vec3 uNF;
/** Which point of the picture a place falls on; most places asked for lie right between two of them. */
ivec2 px(vec2 u){ivec2 z=textureSize(uT,0);return clamp(ivec2(u*vec2(z)+.01),ivec2(0),z-1);}
/** How far away, from the depth buffer: the picture's own depth has only 11 bits and shows as ripples, so it is good for hands alone. See post.draw for the shares. */
float dz(vec2 u){ivec2 p=px(u);float z=texelFetch(uT,p,0).a,d=texelFetch(uZ,p,0).r;if(z<=0.)return 4000.;if(d<.05||d>=1.)return z;bool far=d>=.5;vec2 r=far?vec2(40.,uNF.z):uNF.xy;return r.x*r.y/(r.y-(far?d*2.-1.:(d-.05)/.45)*(r.y-r.x));}
/** How 1/depth changes from one step e to the next. On a flat surface it is the same all over, so a neighbour that lies on the same slanted wall can be told from one behind it. */
vec2 slope(vec2 u,vec2 e){float c=1./dz(u),l=c-1./dz(u-vec2(e.x,0)),r=1./dz(u+vec2(e.x,0))-c,d=c-1./dz(u-vec2(0,e.y)),t=1./dz(u+vec2(0,e.y))-c;return vec2(abs(l)<abs(r)?l:r,abs(d)<abs(t)?d:t);}
`;
const FX_FS = `#define SHADES ${RICH ? 12 : 6}
#define HAZE ${RICH ? 14 : 6}
` + GLSL_COMMON + GLSL_VOL + GLSL_SUN + `
uniform highp sampler2D uT; uniform vec2 uP,uTan; uniform mat4 uCM; uniform vec3 uCP; in vec2 vU; out vec4 o;
${GLSL_DEPTH}/** The very point seen there: depth and direction of the same point of the picture. */
vec3 seen(vec2 u){return vec3(((vec2(px(u))+.5)/vec2(textureSize(uT,0))*2.-1.)*uTan,-1.)*dz(u);}
void main(){
  float z=dz(vU);vec3 P=seen(vU);float ao=1.;ivec2 ip=ivec2(gl_FragCoord.xy)&3;float bay=float(((ip.x^ip.y)&1)*8+(ip.y&1)*4+(((ip.x^ip.y)>>1)&1)*2+((ip.y>>1)&1))/16.+.03;
  if(z>.8&&z<90.){
    vec2 e=uP*1.5;
    vec3 xa=seen(vU+vec2(e.x,0))-P,xb=P-seen(vU-vec2(e.x,0)),ya=seen(vU+vec2(0,e.y))-P,yb=P-seen(vU-vec2(0,e.y));
    vec3 n=normalize(cross(abs(xa.z)<abs(xb.z)?xa:xb,abs(ya.z)<abs(yb.z)?ya:yb));float s=0.;const int N=SHADES;
    for(int i=0;i<N;i++){float q=(float(i)+bay)/float(N),a=(float(i)*2.4+bay*6.283),R=mix(.06,1.5,q*q);vec2 u=vU+vec2(cos(a),sin(a))*min(R/(z*uTan)*.5,vec2(.22));vec3 v=seen(u)-P;float d=dot(v,v);s+=max(dot(v,n)-.008-z*.0006,0.)/(d+.012)*smoothstep(2.6,.4,d)*mix(.25,1.,q);}
    ao=clamp(1.-s*1.9/float(N),0.,1.);ao=mix(ao*ao*.5+ao*.5,1.,smoothstep(50.,90.,z));}
  vec3 D=mat3(uCM)*vec3((vU*2.-1.)*uTan,-1.);float ln=length(D);D/=ln;float len=min(z*ln,95.);vec3 S=vec3(0);
  if(z>.8&&abs(uCP.x-platX(platOf(uCP.x)))<150.){const int M=HAZE;float cs=dot(D,uSunD),ph=.022+.10*pow(max(cs*.5+.5,0.),7.),ds=len/float(M);
    for(int i=0;i<M;i++){float t=(float(i)+bay)*ds;vec3 w=uCP+D*t;float pl,k,f;vec2 u,v;vec3 q=volP(w,pl,k);if(k<=0.)continue;float r=length(vec2(w.x-platX(pl),w.z));float de=mix(.0055,.0016,uDay)*k*smoothstep(104.,88.,r)*exp(-max(w.y,0.)/45.)*smoothstep(-14.,2.,w.y);if(de<1e-5)continue;volUV(q,u,v,f);
      vec4 a=mix(textureLod(uVA,u,0.),textureLod(uVA,v,0.),f),b=mix(textureLod(uVB,u,0.),textureLod(uVB,v,0.),f);float g=1./max(a.a,.1),lm=mix(textureLod(uWB,u,0.).a,textureLod(uWB,v,0.).a,f)*g;
      vec3 L=a.rgb*g*dayA()*.16+(b.rgb*g*.7+lm*lampC(w.x)*1.6)*lampK();if(uDay>.01)L+=SUNC*uDay*ph*5.*shadow1(w);S+=L*de*ds;}}
  o=vec4(S,ao);}`;
const FXB_FS = `precision highp float; uniform highp sampler2D uT,uX; uniform vec2 uP; in vec2 vU; out vec4 o;
${GLSL_DEPTH}void main(){float c=1./dz(vU),w=0.;vec2 g=slope(vU,uP);vec4 s=vec4(0);for(int y=-2;y<2;y++)for(int x=-2;x<2;x++){vec2 q=vec2(x,y),u=vU+q*uP;float k=1./(.04+abs((1./dz(u)-c-dot(g,q))/c)*18.);s+=textureLod(uX,u,0.)*k;w+=k;}o=s/w;}`;
const EXP_FS = `precision highp float; uniform sampler2D uT,uL,uF; uniform float uK; out vec4 o;
void main(){float s=0.,w=0.,m=0.;for(int y=0;y<9;y++)for(int x=0;x<12;x++){vec2 u=(vec2(x,y)+.5)/vec2(12.,9.);vec3 c=min(textureLod(uT,u,0.).rgb+textureLod(uF,u,0.).rgb,vec3(6.));vec2 q=u-vec2(.5,.45);float k=exp(-dot(q,q)*5.),l=dot(c,vec3(.25,.6,.15));k*=smoothstep(.0008,.01,l)*.97+.03;s+=k*log(l+.004);m+=k*l;w+=k;}
 float e=clamp(.30*pow(mix(exp(s/w),m/w,.6),-.62),.13,3.3),p=texelFetch(uL,ivec2(0),0).r;o=vec4(p>0.?mix(p,e,uK):e);}`;
const OUT_FS = `#define FLAT ${RICH ? 0 : 1} // a phone does without the slopes of walls when it spreads the haze over the picture
precision highp float; uniform highp sampler2D uT,uX; uniform sampler2D uB,uL; uniform vec2 uP; uniform float uTime; in vec2 vU; out vec4 o;
${GLSL_DEPTH}vec3 aces(vec3 x){x*=.92;return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.);}
#if FLAT==1
/** Edges smoothed along themselves, after T. Lottes: a phone would have to write several samples of every point to memory for the real thing. */
vec3 smoothed(vec3 m,float E){vec2 r=1./vec2(textureSize(uT,0));
#define LU(c) (1.-1./(1.+dot(c,vec3(.25,.6,.15))*E*2.))
  float a=LU(texture(uT,vU+vec2(-.5,-.5)*r).rgb),b=LU(texture(uT,vU+vec2(.5,-.5)*r).rgb),c=LU(texture(uT,vU+vec2(-.5,.5)*r).rgb),d=LU(texture(uT,vU+vec2(.5,.5)*r).rgb),l=LU(m),lo=min(l,min(min(a,b),min(c,d))),hi=max(l,max(max(a,b),max(c,d)));
  if(hi-lo<max(.02,hi*.09))return m;vec2 k=vec2(c+d-a-b,a+c-b-d);float q=1./(min(abs(k.x),abs(k.y))+max((a+b+c+d)*.03,.004));k=clamp(k*q,-6.,6.)*r;
  vec3 A=.5*(min(texture(uT,vU-k/6.).rgb,vec3(8.))+min(texture(uT,vU+k/6.).rgb,vec3(8.))),B=A*.5+.25*(min(texture(uT,vU-k*.5).rgb,vec3(8.))+min(texture(uT,vU+k*.5).rgb,vec3(8.)));float e=LU(B);return e<lo||e>hi?A:B;}
#endif
void main(){vec4 t=texture(uT,vU);float c0=1./dz(vU),E=texelFetch(uL,ivec2(0),0).r;vec4 fx=vec4(0);float w=0.;vec2 g=floor(vU/uP-.5),sl=vec2(0);
#if FLAT==0
 sl=slope(vU,uP);
#endif
 for(int i=0;i<4;i++){vec2 u=(g+vec2(i&1,i>>1)+.5)*uP,b=1.-abs(vU/uP-.5-g-vec2(i&1,i>>1));float k=b.x*b.y/(.04+abs((1./dz(u)-c0-dot(sl,(u-vU)/uP))/c0)*20.)+1e-5;fx+=textureLod(uX,u,0.)*k;w+=k;}fx/=w;
 vec3 c=t.rgb;
#if FLAT==1
 c=smoothed(c,E);
#endif
 float ao=mix(fx.a,1.,smoothstep(1.2,3.5,dot(c,vec3(.33))));vec3 al=c/(max(c.r,max(c.g,c.b))+.05);c*=mix(vec3(ao),vec3(1.),(1.-ao)*al*.35);
 c+=fx.rgb;c+=texture(uB,vU).rgb*.13;{float l=dot(c,vec3(.25,.6,.15));c=mix(l*vec3(.78,.98,1.25),c,mix(.35,1.,smoothstep(.0,.03,l)));} /* eyes see hardly any colour in the dark */ c*=E;vec2 q=vU-.5;c*=1.-dot(q,q)*.55;c=pow(aces(c),vec3(1./2.2));
 c+=(fract(sin(dot(gl_FragCoord.xy+uTime,vec2(12.99,78.23)))*43758.5)-.5)/160.;o=vec4(c,1.);}`;
