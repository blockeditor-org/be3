// Glass windows for a desktop's compositor, from glassui's optics (github.com/pfgithub/glassui).
// A window is a slab cut into pieces: opaque plates that carry content, clear strips and frosted
// tiles. It is drawn over a copy of everything beneath it, which its rays land on.
struct Globals {
  view:vec4f,     // width, height (CSS pixels), focal length, windows
  material:vec4f, // refractive index, tint, dispersion, the wallpaper's depth
  target_:vec4f,  // samples, width, height (device pixels), the wallpaper's aspect
  look:vec4f,     // theme (LIGHT, DARK, OLED, PAPER), the wallpaper's brightness, -, how strongly polished edges mirror the lamps
  eye:vec4f,      // where it is, and how far its picture is shifted sideways
  right:vec4f,    // its axes; the desktop's aspect
  up:vec4f,       // whether it has left its place in front of the screen
  ahead:vec4f,
  backing:vec4f,  // the colour of a plate's back
};
struct Pane {rect:vec4f,depth:vec4f,print:vec4f};  // centre and half size; z, half depth, first piece, pieces; the print's part of its texture
struct Piece {rect:vec4f,corners:vec4f,look:vec4f}; // centre and half size; TL TR BL BR; bevel, kind, hover, one pixel
const LIGHT=0.0;const DARK=1.0;const OLED=2.0;const PAPER=3.0;
const PLATE=0.0;const CLEAR=1.0;const FROST=2.0;const ACTIVE=3.0;const RED=4.0;const PANEL=5.0;const FAINT=6.0;
@group(0) @binding(0) var<uniform> G:Globals;
@group(0) @binding(1) var<storage,read> panes:array<Pane>;
@group(0) @binding(2) var<storage,read> pieces:array<Piece>;
@group(0) @binding(3) var wallTex:texture_2d<f32>;
@group(0) @binding(4) var smooth_:sampler;
@group(1) @binding(0) var backTex:texture_2d<f32>;
@group(1) @binding(1) var printTex:texture_2d<f32>;

