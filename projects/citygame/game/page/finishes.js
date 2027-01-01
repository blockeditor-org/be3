// What city/finish.js has put on walls, ceilings and doors, for both ways of drawing. A look is what the thirteenth texel of a room in
// uOpen holds: wall and ceiling, a colour, which of eight kinds. Colours are linear, f is how many metres a pixel covers.
const GLSL_FINISH = `
const vec3 LAMP9[5]=vec3[5](${LAMPS9.map(q => `vec3(${q.map(v => v.toFixed(3)).join(',')})`).join(',')});
float ln9(float d,float w,float f){return clamp((w-abs(d))/f+.5,0.,1.)*min(1.,w*2.2/f);}
vec3 paint9(float a){vec3 c=floor(vec3(a/65536.,mod(a/256.,256.),mod(a,256.)))/255.;return c*c*(.9+.1*c);}
/** A wall: u along it, y above the floor, H to the ceiling. */
vec3 onWall(vec3 c,vec4 S,float u,float y,float H,float f){
  int k=int(S.x+.5)&15;float v=S.z;vec3 a=paint9(S.y),t=vec3(.80,.76,.67);float near=clamp(.05/f,0.,1.);
  if(k==1){float h=mod(v,2.)<1.?1.02:1.3,w=mod(v,4.)<2.?.68:.5,x=(fract(u/w)-.5)*w,m=h*.55,dx=abs(x)-w*.36,dy=abs(y-m)-(h*.5-.19),d=max(dx,dy);
    if(y<h+.05){c=a;c*=1.-.10*step(d,0.)*near;float g=dx>dy?(x>0.?-.5:.5):(y>m?1.:-1.);c*=1.-.42*g*ln9(d,.012,f);c*=1.+.5*ln9(y-h-.02,.03,f)-.45*ln9(y-h+.018,.008,f);}
    else{t*=1.05;if(v>3.5){float s=step(.5,fract(u/.24));c=mix(c,a,.13*s*clamp(.12/f,0.,1.));}c*=1.-.3*ln9(y-h-.058,.008,f);}}
  else if(k==2){if(v<3.){vec2 q=vec2(u,y)/.3;q.x+=.5*mod(floor(q.y),2.);vec2 e=abs(fract(q)-.5);float d=e.x+e.y*.75-.17;c=mix(c,a,(.42*smoothstep(f*4.,-f*4.,d)+.12*step(fract(u/.6),.5))*clamp(.09/f,0.,1.));}
    else if(v<6.){float s=fract(u/.16);c=mix(c,a,(.34*step(s,.5)+.25*ln9((s-.75)*.16,.004,f))*clamp(.07/f,0.,1.));}
    else{vec2 q=vec2(u,y)/.42,i=floor(q),e=fract(q)-.5;float r=length(e*vec2(1.,.8)),n=.5+.5*cos(atan(e.y,e.x)*5.+h21(i)*6.);c=mix(c,a,.5*smoothstep(.02,-.02,r-.1-.12*n)*clamp(.08/f,0.,1.));}
    float r=min(H-.45,2.55);c=mix(c,t,ln9(y-r,.022,f));c*=1.-.35*ln9(y-r+.028,.006,f);}
  else if(k==3){float h=v<2.?9.:v<5.?2.1:1.5;if(y<h){bool m=mod(v,2.)>.5;vec2 s=m?vec2(.2,.1):vec2(.15);vec2 q=vec2(u,y)/s;if(m)q.x+=.5*mod(floor(q.y),2.);vec2 e=(.5-abs(fract(q)-.5))*s;float j=max(ln9(e.x,.004,f),ln9(e.y,.004,f));
      c=a*(.93+.14*h21(floor(q)));if(h<9.&&y>h-.1)c=a*.45;c=mix(c,vec3(.62,.6,.55),j*.7);c*=1.+.10*ln9(e.y-.012,.006,f);}else c*=1.-.35*ln9(y-h-.004,.008,f);t=a*.4;}
  else if(k==4){float h=v<4.?9.:1.25;if(y<h+.04){float b=floor(u/.13),x=fract(u/.13)*.13;c=min(a*(1.15+.55*h11(b*7.3+3.))+.03,vec3(.8))*(.88+.24*vn(vec2(u*46.,y*2.3+b*5.)));c*=1.-.6*ln9(min(x,.13-x),.004,f);c*=1.+.5*ln9(y-h-.015,.025,f)-.4*ln9(y-h+.016,.007,f);}else c*=1.-.3*ln9(y-h-.05,.01,f);t=a*.42;}
  else if(k==5){float h=v<4.?1.3:1.05;if(y<h)c=a;c=mix(c,a*.35,ln9(y-h-.02,.016,f));t=a*.45;}
  else if(k==6){vec2 q=vec2(u/1.4,y/1.18),i=floor(q),e=(.5-abs(fract(q)-.5))*vec2(1.4,1.18);c=mix(c,vec3(.40,.385,.36),.72)*(.9+.16*h21(i))*(.9+.2*vn(vec2(u,y)*2.1));c*=1.-.45*ln9(min(e.x,e.y),.006,f);float d=length(e-.24);c*=1.-.6*ln9(d,.018,f);c*=1.-.25*ln9(d-.024,.005,f);t=vec3(.2);}
  else if(k==7){float r=floor(y/.085);vec2 q=vec2(u/.25+.5*mod(r,2.),y/.085),e=(.5-abs(fract(q)-.5))*vec2(.25,.085);if(v>4.&&y<1.25)c=a;c*=.93+.13*h21(floor(q));c*=1.-.24*max(ln9(e.x,.006,f),ln9(e.y,.006,f));c*=1.+.09*ln9(e.y-.014,.006,f);t=v>4.?a*.5:vec3(.3,.28,.25);}
  else if(v>4.){c=mix(c,a,.16);t=v>6.?a*.7:t;}
  if(y<.11){c=t;c*=1.-.4*ln9(y,.012,f);c*=1.+.25*ln9(y-.1,.01,f);}else c*=1.-.3*ln9(y-.115,.007,f);
  if(k<3&&H-y<.09){c=vec3(.80,.77,.70);c*=1.-.4*ln9(H-y-.088,.007,f);c*=1.-.18*ln9(H-y-.045,.008,f);}
  return c;}
/** A ceiling: q along both sides, e to the nearest wall. */
vec3 onCeiling(vec3 c,vec4 S,vec2 q,float e,float f){
  int k=int(S.x+.5)>>4;vec3 a=paint9(S.y);
  if(k==1){vec2 d=(.5-abs(fract(q/.6)-.5))*.6;c*=.94+.08*h21(floor(q/.6));c*=1.-.38*max(ln9(d.x,.008,f),ln9(d.y,.008,f));c*=1.-.12*step(.72,h21(floor(q*70.)))*clamp(.012/f,0.,1.);}
  else if(k==2){float b=floor(q.y/.15),x=fract(q.y/.15)*.15;c=vec3(.40,.25,.14)*(S.z<4.?1.:1.7)*(.78+.4*h11(b*3.7+1.))*(.9+.2*vn(vec2(q.x*2.,q.y*40.)));c*=1.-.5*ln9(min(x,.15-x),.005,f);}
  else if(k==3){vec2 p=(fract(q/.5)-.5)*.5;float r=max(abs(p.x),abs(p.y)),d=length(p);c*=vec3(.93,.90,.83);c*=1.-.3*ln9(r-.245,.006,f);c*=1.-.22*ln9(r-.2,.006,f)*sign(p.y+p.x);c*=1.-.25*ln9(d-.09,.006,f);c*=1.-.2*ln9(abs(p.x*p.y)*4.,.01,f)*step(.1,d)*step(r,.19);}
  else if(k==4){vec2 d=(.5-abs(fract(q/vec2(1.3,2.6))-.5))*vec2(1.3,2.6);c=vec3(.42,.41,.39)*(.88+.2*vn(q*1.7));c*=1.-.35*ln9(min(d.x,d.y),.008,f);}
  else if(k==5){c=mix(c,a,.75*step(e,.3));c=mix(c,vec3(.8,.77,.7),ln9(e-.3,.025,f));c*=1.-.3*ln9(e-.332,.006,f);}
  return c;}
/** A leaf of a door: x from its middle. */
vec3 onDoor(vec3 c,vec2 q,float f){float x=abs(q.x),g=1.,d=99.;for(int i=0;i<2;i++){vec2 m=i==0?vec2(.55,.3):vec2(1.52,.5);vec2 e=vec2(x-.15,abs(q.y-m.x)-m.y);float t=max(e.x,e.y);if(t<d){d=t;g=e.x>e.y?-.4*sign(q.x):sign(q.y-m.x);}}
  c*=.94+.1*vn(vec2(q.x*50.,q.y*2.5));c*=1.-.1*step(d,0.);c*=1.-.5*g*ln9(d,.01,f);return mix(c,vec3(.45,.44,.40),step(abs(q.y-1.02),.075)*step(x,.045));}
`;
