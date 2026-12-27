// The steam that lies on the water of the Kettle, stands over what the great kettle pours, and fills the steam room: a few dozen
// soft wisps that turn towards the eye, drift and dissolve. One draw, no textures, and nothing to work out but the time; a picture
// drawn plainly has half as many. They are thin near the eye, so that they never cover the
// picture, and gone before they reach the low ceiling of the steam room (vT).
const STEAM9 = { mesh: null };
function steamMesh() {
  const g = new THREE.InstancedBufferGeometry(), q = rng(8800), A = [], B9 = [], put = (u, y, v, w, h, k, far) => { const [x, z] = toW(HEAT9.site.F, u, v); A.push(x, y, z, q()); B9.push(w, h, k, far); }, [a, b, c, d] = HEAT9.water;
  for (let i = 0; i < 44; i++) { if (i % 11 === 10) { put(lerp(a, c, .5) + q() - .5, HEAT9.level, HEAT9.pour + (q() - .5) * .8, .9 + q() * .5, 1.5 + q() * .7, .75, 1); continue; } if (i % 11 === 5 || i % 11 === 1) { put(5.6 + q() * .75, 4.45, -15.4 + q() * 1, 1.1, .75 + q() * .4, .36, 1); continue; } put(lerp(a + .3, c - .3, q()), HEAT9.level, lerp(b + .3, d - .3, q()), 1.3 + q() * 1.1, .55 + q() * .55, .42 + q() * .2, 0); }
  g.setAttribute('position', new THREE.Float32BufferAttribute([-1, 0, 0, 1, 0, 0, 1, 1, 0, -1, 1, 0], 3)); g.setIndex([0, 1, 2, 0, 2, 3]); g.setAttribute('at9', new THREE.InstancedBufferAttribute(new Float32Array(A), 4)); g.setAttribute('of9', new THREE.InstancedBufferAttribute(new Float32Array(B9), 4)); g.instanceCount = 44;
  const m = STEAM9.mesh = new THREE.Mesh(g, new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, transparent: true, depthWrite: false, side: THREE.DoubleSide, uniforms: { uTime: U.uTime, uDay: U.uDay }, blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor,
    vertexShader: `uniform float uTime; in vec4 at9,of9; out vec3 vU; out float vA; out float vT; flat out float vD;
void main(){ float k=fract(uTime*mix(.045,.16,of9.w)+at9.w),s=at9.w*40.; vec3 p=at9.xyz; p.x+=sin(uTime*.13+s)*.35*(1.-of9.w*.7); p.z+=cos(uTime*.11+s*1.7)*.35*(1.-of9.w*.7); p.y+=.02+k*of9.y*.55;
 vec3 e=cameraPosition-p; float d=length(e); vec3 r=normalize(vec3(e.z,0.,-e.x)+1e-4),u=normalize(mix(vec3(0,1,0),cross(e/d,r),.75)); if(u.y<0.)u=-u; float g=.7+.6*k;
 vU=vec3(position.x,position.y*2.-1.,s+uTime*.09); vA=of9.z*sin(k*3.1416)*smoothstep(.7,2.6,d)*smoothstep(34.,22.,d); p+=r*position.x*of9.x*g*.5+u*position.y*of9.y*g; vD=at9.y>4.2?.42:1.; /* it is dim in there */ vT=at9.y>4.2?(6.42-p.y)*1.3:1.; gl_Position=projectionMatrix*viewMatrix*vec4(p,1.); }`,
    fragmentShader: `uniform float uDay; in vec3 vU; in float vA,vT; flat in float vD; out vec4 o;
void main(){ vec2 q=vU.xy; float r=1.-dot(q,q); if(r<=0.)discard; float n=.5+.5*sin(q.x*3.1+vU.z*3.+sin(q.y*2.7+vU.z))*sin(q.y*3.7-vU.z*2.+q.x*1.3); o=vec4(mix(vec3(.78,.62,.44),vec3(.86,.8,.72),uDay)*vD,vA*r*r*(.35+.65*n)*smoothstep(0.,1.,vT)); }` }));
  m.frustumCulled = false; m.renderOrder = 6; m.visible = false; scene.add(m); return m;
}
/** Every picture: is any of it to be seen? */
function steamStep(cx, cy, cz) { if (!HEAT9.pool) return; const on = cy > 3.4 && cy < 16 && Math.hypot(cx - HEAT9.pool[0], cz - HEAT9.pool[2]) < 24, m = STEAM9.mesh || on && steamMesh(); if (!m) return; m.visible = on; if (on) m.geometry.instanceCount = SET.fine ? 44 : 22; }