fn linear(c:vec3f)->vec3f {return pow(max(c,vec3f(0.0)),vec3f(2.2));}
fn encoded(c:vec3f)->vec4f {return vec4f(pow(clamp(c,vec3f(0.0),vec3f(1.0)),vec3f(0.4545)),1.0);}
fn profile(p:vec2f,b:vec2f,c:vec4f)->f32 {
  let r=select(select(c.z,c.w,p.x>=0.0),select(c.x,c.y,p.x>=0.0),p.y>=0.0);
  let q=abs(p)-b+vec2f(r);
  return length(max(q,vec2f(0.0)))+min(max(q.x,q.y),0.0)-r;
}
fn solid(p:vec3f,b:vec3f,c:vec4f,bevel:f32)->f32 {
  let s=vec2f(profile(p.xy,b.xy,c)+bevel,abs(p.z)-b.z+bevel);
  return length(max(s,vec2f(0.0)))+min(max(s.x,s.y),0.0)-bevel;
}
fn solidNormal(p:vec3f,b:vec3f,c:vec4f,bevel:f32)->vec3f {
  let r=select(select(c.z,c.w,p.x>=0.0),select(c.x,c.y,p.x>=0.0),p.y>=0.0);
  let q=abs(p.xy)-b.xy+vec2f(r);
  var side=max(q,vec2f(0.0))*sign(p.xy);
  if(dot(side,side)>1e-8){side=normalize(side);}
  else{side=select(vec2f(0.0,sign(p.y)),vec2f(sign(p.x),0.0),q.x>q.y);}
  let s=vec2f(length(max(q,vec2f(0.0)))+min(max(q.x,q.y),0.0)-r+bevel,abs(p.z)-b.z+bevel);
  var w=max(s,vec2f(0.0));
  if(dot(w,w)>1e-8){w=normalize(w);}else{w=select(vec2f(0.0,1.0),vec2f(1.0,0.0),s.x>s.y);}
  return normalize(vec3f(side*w.x,sign(p.z)*w.y)+vec3f(0.0,0.0,1e-9));
}
fn pieceHit(ro:vec3f,rd:vec3f,pane:u32,j:u32)->vec4f {
  let P=pieces[j];let D=panes[pane].depth;
  let b=vec3f(P.rect.zw,D.y);let bevel=P.look.x;
  let p=ro-vec3f(P.rect.xy,D.x);
  let inv=1.0/select(rd,vec3f(1e-5),abs(rd)<vec3f(1e-5));
  let a=(-b-p)*inv;let c=(b-p)*inv;
  let lo=min(a,c);let hi=max(a,c);
  let h1=max(lo.x,max(lo.y,lo.z));let h2=min(hi.x,min(hi.y,hi.z));
  if(max(h1,0.001)>h2){return vec4f(1e5,0.0,0.0,0.0);}
  // Flat faces are met exactly; only bevels and rounded corners are marched.
  let inside=h1<0.001;
  if(!inside||solid(p,b,P.corners,bevel)< -0.00012){
    let t=select(h1,h2,inside);let at=p+rd*t;
    if(abs(abs(at.z)-b.z)<0.00003&&profile(at.xy,b.xy,P.corners)< -bevel-0.00012){return vec4f(t,0.0,0.0,sign(at.z));}
  }
  var t=max(h1,0.001);
  for(var i=0;i<40;i++){
    let v=p+rd*t;let d=abs(solid(v,b,P.corners,bevel));
    if(d<0.00012){return vec4f(t,solidNormal(v,b,P.corners,bevel));}
    t+=max(d,0.00009);
    if(t>h2+0.001){break;}
  }
  return vec4f(1e5,0.0,0.0,0.0);
}
fn within(p:vec2f,j:u32)->f32 {let P=pieces[j];return profile(p-P.rect.xy,P.rect.zw,P.corners);}
struct Hit {at:vec4f,piece:u32};
fn windowHit(ro:vec3f,rd:vec3f,pane:u32)->Hit {
  let first=u32(panes[pane].depth.z);
  var best=Hit(vec4f(1e5,0.0,0.0,0.0),first);
  for(var j=first;j<first+u32(panes[pane].depth.w);j++){
    let h=pieceHit(ro,rd,pane,j);
    var nearer=h.x<best.at.x-1e-4;
    // A selected tab overlaps the plate it belongs to: where both faces are met, the one whose edge
    // is further away, so no seam shows between them.
    if(!nearer&&h.x<best.at.x+1e-4&&h.x<1e4){let p=(ro+rd*h.x).xy;nearer=within(p,j)<within(p,best.piece);}
    if(nearer){best=Hit(h,j);}
  }
  return best;
}
fn printAt(p:vec2f,pane:u32)->vec4f {
  let r=panes[pane].rect;
  let uv=vec2f(0.5)+(p-r.xy)*vec2f(0.5,-0.5)/r.zw;
  return textureSampleLevel(printTex,smooth_,clamp(uv,vec2f(0.0),vec2f(1.0))*panes[pane].print.xy,0.0);
}
fn ink(c:vec4f)->vec3f {return linear(c.rgb/max(c.a,1e-5));}
fn printed(p:vec3f,n:vec3f,pane:u32,j:u32)->vec4f {
  if(n.z>0.9999&&pieces[j].look.y==PLATE&&within(p.xy,j)< -pieces[j].look.x){return vec4f(G.backing.rgb,-1.0);}
  // Print lies only on the flat of the front, and ends where the edge starts to curve.
  if(n.z> -0.9999||within(p.xy,j)> -pieces[j].look.x){return vec4f(0.0);}
  if(pieces[j].look.y==PLATE){return vec4f(ink(printAt(p.xy,pane)),-1.0);}
  return printAt(p.xy,pane);
}
// The wallpaper hangs on a plane behind the windows, sized to fill the screen from the front.
fn wallUV(uv:vec2f)->vec2f {
  let a=G.right.w;
  return (uv-0.5)*vec2f(min(1.0,a/G.target_.w),min(1.0,G.target_.w/a))+0.5;
}
fn wall(uv:vec2f,lod:f32)->vec3f {return linear(textureSampleLevel(wallTex,smooth_,clamp(wallUV(uv),vec2f(0.001),vec2f(0.999)),lod).rgb)*G.look.y;}
fn onWall(p:vec3f)->vec2f {let st=p.xy/G.material.w*G.view.z;return wallUV(vec2f(st.x/G.right.w+0.5,0.5-st.y));}
// A point as the eye sees it: across, up and away.
fn seenFrom(p:vec3f)->vec3f {let d=p-G.eye.xyz;return vec3f(dot(d,G.right.xyz),dot(d,G.up.xyz),dot(d,G.ahead.xyz));}
fn screenUV(q:vec3f)->vec2f {let st=q.xy/q.z*G.view.z-vec2f(G.eye.w,0.0);return vec2f(st.x*G.view.y/G.view.x+0.5,0.5-st.y);}
// The glass's own blue, which an OLED theme goes without: there its light is the same, but grey.
fn cool(c:vec3f)->vec3f {return select(c,vec3f(dot(c,vec3f(0.2126,0.7152,0.0722))),G.look.x==OLED);}
// What a polished edge mirrors: the wallpaper's colours, far out of focus, and two lamps overhead, the right one fainter.
fn lamps(r:vec3f)->vec3f {
  let around=linear(textureSampleLevel(wallTex,smooth_,vec2f(0.5+r.x*0.35,0.42-r.y*0.35),6.0).rgb)*G.look.y;
  let across=smoothstep(-0.62,-0.57,r.x)*(1.0-smoothstep(0.02,0.07,r.x))+0.6*smoothstep(0.17,0.22,r.x)*(1.0-smoothstep(0.50,0.55,r.x));
  let lamp=smoothstep(0.34,0.40,r.y)*(1.0-smoothstep(0.84,0.98,r.y))*across*step(r.z,0.3);
  return mix(vec3f(dot(around,vec3f(0.333))),around,select(0.75,0.0,G.look.x==OLED))*(0.55+0.6*smoothstep(-0.5,0.7,r.y))+vec3f(1.9,1.85,1.78)*lamp;
}
fn softLight(rd:vec3f)->vec3f {
  let env=wall(vec2f(0.5+atan2(rd.x,abs(rd.z)+0.001)*0.30,0.46-rd.y*0.45),3.0);
  let sky=smoothstep(-0.25,0.65,rd.y);
  let strip=pow(max(dot(rd,normalize(vec3f(-0.5,0.75,-0.35))),0.0),14.0);
  return env*0.52+cool(vec3f(0.16,0.22,0.28)*(0.4+sky*0.8)+vec3f(0.72,0.78,0.83)*strip);
}
// Past the wallpaper's own edges it goes on mirrored and ever more blurred, and far out it gives way
// to the room's light.
fn wallAt(p:vec3f,sharp:f32,rd:vec3f)->vec3f {
  let uv=onWall(p);let past=max(abs(uv.x-0.5),abs(uv.y-0.5))-0.5;
  let lod=max(sharp,sqrt(clamp(past*4.0,0.0,1.0))*6.0);
  let c=linear(textureSampleLevel(wallTex,smooth_,uv,lod).rgb)*G.look.y;
  let far=smoothstep(1.6,6.0,length(p.xy)/G.material.w);
  if(far<=0.0){return c;}
  return mix(c,softLight(rd),far);
}
// Where a ray lands: the nearest window drawn before this one that it meets, else the wallpaper,
// read from the wallpaper itself (`bare`) where the copy shows a window in front of it, else nothing.
struct Beneath {t:f32,bare:bool,none:bool};
fn beneath(ro:vec3f,rd:vec3f,pane:u32)->Beneath {
  let dz=select(min(rd.z,-1e-4),max(rd.z,1e-4),rd.z>=0.0);
  let far=(G.material.w-ro.z)/dz;let walled=rd.z>0.001&&far>0.0;let p=ro+rd*far;
  var hidden=false;
  for(var k=i32(pane)-1;k>=0;k--){
    let r=panes[k].rect;let D=panes[k].depth;
    let t=(D.x-sign(dz)*D.y-ro.z)/dz;
    if(t>0.0&&all(abs(ro.xy+rd.xy*t-r.xy)<r.zw)){return Beneath(t,false,false);}
    if(walled){
      let along=(D.x-D.y-G.eye.z)/(p.z-G.eye.z);
      hidden=hidden||(along>0.0&&along<1.0&&all(abs(mix(G.eye.xy,p.xy,along)-r.xy)<r.zw));
    }
  }
  return Beneath(far,hidden,!walled);
}
fn landed(p:vec3f,lod:f32,b:Beneath,rd:vec3f)->vec3f {
  let q=seenFrom(p);let uv=screenUV(q);
  if(b.bare||q.z<0.05||any(abs(uv-vec2f(0.5))>vec2f(0.5))){
    // The picture so far doesn't hold it.
    if(p.z>G.material.w-0.01){return wallAt(p,lod,rd);}
    return softLight(rd);
  }
  return linear(textureSampleLevel(backTex,smooth_,clamp(uv,vec2f(0.001),vec2f(0.999)),lod).rgb);
}
fn beyond(ro:vec3f,rd:vec3f,pane:u32)->vec3f {
  let b=beneath(ro,rd,pane);
  if(b.none){return softLight(rd);}
  return landed(ro+rd*b.t,0.0,b,rd);
}
fn beyondClear(ro:vec3f,rd:vec3f,orig:vec3f,pane:u32)->vec3f {
  let b=beneath(ro,rd,pane);
  if(b.none){return softLight(rd);}
  let p=ro+rd*b.t;let q=seenFrom(p);
  if(q.z<0.05){return landed(p,0.0,b,rd);}
  let limit=vec2f(0.65)/G.view.y;
  let bent=(q.xy/q.z-seenFrom(G.eye.xyz+orig).xy/dot(orig,G.ahead.xyz))*G.view.z;
  let d=clamp(bent*0.012*G.material.z,-limit,limit)*q.z/G.view.z;
  let shift=G.right.xyz*d.x+G.up.xyz*d.y;
  return vec3f(landed(p-shift,0.0,b,rd).x,landed(p,0.0,b,rd).y,landed(p+shift,0.0,b,rd).z);
}
// Frost scatters the light, so each of its samples is a ray of its own that may meet another window than
// the rest do: one choice for them all would leave the edge of a window behind the frost sharp. They also start
// apart, so that a window the glass lies right on is blurred too. A window's edge is as soft to a sample as the
// samples are apart, or each would draw a faint edge of its own.
fn covers(p:vec2f,k:i32,soft:f32)->f32 {
  let r=panes[k].rect;let d=abs(p-r.xy)-r.zw;return 1.0-smoothstep(-soft,soft,max(d.x,d.y));
}
fn offAt(i:i32,spread:f32)->vec3f {
  let r=sqrt((f32(i)+0.5)/12.0)*spread*1.1;let a=f32(i)*2.39996323;return vec3f(cos(a),sin(a),0.0)*r;
}
// What all the samples meet, where no window's edge is within their reach: one of the windows, or the
// wallpaper with (-1) or without (-2) a window in front of it in the picture so far. Else -3.
fn meets(ro:vec3f,rd:vec3f,pane:u32,spread:f32)->i32 {
  if(rd.z<=0.05){return -3;}
  for(var k=i32(pane)-1;k>=0;k--){
    let D=panes[k].depth;let t=(D.x-D.y-ro.z)/rd.z;if(t<=0.0){return -3;}
    let q=abs((ro+rd*t).xy-panes[k].rect.xy)-panes[k].rect.zw;let d=max(q.x,q.y);let reach=spread*(1.0+0.35*t)*1.6;
    if(abs(d)<reach){return -3;}
    if(d<0.0){return k;}
  }
  let t=(G.material.w-ro.z)/rd.z;if(t<=0.0){return -3;}
  let p=ro+rd*t;let reach=spread*(1.0+0.35*t)*1.6;var met=-2;
  for(var k=i32(pane)-1;k>=0;k--){
    let D=panes[k].depth;let along=(D.x-D.y-G.eye.z)/(p.z-G.eye.z);if(along<=0.0||along>=1.0){continue;}
    let q=abs(mix(G.eye.xy,p.xy,along)-panes[k].rect.xy)-panes[k].rect.zw;let d=max(q.x,q.y);
    if(abs(d)<reach){return -3;}
    if(d<0.0){met=-1;}
  }
  return met;
}
fn beyondFrost(ro:vec3f,rd:vec3f,pane:u32,spread:f32)->vec3f {
  let all=meets(ro,rd,pane,spread);
  if(all> -3){
    var z=G.material.w;if(all>=0){z=panes[all].depth.x-panes[all].depth.y;}
    let t=(z-ro.z)/rd.z;let p=ro+rd*t;let radius=spread*(1.0+0.35*t);let lod=lodOf(p,radius);var sum=vec3f(0.0);
    for(var i=0;i<12;i++){
      let at=p+offAt(i,spread)*(1.0+0.35*t);
      if(all== -1){sum+=wallAt(at,lod,rd);}else{sum+=frosted(at,lod,rd);}
    }
    return sum/12.0;
  }
  let ahead=rd.z>0.001;var sum=vec3f(0.0);
  for(var i=0;i<12;i++){
    let off=offAt(i,spread);let start=ro+off*1.0;let way=rd+off*0.35;
    var left=1.0;
    for(var k=i32(pane)-1;k>=0&&left>0.01;k--){
      let D=panes[k].depth;let t=(D.x-sign(way.z)*D.y-start.z)/way.z;
      if(t<=0.0){continue;}
      let radius=spread*(1.0+0.35*t);let p=start+way*t;let c=covers(p.xy,k,radius*0.35);
      if(c>0.0){sum+=left*c*frosted(p,lodOf(p,radius),way);left*=1.0-c;}
    }
    if(left<=0.01){continue;}
    let t=(G.material.w-start.z)/way.z;
    if(!ahead||t<=0.0){sum+=left*softLight(way);continue;}
    let p=start+way*t;let radius=spread*(1.0+0.35*t);
    // How much of the wallpaper there the picture so far shows a window in front of.
    var hidden=0.0;
    for(var k=i32(pane)-1;k>=0;k--){
      let D=panes[k].depth;let along=(D.x-D.y-G.eye.z)/(p.z-G.eye.z);
      if(along>0.0&&along<1.0){hidden=max(hidden,covers(mix(G.eye.xy,p.xy,along),k,radius*0.35));}
    }
    var c=vec3f(0.0);
    if(hidden<1.0){c+=(1.0-hidden)*frosted(p,lodOf(p,radius),way);}
    if(hidden>0.0){c+=hidden*wallAt(p,lodOf(p,radius),way);}
    sum+=left*c;
  }
  return sum/12.0;
}
fn lodOf(p:vec3f,radius:f32)->f32 {
  let shown=radius/max(seenFrom(p).z,0.05)*G.view.z;
  return clamp(log2(max(shown*G.target_.z*0.45,1.0)),0.0,f32(textureNumLevels(backTex))-1.0);
}
// What the picture so far shows at a point; past its edges, the wallpaper goes on and a window's edge repeats.
fn frosted(p:vec3f,lod:f32,rd:vec3f)->vec3f {
  let q=seenFrom(p);let uv=screenUV(q);let over=any(abs(uv-vec2f(0.5))>vec2f(0.5));
  if(q.z<0.05){return softLight(rd);}
  if(over&&p.z>G.material.w-0.01){return wallAt(p,lod,rd);}
  return linear(textureSampleLevel(backTex,smooth_,clamp(uv,vec2f(0.001),vec2f(0.999)),lod).rgb);
}
fn fresnel(c:f32,ior:f32)->f32 {let x=(1.0-ior)/(1.0+ior);return x*x+(1.0-x*x)*pow(1.0-clamp(c,0.0,1.0),5.0);}
// What light a face adds of its own, which is what tells it from a plain page behind it. An OLED
// theme's faces add none, so over black they are black and only their edges catch the light.
fn glow(kind:f32,hover:f32)->vec3f {
  let dark=G.look.x>=DARK;let oled=G.look.x==OLED;var v=vec3f(0.0);
  if(kind==FROST||kind==PANEL){v=vec3f(0.011,0.016,0.026);}
  if(kind==FAINT){v=vec3f(0.004,0.006,0.010);}
  if(oled){v=vec3f(0.0);}
  if(kind==ACTIVE){v=select(vec3f(0.030,0.052,0.110),vec3f(0.032),oled);}
  if(kind==RED){v=vec3f(0.14,0.012,0.016);}
  if(!dark){v=select(vec3f(0.0),vec3f(0.10),kind==ACTIVE);}
  if(hover>0.5){v+=select(vec3f(0.06),cool(vec3f(0.022,0.030,0.045)),dark);if(kind==RED){v=vec3f(0.40,0.03,0.035);}}
  return v;
}
// Stains what is behind: its hue is kept, and made stronger, while its brightness is held to where
// print on the face can be read. Nothing is laid over it, so colour comes through and black stays black.
fn stain(c:vec3f,kind:f32)->vec3f {
  let light=dot(c,vec3f(0.2126,0.7152,0.0722));
  if(G.look.x>=DARK){
    let most=select(select(0.105,0.085,kind==PANEL),0.075,kind<=CLEAR||kind==ACTIVE);
    let held=most*(1.0-exp(-light*1.15/most));
    return max(vec3f(held)+(c-vec3f(light))*(held/max(light,1e-4))*1.45,vec3f(0.0));
  }
  if(kind<=CLEAR){return c;}
  let least=select(select(0.40,0.44,kind==PANEL),0.58,kind==ACTIVE);
  let held=least+(0.90-least)*pow(clamp(light,0.0,1.0),0.7);
  return clamp(vec3f(held)+(c-vec3f(light))*min(1.9,0.55*held/max(light,0.02)),vec3f(0.0),vec3f(1.0));
}
struct Traced {color:vec3f,hit:bool};
fn trace(dir:vec3f,pane:u32)->Traced {
  let ior=G.material.x;let tint=G.material.y;
  var ro=G.eye.xyz;var rd=dir;var sum=vec3f(0.0);var left=vec3f(1.0);var spread=0.0;var through=-1.0;
  for(var layer=0;layer<4;layer++){
    let h=windowHit(ro,rd,pane);
    if(h.at.x>9e4){if(layer==0){return Traced(vec3f(0.0),false);}break;}
    let n=h.at.yzw;let kind=pieces[h.piece].look.y;let red=kind==RED;
    let p=ro+rd*h.at.x;
    // Content keeps its own colours: nothing is reflected over it.
    let face=printed(p,n,pane,h.piece);
    if(face.a<0.0){return Traced(sum+left*face.rgb,true);}
    let fr=fresnel(-dot(rd,n),ior);let edge=clamp(1.0-abs(n.z),0.0,1.0);
    // Seen straight on, an OLED face reflects nothing, or black would turn grey.
    let shine=select(1.0,smoothstep(0.02,0.35,edge),G.look.x==OLED);
    let edgeColor=select(cool(vec3f(0.15,0.57,1.0)),vec3f(0.98,0.18,0.22),red);
    sum+=left*fr*shine*beyond(p+n*0.003,reflect(rd,n),pane)*mix(vec3f(1.0),edgeColor,clamp(pow(edge,0.6)*0.65*tint,0.0,0.95));
    // A polished edge: bright where it faces a lamp, so the light slides along it as the window moves.
    if(layer==0&&G.look.w>0.0&&edge>0.001){
      let polished=smoothstep(0.0,0.12,edge)*G.look.w;
      sum+=left*polished*lamps(reflect(rd,n))*select(vec3f(1.05),vec3f(1.10,0.50,0.50),red);left*=1.0-0.55*polished;
    }
    left*=1.0-fr;
    sum+=left*ink(face)*face.a;left*=1.0-face.a;
    if(max(left.r,max(left.g,left.b))<0.0005){return Traced(sum,true);}
    {
      sum+=left*glow(kind,pieces[h.piece].look.z);through=max(through,kind);
      if(red){left*=vec3f(1.0,0.45,0.48);}
    }
    rd=normalize(refract(rd,n,1.0/ior));ro=p+rd*0.00055;
    var escaped=false;
    for(var i=0;i<4;i++){
      let ex=pieceHit(ro,rd,pane,h.piece);
      if(ex.x>9e4){break;}
      let e=ro+rd*ex.x;
      left*=exp(-cool(vec3f(0.70,0.19,0.035))*tint*(ex.x+1.35*(edge+clamp(1.0-abs(ex.w),0.0,1.0))));
      if(ex.w< -0.9999&&within(e.xy,h.piece)< -pieces[h.piece].look.x){
        // The print on the front, seen from inside the glass.
        if(kind==PLATE){return Traced(sum+left*G.backing.rgb,true);}
        let back=printAt(e.xy,pane);sum+=left*ink(back)*back.a;left*=1.0-back.a;
      }
      let out=refract(rd,-ex.yzw,ior);
      if(dot(out,out)>1e-5){
        let back=fresnel(dot(rd,ex.yzw),ior);
        sum+=left*back*select(1.0,smoothstep(0.02,0.35,1.0-abs(ex.w)),G.look.x==OLED)*beyond(e+ex.yzw*0.003,reflect(rd,-ex.yzw),pane);left*=1.0-back;
        rd=normalize(out);ro=e+rd*0.00065;
        if(kind>=FROST&&abs(ex.w)>0.85&&rd.z*ex.w>0.0){spread=max(spread,select(0.085,0.16,kind==PANEL));}
        escaped=true;break;
      }
      rd=normalize(reflect(rd,-ex.yzw));ro=e+rd*0.00065;
    }
    if(!escaped){return Traced(sum+left*softLight(rd)*cool(vec3f(0.57,0.78,0.95)),true);}
  }
  if(spread>0.0){return Traced(sum+left*stain(beyondFrost(ro,rd,pane,spread),through),true);}
  return Traced(sum+left*stain(beyondClear(ro,rd,dir,pane),through),true);
}
// Whether one ray will do: flat glass, or opaque print, clear of any edge the pixel could show.
fn plain(rd:vec3f,pane:u32)->bool {
  let h=windowHit(G.eye.xyz,rd,pane);
  if(h.at.x>9e4||abs(h.at.w)<0.9999){return false;}
  let D=panes[pane].depth;let look=pieces[h.piece].look;
  let pixel=h.at.x/(G.view.z*G.target_.z*max(abs(rd.z),0.1));
  let edge=within((G.eye.xyz+rd*h.at.x).xy,h.piece);
  if(look.y==PLATE){return edge< -look.x-look.w-pixel*1.45;}
  let s=length(rd.xy)/G.material.x;
  return edge< -look.x*2.0-2.0*D.y*s/sqrt(1.0-s*s)-pixel*1.5;
}

