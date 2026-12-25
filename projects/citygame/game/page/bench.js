'use strict';
// From the pause menu: a 40 second tour of the heaviest views, measured and written up as text that can be copied out.
const LOAD = { t0: performance.now(), last: performance.now(), steps: [] }; const lap = n => { const t = performance.now(); LOAD.steps.push([n, t - LOAD.last]); LOAD.last = t; };
let bench = null;
function benchViews() {
  const V = [], busy = (p, u) => { let best = null; for (const n of NAV[p]) if (!n.up && !n.st && n.e.length > 2) { const s = B.filter(b => b.p === p && Math.hypot(b.x - n.x, b.z - n.z) < 34).length + n.e.length * .2 - (u && Math.hypot(u.x - n.x, u.z - n.z) < 45 ? 99 : 0); if (!best || s > best[0]) best = [s, n]; } return best[1]; };
  for (const p of PS) { const a = busy(p), b = busy(p, a), nm = PLAT[p].name; for (const n of [a, b]) V.push([nm + (n === a ? ' street' : ' second street'), n.x, n.y, n.z, .06, p]);
    const D = UPS.filter(u => u.p === p && u.dp && u.dp.length).sort((q, r) => r.area - q.area), hi = [...D].sort((q, r) => r.h - q.h)[0]; for (const u of [D[0], hi]) { const d = u.dp[0]; V.push([nm + ' ' + u.name, d[0], u.h, d[1], -.1, p]); }
    const t = B.filter(q => q.p === p && !q.poly).sort((q, r) => q.hi - r.hi).pop(); V.push([nm + ' inside ' + t.name, ...(([x, z]) => [x, (t.g + 2) * FH, z])(toW(t.F, 0, -3.2)), 0, p]); V.push([nm + ' from above', PLAT[p].cx - PLAT[p].s * 60, 120, 70, -.55, p]); }
  return V;
}
function startBench() {
  if (bench) return stopBench(); if (insp.on) toggleInspect(false); 
  const gl = renderer.getContext(), ext = gl.getExtension('EXT_disjoint_timer_query_webgl2');
  bench = { gl, ext, views: benchViews(), i: 0, t: 0, runs: [], q: [], gone: 0, home: [P.x, P.y, P.z, P.yaw, P.pitch], day: dayT, clk, res: post.q, steps: new Map(), n: 0, late: [], cur: null, start: performance.now(), wait: 0 };
  resize(); clk = 16.2 * HOUR; unlock(); $('#bench').hidden = false; $('#bench pre').hidden = $('#bcopy').hidden = true; $('#bench p').textContent = 'Measuring. Keep this tab in front; press Escape to stop.';
}
function stopBench() { if (!bench) return; [P.x, P.y, P.z, P.yaw, P.pitch] = bench.home; P.vx = P.vy = P.vz = 0; dayT = bench.day; clk = bench.clk; bench = null; resize(); $('#bench').hidden = true; }
/** Moves the camera; returns true while the tour runs. One turn per view, the first half second is kept apart because rooms are still being built. */
function stepBench(dt) {
  const b = bench, n = b.views.length, ecl = b.i >= n; if (b.i >= n + 4) return false; const v = b.views[ecl ? [0, 2, n / 2, n / 2 + 2][b.i - n] : b.i];
  if (b.t === 0) { PACE.rest = 0; dayT = ecl ? 0 : 1; U.uDay.value = dayT; b.runs.push(b.cur = { name: v[0] + (ecl ? ', eclipse' : ''), ms: [], cpu: [], gpu: [], hitch: 0, tri: 0, calls: 0 }); }
  b.t += dt; P.x = v[1]; P.y = v[2] + .02; P.z = v[3]; P.vx = P.vy = P.vz = 0; P.yaw = b.t / 2.5 * Math.PI * 2; P.pitch = v[4]; P.in = null; for (const q of B) if (q.p === v[5] && v[0].includes(' inside ') && v[0].endsWith(q.name)) P.in = q;
  camera.position.set(P.x, P.y + 1.62, P.z); camera.rotation.set(P.pitch, P.yaw, 0); if (b.t > 2.5) { b.i++; b.t = 0; } return true;
}
/** Wraps one frame. ms is the time since the previous one, as the display saw it. */
function benchFrame(ms, dt, draw) {
  const b = bench, { gl, ext } = b; if (document.hidden) { stopBench(); return; }
  let q = null; if (ext && b.q.length < 8) { q = gl.createQuery(); gl.beginQuery(ext.TIME_ELAPSED_EXT, q); } const c = b.cur, t = performance.now(), w = b.was; if (w && ms > 45 && b.i < b.views.length + 4) { const heap = performance.memory?.usedJSHeapSize || 0; b.late.push([ms, w[0], (game.built || 0) - w[1], (game.drawn9 || 0) - w[2], (w[3] - heap) / 1048576, c?.name, b.t]); } const was = [0, game.built || 0, game.drawn9 || 0, performance.memory?.usedJSHeapSize || 0]; draw(); const cpu = performance.now() - t; b.n++; was[0] = cpu; b.was = was; b.brisk = (b.brisk || 0) + (game.brisk ? 1 : 0); if (q) { gl.endQuery(ext.TIME_ELAPSED_EXT); b.q.push([q, b.cur, b.t > .5]); }
  if (c && c === b.cur) { if (b.t > .5) { c.ms.push(ms); c.cpu.push(cpu); c.tri = Math.max(c.tri, renderer.info.render.triangles); c.calls = Math.max(c.calls, renderer.info.render.calls); } else c.hitch = Math.max(c.hitch, cpu); }
  if (ext) { const bad = gl.getParameter(ext.GPU_DISJOINT_EXT); while (b.q.length && gl.getQueryParameter(b.q[0][0], gl.QUERY_RESULT_AVAILABLE)) { const [o, r, ok] = b.q.shift(), g = gl.getQueryParameter(o, gl.QUERY_RESULT) / 1e6; gl.deleteQuery(o); if (ok && r && !bad && g > 0) r.gpu.push(g); } }
  if (b.i >= b.views.length + 4 && (!b.q.length || b.wait++ > 60)) finishBench();
}
/** Draws a view again and again with nothing waiting for the display: what the machine could do if the screen were faster. */
function flatOut(v) { const gl = bench.gl, px = new Uint8Array(4); P.x = v[1]; P.y = v[2]; P.z = v[3]; camera.position.set(P.x, P.y + 1.62, P.z); let n = 0; const go = () => { camera.rotation.set(v[4], n * .5, 0); camera.updateMatrixWorld(); dyn.stale = true; post.render(.004); n++; }; const sync = () => { renderer.setRenderTarget(null); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); }; go(); sync(); n = 0; const t = performance.now(); while (n < 40 && performance.now() - t < 1500) { go(); if (n % 4 === 3) sync(); } sync(); return (performance.now() - t) / n; }
function finishBench() {
  const b = bench, gl = b.gl, dbg = gl.getExtension('WEBGL_debug_renderer_info'), pc = (a, k) => a.length ? [...a].sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor(a.length * k))] : NaN, f = (v, n = 1) => Number.isFinite(v) ? v.toFixed(n) : '-', pad = (s, n) => String(s).padStart(n);
  const steps = [...b.steps].sort((x, y) => y[1] - x[1]); b.steps = null; const test9 = k => { U.uTest.value = k; const r = flatOut(heavy); U.uTest.value = 0; return r; }; const heavy = b.views.find(v => v[0] === 'Mast street'), with9 = (k, v, fn) => { const o = post[k]; post[k] = v; if (k === 'q') resize(); const r = fn(); post[k] = o; if (k === 'q') resize(); return r; }, parts = [['all of it', flatOut(heavy)], ['at half the sharpness', with9('q', .5, () => flatOut(heavy))], ['without haze, glow and shade', with9('raw', true, () => flatOut(heavy))], ['without the city', with9('bare', true, () => flatOut(heavy))], ['without the sun\'s shadows', test9(1)], ['without light thrown back', test9(2)], ['without lamps', test9(3)], ['without patterns', test9(4)], ['in plain colours', test9(5)], ['without either', with9('raw', true, () => with9('bare', true, () => flatOut(heavy)))]];
  const flat = b.views.filter(v => / street$/.test(v[0]) || / above$/.test(v[0])).map(v => [v[0], flatOut(v)]), all = b.runs.flatMap(r => r.ms), gpu = b.runs.flatMap(r => r.gpu), cpu = b.runs.flatMap(r => r.cpu), L = [];
  L.push('Lantern and Mast, performance report', 'GPU      ' + (dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)), 'Browser  ' + navigator.userAgent, `Screen   ${innerWidth}x${innerHeight} at ${f(devicePixelRatio, 2)}, drawn at ${gl.drawingBufferWidth}x${gl.drawingBufferHeight} (quality ${f(b.res, 2)}${post.q !== b.res ? ' to ' + f(post.q, 2) : ''})`, `CPU      ${navigator.hardwareConcurrency || '?'} threads${performance.memory ? ', JS heap ' + (performance.memory.usedJSHeapSize / 1048576 | 0) + ' MB' : ''}`, `Loading  ${f((LOAD.last - LOAD.t0) / 1000)} s: ` + LOAD.steps.map(([n, t]) => n + ' ' + f(t / 1000)).join(', '), `Light    ${game.giPasses || 0} bounces in ${f((game.giT || 0) / 1000)} s`, '');
  L.push(`Whole tour: ${f(1000 / (all.reduce((s, v) => s + v, 0) / all.length), 0)} fps average, 1% low ${f(1000 / pc(all, .99), 0)} fps, frames over 16.7 ms: ${all.filter(v => v > 17.5).length} of ${all.length}`, `GPU ms     median ${f(pc(gpu, .5))}, 99% ${f(pc(gpu, .99))}${b.ext ? '' : ' (this browser has no GPU timer)'}`, `Script ms  median ${f(pc(cpu, .5))}, 99% ${f(pc(cpu, .99))}`, '', 'ms per frame       median    99%    GPU  GPU99  script  first   Mtri  draws  view');
  for (const r of b.runs) L.push(' '.repeat(17) + [pad(f(pc(r.ms, .5)), 8), pad(f(pc(r.ms, .99)), 6), pad(f(pc(r.gpu, .5)), 6), pad(f(pc(r.gpu, .99)), 6), pad(f(pc(r.cpu, .5)), 7), pad(f(r.hitch, 0), 6), pad(f(r.tri / 1e6), 6), pad(r.calls, 6)].join(' ') + '  ' + r.name);
  L.push('', 'Flat out, not waiting for the screen:'); for (const [n, ms] of flat) L.push(`  ${pad(f(ms), 6)} ms = ${pad(f(1000 / ms, 0), 4)} fps  ${n}`);
  L.push('', 'What a picture of Mast street is made of:'); for (const [n, ms] of parts) L.push(`  ${pad(f(ms), 6)} ms  ${n}`);
  L.push('', `Script, in ms for each of ${b.n} pictures (people and storeys by turns in ${b.brisk} of them):`); for (const [k, v] of steps) if (v / b.n > .05) L.push(`  ${pad(f(v / b.n, 2), 6)} ms  ${k}`);
  L.push('', `Later than 45 ms: ${b.late.length} pictures. The worst, and what went on in the one before:`); for (const [ms, cpu, built, drawn, freed, name, t] of b.late.sort((x, y) => y[0] - x[0]).slice(0, 14)) L.push(`  ${pad(f(ms, 0), 4)} ms: script ${f(cpu, 0)}, ${built} storeys, ${f(drawn / 1e6, 1)} M points of screens, ${freed > 2 ? f(freed, 0) + ' MB cleared, ' : ''}${f(t)} s into ${name}`);
  game.report = L.join('\n'); stopBench(); $('#bench').hidden = false; $('#bench p').textContent = 'Done. Copy this and send it over.'; $('#bench pre').textContent = game.report; $('#bench pre').hidden = $('#bcopy').hidden = false; $('#bcopy').textContent = 'Copy report';
}
async function copyReport() { const ok = await copyText(game.report); if (!ok) getSelection().selectAllChildren($('#bench pre')); $('#bcopy').textContent = ok ? 'Copied' : 'Selected: press Ctrl+C'; }
