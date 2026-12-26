'use strict';
// From the pause menu: what each part of the picture costs. It begins with next to nothing and puts one layer on after another, at every point the
// screen has, and writes down after which of them the screen no longer gets a new picture every time it could show one.
const LADDER = (() => {
  const L = [], on = {}, add = (name, more, o = {}) => { Object.assign(on, more); L.push({ name, on: { ...on }, ...o }); };
  add('a spinning triangle and changing colours, the game standing still', {}, { draw: 'triangle', still: true });
  add('the same while the game goes on', {}, { draw: 'triangle' });
  add('the shapes of the city in plain colours', { shapes: 1 });
  add('+ stored light and sun', { light: 1 });
  add('+ textures', { textures: 1 });
  add('+ fog, sky and the other platforms', { fog: 1, sky: 1 });
  add('+ windows', { windows: 1 });
  add('+ signs and boards', { signs: 1 });
  add('+ people and small things', { people: 1 });
  add('+ sharp shadows of the sun', { shadow: 1 });
  add('+ moving shadows of people and trains', { moving: 1 });
  add('+ light from all sides instead of one', { directions: 1 });
  add('+ every lamp by itself', { lamps: 1 });
  add('the surfaces of today, straight to the screen', { today: 1 });
  add('the picture of today, with haze, glow and corner shade', {}, { full: true });
  L.push({ ...L[8], name: 'once more: everything up to the people', again: true }); return L;
})();
function startLadder() {
  const V = benchViews(), views = [...PS].reverse().map(p => V.find(v => v[5] === p && / street$/.test(v[0]) && !/second/.test(v[0]))).concat(V.filter(v => v[0] === 'Mast from above'));
  startBench({ views, v: 0, k: -1 /* before the first there is the full picture for a moment: the storeys around are furnished, and the eye gets used to the light */, n: 0, t: 0, runs: [], was: SET.full, q: post.q });
  bench.views = views; SET.full = true; post.q = 1; resize();
}
/** Leaves the settings as they were found. */
function endLadder(l) { SET.full = l.was; post.q = l.q; plainUndress(); }
/** Where the eye is: every layer is seen in the same turn once around. */
function stepLadder(dt) {
  const l = bench.ladder, v = l.views[l.v]; if (!v) return false; dayT = U.uDay.value = 1; l.t += dt; P.x = v[1]; P.y = v[2] + .02; P.z = v[3]; P.vx = P.vy = P.vz = 0; P.yaw = l.t * Math.PI; P.pitch = v[4]; P.in = null;
  camera.position.set(P.x, P.y + 1.62, P.z); camera.rotation.set(P.pitch, P.yaw, 0); return true;
}
/** What a graphics card can do at the very least. */
function drawTriangle() {
  const T = LADDER.t ??= (() => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute([0, .7, 0, -.6, -.4, 0, .6, -.4, 0], 3)); const m = new THREE.Mesh(g, new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, side: THREE.DoubleSide, uniforms: { uA: { value: 0 } }, vertexShader: 'uniform float uA;out vec3 c;void main(){float s=sin(uA),k=cos(uA);c=position+.6;gl_Position=vec4(position.x*k-position.y*s,(position.x*s+position.y*k)*.55,0.,1.);}', fragmentShader: 'in vec3 c;out vec4 o;void main(){o=vec4(c,1.);}' })); m.frustumCulled = false; const s = new THREE.Scene(); s.add(m); return { s, m, c: new THREE.Camera() }; })(), a = performance.now() / 1000;
  T.m.material.uniforms.uA.value = a; renderer.info.reset(); renderer.setRenderTarget(null); renderer.setClearColor(new THREE.Color(.2 + .15 * Math.sin(a), .2 + .15 * Math.sin(a * 1.3), .3), 1); renderer.clear(); renderer.render(T.s, T.c);
}
function layerOn(s) { plainUndress(); if (!s || s.full) return; if (s.draw) { post.plain = drawTriangle; return; } SIMPLE.on = s.on; plainDress(); post.plain = plainDraw; }
function ladderFrame(ms, dt, draw) {
  const l = bench.ladder, s = LADDER[l.k]; if (l.n === 0) { layerOn(s); l.ms = []; l.cpu = []; l.card = []; } if (l.n === 8 && s && !s.draw && !s.full) plainDress(); // what has been furnished in the meantime
  const t = performance.now(); if (s?.still) { post.render(dt); ordered(); mayDraw(); } else draw(); const cpu = performance.now() - t; if (!bench) return; l.n++; if (l.n === 14) { l.since = performance.now(); l.t = 0; }
  if (l.n > 15) { l.ms.push(ms); l.cpu.push(cpu); l.card.push(PACE.lag); } if (l.n < 40 || performance.now() - l.since < 2000) return;
  if (!s) { const px = new Float32Array(4); renderer.setRenderTarget(post.l[0]); bench.gl.readPixels(0, 0, 1, 1, bench.gl.RGBA, bench.gl.FLOAT, px); renderer.setRenderTarget(null); if (px[0] > 0) SIMPLE.E.value = px[0]; }
  else { const v = l.views[l.v], flat = flatOut([v[0], v[1], v[2] + .02, v[3], v[4]], () => post.render(.004), 1000); l.runs.push({ v: l.v, k: l.k, ms: l.ms, cpu: l.cpu, card: l.card, flat, script: flat9, tris: renderer.info.render.triangles, calls: renderer.info.render.calls }); }
  l.n = 0; if (++l.k >= LADDER.length) { l.k = -1; l.v++; } if (l.v >= l.views.length) return finishLadder(); $('#bench p').textContent = `Layer test, view ${l.v + 1} of ${l.views.length}: ${LADDER[l.k]?.name || 'getting ready'}. Keep this tab in front; Close stops it.`;
}
function finishLadder() {
  const l = bench.ladder, gl = bench.gl, dbg = gl.getExtension('WEBGL_debug_renderer_info'), pc = (a, k) => [...a].sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor(a.length * k))], f = (v, n = 1) => Number.isFinite(v) ? v.toFixed(n) : '-', pad = (s, n) => String(s).padStart(n), mean = a => a.reduce((s, v) => s + v, 0) / a.length;
  const all = l.runs.flatMap(r => r.ms), every = [8.33, 11.1, 16.67].find(h => pc(l.runs.filter(r => r.k === 0).flatMap(r => r.ms), .5) < h * 1.12) || 16.67, late = a => a.filter(v => v > every * 1.3).length / a.length * 100, rows = LADDER.map((s, k) => { const R = l.runs.filter(r => r.k === k), ms = R.flatMap(r => r.ms); return { s, k, R, fps: 1000 / mean(ms), low: 1000 / pc(ms, .99), late: late(ms), cpu: pc(R.flatMap(r => r.cpu), .5), card: pc(R.flatMap(r => r.card), .5), flat: mean(R.map(r => r.flat)), most: Math.max(...R.map(r => r.flat)), tris: Math.max(...R.map(r => r.tris)) }; });
  const L = ['Lantern and Mast, layer test', 'Build    ' + BUILD, 'GPU      ' + (dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)), 'Browser  ' + navigator.userAgent, `Screen   ${innerWidth}x${innerHeight} at ${f(devicePixelRatio, 2)}, drawn at ${gl.drawingBufferWidth}x${gl.drawingBufferHeight}, a new picture every ${f(every)} ms`, ''], game9 = rows[1].late, bad = rows.find(r => !r.s.again && r.k > 1 && r.late > game9 + 5), room = rows.find(r => !r.s.again && r.k > 1 && r.most > every * .8);
  L.push(`With nothing but the triangle to draw, the game itself makes ${f(game9)} % of the pictures late.`, bad ? `More than that by 5 % or more, first with: ${bad.s.name}` : 'No layer makes many more late than that.', room ? `Drawing takes more than four fifths of the time there is, in the worst view, first with: ${room.s.name}` : 'Drawing always leaves a fifth of the time to spare.', '', `   fps  1% low  late  script   card    flat out: mean  worst  more   Mtri   layer`);
  let was = null; for (const r of rows) { L.push([pad(f(r.fps, 0), 6), pad(f(r.low, 0), 7), pad(f(r.late, 0) + '%', 6), pad(f(r.cpu), 7), pad(f(r.card), 6), pad(f(r.flat), 14), pad(f(r.most), 6), pad(was === null || r.s.again ? '' : (r.flat >= was ? '+' : '') + f(r.flat - was), 6), pad(f(r.tris / 1e6, 2), 6)].join(' ') + '   ' + r.s.name); if (!r.s.again) was = r.flat; }
  L.push('', 'By view, ms flat out (and pictures that came late):', ...l.views.map((v, i) => `  ${i + 1} = ${v[0]}`)); for (const r of rows) L.push('  ' + r.R.map(q => pad(f(q.flat), 6) + pad(`(${f(late(q.ms), 0)}%)`, 6)).join(' ') + '   ' + r.s.name); showReport(L);
}