struct Vertex {@builtin(position) at:vec4f,@location(0) @interpolate(flat) pane:u32};
fn cover(v:u32,pane:u32,z:f32)->Vertex {
  let xy=array<vec2f,3>(vec2f(-1.0,-1.0),vec2f(3.0,-1.0),vec2f(-1.0,3.0));
  return Vertex(vec4f(xy[v],z,1.0),pane);
}
@vertex fn overVertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Vertex {return cover(v,i,0.0);}
@vertex fn glassVertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Vertex {return cover(v,i,0.5);}
// The way through a point of the picture, in device pixels.
fn ray(at:vec2f)->vec3f {
  let uv=at/G.target_.yz;let st=vec2f((uv.x-0.5)*G.view.x/G.view.y+G.eye.w,0.5-uv.y);
  return normalize(G.right.xyz*st.x+G.up.xyz*st.y+G.ahead.xyz*G.view.z);
}
// The flat inside of a plate, on whichever side faces the eye. The instance is window * 1024 + piece.
@vertex fn plateVertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Vertex {
  let P=pieces[i%1024u];let D=panes[i/1024u].depth;
  let z=select(D.x+D.y,D.x-D.y,G.eye.z<D.x);
  let to=vec3f(P.rect.xy,z)-G.eye.xyz;let slant=max(abs(normalize(to).z),0.1);
  let inset=P.look.x+max(2.5*P.look.w,3.0*length(to)/(G.view.z*G.target_.z*slant));
  let low=P.rect.xy-P.rect.zw+vec2f(inset,inset+max(P.corners.z,P.corners.w));
  let high=max(P.rect.xy+P.rect.zw-vec2f(inset,inset+max(P.corners.x,P.corners.y)),low);
  let q=seenFrom(vec3f(select(low.x,high.x,(v&1u)==1u),select(low.y,high.y,v>1u),z));
  return Vertex(vec4f((q.x*G.view.z-G.eye.w*q.z)*2.0*G.view.y/G.view.x,q.y*G.view.z*2.0,0.0,q.z),i/1024u);
}
@fragment fn wallFragment(in:Vertex)->@location(0) vec4f {
  if(G.look.x==PAPER){return vec4f(1.0);}
  let rd=ray(in.at.xy);let t=(G.material.w-G.eye.z)/max(rd.z,1e-3);
  let p=G.eye.xyz+rd*t;
  if(rd.z<=0.001||t<0.0){return encoded(softLight(rd));}
  // How much of the photo a pixel covers, from how the way to it turns.
  let size=vec2f(textureDimensions(wallTex));let at=onWall(p)*size;
  let next=ray(in.at.xy+vec2f(1.0));let beside=onWall(G.eye.xyz+next*(G.material.w-G.eye.z)/max(next.z,1e-3))*size;
  let step=abs(beside-at);
  return encoded(wallAt(p,G.up.w*max(log2(max(max(step.x,step.y),1e-3))-0.5,0.0),rd));
}
// On e-ink nothing is glass: each piece is a white block drawn in black outline, in the panel's 16
// greys, and none of it depends on what is behind.
@fragment fn paperFragment(in:Vertex)->@location(0) vec4f {
  var sum=vec3f(0.0);var met=false;
  let under=textureLoad(backTex,vec2i(0),0).rgb*0.0;
  for(var s=0u;s<4u;s++){
    let j=vec2f(f32(s&1u),f32(s>>1u))*0.5-vec2f(0.25);
    let rd=ray(in.at.xy+j);
    let h=windowHit(G.eye.xyz,rd,in.pane);
    if(h.at.x>9e4){continue;}
    met=true;
    let p=G.eye.xyz+rd*h.at.x;let D=panes[in.pane].depth;let look=pieces[h.piece].look;let line=look.w;
    var c=vec3f(1.0);
    if(h.at.w< -0.5){
      if(look.z>0.5){c=vec3f(14.0/15.0);}
      let ink=printAt(p.xy,in.pane);
      c=c*(1.0-ink.a)+ink.rgb;
      if(within(p.xy,h.piece)> -line){c=vec3f(0.0);}
    }else if(h.at.w>0.5){
      if(within(p.xy,h.piece)> -line){c=vec3f(0.0);}
    }else{c=select(vec3f(0.8),vec3f(0.0),p.z>D.x+D.y-line*4.0||p.z<D.x-D.y+line);}
    sum+=vec3f(dot(c,vec3f(0.2126,0.7152,0.0722)));
  }
  // A pixel partly off the window is part of its outline.
  if(!met){discard;}
  var order=array<f32,16>(0.0,8.0,2.0,10.0,12.0,4.0,14.0,6.0,3.0,11.0,1.0,9.0,15.0,7.0,13.0,5.0);
  let at=vec2u(in.at.xy)%vec2u(4u);
  let grey=sum/4.0;
  return vec4f(floor(grey*15.0+vec3f((order[at.y*4u+at.x]+0.5)/16.0))/15.0+under,1.0);
}
// The inside of a plate, as the compositor draws an app's texture: no ray goes through it.
@fragment fn plateFragment(in:Vertex)->@location(0) vec4f {
  let D=panes[in.pane].depth;
  if(G.eye.z>D.x){return encoded(G.backing.rgb);}
  // Away from the front its pixels are not the screen's, so it takes more than one.
  let count=select(1u,4u,G.up.w>0.5);var sum=vec3f(0.0);
  for(var s=0u;s<count;s++){
    let j=select(vec2f(0.0),vec2f(f32(s&1u),f32(s>>1u))*0.5-vec2f(0.25),count>1u);
    let rd=ray(in.at.xy+j);
    sum+=ink(printAt((G.eye.xyz+rd*(D.x-D.y-G.eye.z)/rd.z).xy,in.pane));
  }
  return encoded(sum/f32(count));
}
@fragment fn glassFragment(in:Vertex)->@location(0) vec4f {
  let under=linear(textureLoad(backTex,vec2i(in.at.xy),0).rgb);
  var count=u32(G.target_.x);
  if(plain(ray(in.at.xy),in.pane)){count=1u;}
  var sum=vec3f(0.0);var low=vec3f(9.0);var high=vec3f(-9.0);var taken=0.0;
  for(var s=0u;s<count;s++){
    var j=vec2f(fract(f32(s)*0.754877666+0.5),fract(f32(s)*0.569840296+0.5))-vec2f(0.5);
    if(count==1u){j=vec2f(0.0);}
    let one=trace(ray(in.at.xy+j),in.pane);
    let seen=select(under,one.color,one.hit);
    sum+=seen;taken+=1.0;
    // Three samples that agree speak for the rest.
    let shown=encoded(seen).rgb;low=min(low,shown);high=max(high,shown);
    if(s==2u&&all(high-low<vec3f(0.035))){break;}
  }
  return encoded(sum/taken);
}
@fragment fn showFragment(in:Vertex)->@location(0) vec4f {
  // The second eye's picture goes beside the first's.
  return vec4f(textureLoad(backTex,vec2i(in.at.xy)%vec2i(textureDimensions(backTex)),0).rgb,1.0);
}
@fragment fn shrinkFragment(in:Vertex)->@location(0) vec4f {
  let px=1.0/vec2f(textureDimensions(backTex));let at=in.at.xy*2.0*px;
  return (textureSampleLevel(backTex,smooth_,at-px,0.0)+textureSampleLevel(backTex,smooth_,at+px,0.0)
    +textureSampleLevel(backTex,smooth_,at+px*vec2f(1.0,-1.0),0.0)+textureSampleLevel(backTex,smooth_,at+px*vec2f(-1.0,1.0),0.0))*0.25;
}
