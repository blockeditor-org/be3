// When something goes wrong while playing: what failed, what led up to it, and a report of it to send. A step of a frame that fails is
// left out for that frame, and everything after it still happens, the drawing above all.
const TROUBLE = { errors: new Map(), log: [], asked: 0, drawn: 0, still: 0, gap: 0, at: 0, drawnAt: 0, lost: 0, seen: '', shown: false, touch: null, was: [0, 0, 0, -1e9] };
/** One line in the diary of the last few minutes. */
function jot(what) { const T = TROUBLE; T.log.push([performance.now(), what]); if (T.log.length > 60) T.log.shift(); }
/** Remembers a failure: the first time in full, then only how often. */
function failed(step, e) {
  const T = TROUBLE, stack = String(e?.stack || e?.message || e), key = step + '|' + stack.split('\n').slice(0, 3).join('|'); let q = T.errors.get(key);
  if (!q) { if (T.errors.size > 20) return; T.errors.set(key, q = { step, stack: stack.replace(/https?:\S*\/(?=\w+\/[\w-]+\.js)/g, '').slice(0, 900), what: String(e?.message || e).slice(0, 200), n: 0, first: performance.now(), clk, where: whereabouts() }); jot('FAILED in ' + step + ': ' + q.what); console.error('citygame: ' + step + ' failed', e); T.shown = false; }
  q.n++; q.last = performance.now();
}
/** Runs one step of a frame; whether it went through. */
function attempt(step, fn) { const t = bench ? performance.now() : 0; try { fn(); return true; } catch (e) { failed(step, e); return false; } finally { if (t) took(step, performance.now() - t); } }
/** For the performance test: how long a part of a picture took. */
function took(step, ms) { const b = bench; if (!b?.steps) return; b.steps.set(step, (b.steps.get(step) || 0) + ms); if (ms > 4) b.long?.push([ms, step]); }
const n2 = v => Number.isFinite(v) ? +v.toFixed(2) : String(v);
function whereabouts() { try { return `${[P.x, P.y, P.z].map(n2).join(' ')}, looking ${n2(P.yaw)} ${n2(P.pitch)}${P.train ? ', in train ' + P.train.k : ''}${lift.riding ? ', in the lift of ' + lift.b?.name + ' at ' + n2(lift.y) : ''}${P.sit ? ', seated' : ''}${P.in ? ', in ' + P.in.name : P.house ? ', in a house' : ''}${P.hull ? ', out on the hull' : ''}${bench ? ', performance test' : ''}`; } catch (e) { return 'unknown: ' + e.message; } }
/** Once for every picture the browser asks for, before anything else. */
function watchFrame(t, dt) {
  const T = TROUBLE; T.asked++; if (T.at && t - T.at > 400 && !paused) { T.gap = Math.max(T.gap, t - T.at); if (started) jot(`no frame for ${Math.round(t - T.at)} ms`); } T.at = t; if (!dt) T.still++; if (!paused && !(t - T.was[3] < 1e4)) T.was = [P.x, P.y, P.z, t];
  const now = `${paused ? 'paused' : 'playing'}${P.train ? ', in a train' : ''}${lift.riding ? ', in a lift' : ''}${P.sit ? ', seated' : ''}${P.in ? ', in ' + P.in.name : ''}${bench ? ', performance test' : ''}`; if (started && now !== T.seen) { T.seen = now; jot(now); }
  if (!T.shown && T.errors.size && started && !paused) { T.shown = true; $('#oops').hidden = false; }
}
/** What the middle of the picture looks like now, as nine colours; "nothing" is told apart from a dark room by the exposure. */
function lookAt9() { const g = renderer.getContext(), w = g.drawingBufferWidth, h = g.drawingBufferHeight, d = new Uint8Array(4), L = []; g.bindFramebuffer(g.FRAMEBUFFER, null); for (const y of [.25, .5, .75]) for (const x of [.25, .5, .75]) { g.readPixels(w * x | 0, h * y | 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, d); L.push([...d.slice(0, 3)].map(v => v.toString(16).padStart(2, '0')).join('')); } return L.join(' '); }
function exposure() { const d = new Uint16Array(4); renderer.readRenderTargetPixels(post.l[0], 0, 0, 1, 1, d); return [...d].map(v => n2(THREE.DataUtils.fromHalfFloat(v))).join(' '); }
/** Everything that could help to find out what happened. Also plays one frame, to see whether that still works and what it draws. */
function troubleReport() {
  const T = TROUBLE, now = performance.now(), behind9 = paceText(now) /* before anything here waits for the card */, g = renderer.getContext(), L = [], ago = t => (Math.max(0, now - t) / 1000).toFixed(1).padStart(7) + ' s ago', get = (name, fn) => { try { L.push(name.padEnd(10) + fn()); } catch (e) { L.push(name.padEnd(10) + 'failed: ' + e.message); } }, dbg = g.getExtension('WEBGL_debug_renderer_info');
  L.push('Lantern and Mast, problem report'); get('HDR', hdrText); get('Build', () => BUILD); get('Browser', () => navigator.userAgent); get('GPU', () => g.getParameter(dbg ? dbg.UNMASKED_RENDERER_WEBGL : g.RENDERER)); get('Screen', () => `${innerWidth}x${innerHeight} at ${n2(devicePixelRatio)}, drawn at ${g.drawingBufferWidth}x${g.drawingBufferHeight}, quality ${n2(post.q)}`);
  get('Where', whereabouts); get('Clock', () => `${clockText()} (${n2(clk)}), played for ${n2(game.time)} s, page open for ${n2(now / 1000)} s`); get('Frames', () => `${T.asked} asked for, ${T.drawn} drawn, ${T.still} without time passing, longest wait ${Math.round(T.gap)} ms, last drawn ${ago(T.drawnAt).trim()}`);
  get('Pace', () => behind9); get('Input', () => T.touch ? `${ago(T.touch[0]).trim()}: ${T.touch[5]} ${T.touch[1]} at ${T.touch[2]},${T.touch[3]} on ${T.touch[4]}, ${Object.keys(ptr).length} fingers down${stick ? ', one steering' : ''}, moved ${n2(Math.hypot(P.x - T.was[0], P.z - T.was[2]))} m in the last ${n2((now - T.was[3]) / 1000)} s` : 'none yet');
  get('Graphics', () => `${g.isContextLost() ? 'LOST' : 'there'}, lost ${T.lost} times, error ${g.getError()}, ${renderer.info.memory.geometries} geometries, ${renderer.info.memory.textures} textures`); get('Memory', () => performance.memory ? `${performance.memory.usedJSHeapSize / 1048576 | 0} of ${performance.memory.jsHeapSizeLimit / 1048576 | 0} MB` : 'not told by this browser'); get('City', () => `${live.size} floors there, ${freeRooms.length} rooms free, ${scene.children.length} things, ${crowdNow.seen?.length ?? '?'} numbers of people`);
  get('Mouse', () => `${locked() ? 'taken' : 'free'}, page ${document.visibilityState}, ${document.hasFocus() ? 'in front' : 'behind'}, sound ${sound.a?.state ?? 'none'}`); get('Eye', () => `${camera.position.toArray().map(n2).join(' ')}, up ${n2(game.eyeUp)}`);
  get('Standing', () => { post.render(0); return `${lookAt9()}, exposure ${exposure()}`; }); if (started) { const n = [...T.errors.values()].reduce((s, q) => s + q.n, 0); get('One frame', () => { const was = paused; paused = false; try { frame(1 / 240); } finally { paused = was; } return `${lookAt9()}, exposure ${exposure()}, ${[...T.errors.values()].reduce((s, q) => s + q.n, 0) - n} steps failed`; }); }
  L.push('', T.errors.size ? 'What failed:' : 'Nothing failed.'); for (const q of T.errors.values()) L.push(`- ${q.step}, ${q.n} times, first ${ago(q.first).trim()}, last ${ago(q.last).trim()}, at clock ${n2(q.clk)}, ${q.where}`, ...q.stack.split('\n').slice(0, 9).map(s => '    ' + s.trim())); L.push('', 'What led up to it:'); for (const [t, what] of T.log) L.push(ago(t) + '  ' + what); return L.join('\n');
}
/** Puts text on the clipboard. Where the page may not use it, a hidden field does it. Whether it worked. */
async function copyText(t) {
  try { await navigator.clipboard.writeText(t); return true; } catch (e) { } const was = document.activeElement, a = document.createElement('textarea'); a.value = t; a.style.cssText = 'position:fixed;opacity:0'; document.body.append(a); a.select(); let ok = false; try { ok = document.execCommand('copy'); } catch (e) { } a.remove(); was?.focus?.(); return ok;
}
/** The menu's button: shows the report and puts it on the clipboard. */
async function tellTrouble() { const text = troubleReport(), pre = $('#strouble'); pre.textContent = text; pre.hidden = false; const ok = await copyText(text); if (!ok) getSelection().selectAllChildren(pre); $('#smsg').textContent = ok ? 'Copied. Paste it into a message.' : 'The text below is selected: press Ctrl+C.'; }
addEventListener('error', e => failed('the page', e.error || e.message)); addEventListener('unhandledrejection', e => failed('a promise', e.reason));
document.querySelector('#v').addEventListener('webglcontextlost', () => { TROUBLE.lost++; jot('the graphics were lost'); }); document.querySelector('#v').addEventListener('webglcontextrestored', () => jot('the graphics came back'));
