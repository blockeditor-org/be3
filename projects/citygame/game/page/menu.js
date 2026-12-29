// Going home, the menu, and what is remembered between visits: settings, the time of day and where the player stood.
const HOME_KEY = 'lm-state', SET = { look: 1, fov: 70, vol: .5, sound: true, full: true /* draw every point the screen has */,
  // what a picture may do without, so that a phone shows a hundred and twenty of them a second. Each can be had by itself, and to begin with everything but a phone has all of it
  fine: !TOUCH /* the surfaces of page/shaders.js: relief, reflections, light from each window and ceiling panel; without it those of page/simple.js */, haze: !TOUCH /* haze, glow and corner shade, over a picture that is drawn beside the screen first */, smooth: !TOUCH /* four samples at the edges, only with the last */,
  lamps: true /* light from each lamp near a point */, small: !TOUCH /* everything that takes up a point of the picture, however small, and people in detail from further off */, live: !TOUCH /* the other platforms drawn anew in every picture */, rich: RICH /* finer light, shadows and effects, from the next start */,
  hdr: true /* lamps and the sun brighter than white, where the screen can: see page/hdr.js */,
  own: false /* somebody has chosen, so nothing is changed behind their back */ };
const PICTURE = ['fine', 'haze', 'smooth', 'lamps', 'small', 'live', 'rich', 'hdr'];
let memory = null; try { memory = JSON.parse(localStorage.getItem(HOME_KEY)) || null; } catch (e) { } if (memory && memory.set) for (const k in SET) if (typeof memory.set[k] === typeof SET[k]) SET[k] = memory.set[k];
/** Puts the player on a free bit of floor in the flat, looking at the windows. */
function goHome() {
  if (!HOME) return respawn(0); const { b, f, U } = HOME, s = U.r === 2 ? -1 : 1, y = f * FH + .06; P.sit = P.rise = P.train = P.hull = null; P.thin = 0; P.vx = P.vy = P.vz = P.eye = 0; ensure(b, f); let best = null;
  for (let x = U.x0 + .5; x < U.x1 - .4; x += .2) for (let z = U.z0 + .6; z < U.z1 - .8; z += .2) { let clear2 = 0; for (const [i, j] of [[0, 0], [.4, 0], [-.4, 0], [0, .4], [0, -.4], [0, 1], [0, 1.6]]) { [P.x, P.z] = toW(b.F, s * (x + i), s * (z + j)); P.y = y; gather(); if (hit(P.x, P.y, P.z) < -1e8) clear2++; else if (!i && !j) { clear2 = -9; break; } } const v = clear2 - Math.abs(z - (U.z0 + 1.6)) * .3; if (!best || v > best.v) best = { v, x, z }; }
  [P.x, P.z] = toW(b.F, s * best.x, s * best.z); P.y = y; const [tx, tz] = toW(b.F, s * ((U.x0 + U.x1) / 2 + .4), s * (U.z1 + 2)); P.yaw = Math.atan2(P.x - tx, P.z - tz); P.pitch = -.03; P.in = b; P.safe = [P.x, P.y, P.z]; P.ground = true;
}
/** Back to where the last visit ended, if the city is still the same one. */
function comeBack() { const m = memory; if (!m || m.build !== BUILD || !Array.isArray(m.at) || !m.at.every(Number.isFinite)) return false; [P.x, P.y, P.z] = m.at; P.y += .02; P.yaw = m.yaw || 0; P.pitch = m.pitch || 0; P.safe = [...m.at]; if (Number.isFinite(m.clk)) clk = mod(m.clk); if (Number.isFinite(m.day)) day9 = m.day; return true; }
let savedAt = 0;
function remember(now = false) { const t = performance.now(); if (!now && t - savedAt < 4000) return; savedAt = t; const o = { ...memory, set: SET }; if (started && !bench && P.safe) Object.assign(o, { build: BUILD, at: P.safe.map(v => +v.toFixed(2)), yaw: +P.yaw.toFixed(3), pitch: +P.pitch.toFixed(3), clk: Math.round(clk), day: day9 }); memory = o; try { localStorage.setItem(HOME_KEY, JSON.stringify(o)); } catch (e) { } }
addEventListener('pagehide', () => remember(true)); document.addEventListener('visibilitychange', () => { if (document.hidden) remember(true); });
// ---------- the menu: Escape, a click elsewhere or another tab stops the world, and it goes on where it was. The title screen opens the same sheet.
/** Draws the way the settings say. */
function applyPicture() {
  pictureWay(SET); const n = SET.smooth ? 4 : 0; if ((post.fine ?? -1) !== n) { post.rt.dispose(); post.rt.samples = post.fine = n; } if (FIT9.on === SET.small || !applyPicture.done) { FIT9.on = !SET.small; FINE9 = SET.small ? 1 : FIT9.least; } AFAR.on = !SET.live; CROWD[0].d = SET.small ? 13 : 9; CROWD[1].d = SET.small ? 28 : 22; applyPicture.done = true; hdrWay(SET.hdr);
  for (const k of PICTURE) $('#p' + k).checked = SET[k]; $('#psmooth').disabled = !SET.haze; $('#pnote').hidden = SET.rich === RICH;
}
function applySettings() { applyPicture(); resize(); if (sound.m) sound.m.gain.value = SET.vol; sound.rest(); $('#ssound').checked = sound.on; $('#sfull').checked = SET.full; for (const [k, f] of [['look', v => Math.round(v * 100) + ' %'], ['fov', v => v + '°'], ['vol', v => Math.round(v * 100) + ' %']]) { $('#s' + k).value = SET[k]; $('#v' + k).textContent = f(SET[k]); } }
function openMenu() { const e = $('#set'); $('#stitle').textContent = started ? 'Paused' : 'Settings'; $('#sclose').textContent = started ? 'Resume' : 'Close'; e.classList.toggle('title', !started); $('#smsg').textContent = ''; $('#strouble').hidden = $('#oops').hidden = true; applySettings(); e.hidden = false; $('#sclose').focus(); }
function pause() { if (!started || paused) return; paused = true; for (const k in keys) keys[k] = 0; stick = null; $('#stick').style.display = 'none'; unlock(); $('#grab').hidden = $('#aim').hidden = true; remember(true); openMenu(); }
/** Goes on. After Escape the mouse stays free, since the browser would take the lock away again with that very key: a click takes it. */
function resume(grab = true) { $('#set').hidden = true; remember(true); if (!paused) return; paused = false; sound.rest(); if (grab) lock(); }
function wireSettings() {
  for (const k of ['look', 'fov', 'vol']) $('#s' + k).addEventListener('input', e => { SET[k] = +e.target.value; applySettings(); }); $('#sfull').onchange = e => { SET.full = e.target.checked; post.q = SET.full || !TOUCH ? 1 : .8; applySettings(); }; for (const k of PICTURE) $('#p' + k).onchange = e => { SET[k] = e.target.checked; if (k === 'hdr') hdrAgain(); SET.own = true; applySettings(); }; for (const [id, v] of [['#pfast', false], ['#pall', true]]) $(id).onclick = () => { for (const k of PICTURE) SET[k] = v || k === 'lamps'; SET.own = true; applySettings(); }; $('#ssound').onchange = e => { SET.sound = sound.on = e.target.checked; applySettings(); };
  $('#sclose').onclick = () => resume(); $('#sopen').onclick = openMenu; $('#sreport').onclick = tellTrouble; $('#shome').onclick = () => { goHome(); resume(); }; const measure = how => { const no = P.sit || P.rise || P.train || lift.riding || P.hull || P.thin || hoistHere()?.h.moving; if (no) { $('#smsg').textContent = 'Stand on solid ground first: not in a seat, a train, a moving lift or an airlock without air.'; return; } $('#set').hidden = true; paused = false; sound.rest(); how(); }; $('#sbench').onclick = () => measure(() => startBench()); $('#sladder').onclick = () => measure(startLadder);
}
