// The player's own flat, and what is remembered between visits: settings, the time of day and where the player stood.
const HOME_KEY = 'lm-state', SET = { look: 1, fov: 70, vol: .5, sound: true };
let memory = null; try { memory = JSON.parse(localStorage.getItem(HOME_KEY)) || null; } catch (e) { } if (memory && memory.set) for (const k in SET) if (typeof memory.set[k] === typeof SET[k]) SET[k] = memory.set[k];
/** A flat with a double bed and a balcony, high up in Lantern and not too far from the trains. It is kept free when the others move in. */
function planHome() {
  let best = null; for (const pl of PLACES) { const b = pl.b; if (!b || pl.p || pl.type !== 'p:flat' || !hasBalcony(b, pl.f)) continue; const up = pl.f - b.g; if (up < 7) continue;
    units(b, pl.f).forEach((u, i) => { if (u.n < 3 || !roomOut(b, pl.f, u) || openings(b, pl.f).some(o => o.r === u.r && o.i === u.i1 - 1)) return; const s = u.r === 2 ? -1 : 1, [x, z] = toW(b.F, s * (u.x0 + u.x1) / 2, s * (u.z1 + 6)); let gap = 30; for (const o of B) if (o !== b && o.p === b.p && o.hi * FH > pl.f * FH) gap = Math.min(gap, Math.hypot(o.x - x, o.z - z) - o.rad); const v = gap * 2 + Math.min(up, 14) - Math.abs(b.x - PLAT[0].cx - 21) * .12; if (!best || v > best.v) best = { v, pl, b, f: pl.f, u: i, U: u }; }); }
  if (best) { best.name = flo(best.f, best.b) + best.U.letter; best.sign = best.name + '  Yours'; } return best;
}
const isHomeUnit = (b, f, u) => !!HOME && HOME.b === b && HOME.f === f && HOME.u === u;
const atHome = () => { if (!HOME || Math.abs(P.y - HOME.f * FH) > 2.5) return false; const [x, z] = toL(HOME.b.F, P.x, P.z), s = HOME.U.r === 2 ? -1 : 1; return s * x > HOME.U.x0 && s * x < HOME.U.x1 && s * z > HOME.U.z0 - .1 && s * z < HOME.U.z1 + .3; };
/** Puts the player on a free bit of floor in the flat, looking at the windows. */
function goHome() {
  if (!HOME) return respawn(0); const { b, f, U } = HOME, s = U.r === 2 ? -1 : 1, y = f * FH + .06; P.sit = P.rise = P.train = null; P.vx = P.vy = P.vz = P.eye = 0; ensure(b, f); let best = null;
  for (let x = U.x0 + .5; x < U.x1 - .4; x += .2) for (let z = U.z0 + .6; z < U.z1 - .8; z += .2) { let clear2 = 0; for (const [i, j] of [[0, 0], [.4, 0], [-.4, 0], [0, .4], [0, -.4], [0, 1], [0, 1.6]]) { [P.x, P.z] = toW(b.F, s * (x + i), s * (z + j)); P.y = y; gather(); if (hit(P.x, P.y, P.z) < -1e8) clear2++; else if (!i && !j) { clear2 = -9; break; } } const v = clear2 - Math.abs(z - (U.z0 + 1.6)) * .3; if (!best || v > best.v) best = { v, x, z }; }
  [P.x, P.z] = toW(b.F, s * best.x, s * best.z); P.y = y; const [tx, tz] = toW(b.F, s * ((U.x0 + U.x1) / 2 + .4), s * (U.z1 + 2)); P.yaw = Math.atan2(P.x - tx, P.z - tz); P.pitch = -.03; P.in = b; P.safe = [P.x, P.y, P.z]; P.ground = true;
}
/** Back to where the last visit ended, if the city is still the same one. */
function comeBack() { const m = memory; if (!m || m.build !== BUILD || !Array.isArray(m.at) || !m.at.every(Number.isFinite)) return false; [P.x, P.y, P.z] = m.at; P.y += .02; P.yaw = m.yaw || 0; P.pitch = m.pitch || 0; P.safe = [...m.at]; if (Number.isFinite(m.clk)) clk = mod(m.clk); return true; }
let savedAt = 0;
function remember(now = false) { const t = performance.now(); if (!now && t - savedAt < 4000) return; savedAt = t; const o = { ...memory, set: SET }; if (started && !bench && P.safe) Object.assign(o, { build: BUILD, at: P.safe.map(v => +v.toFixed(2)), yaw: +P.yaw.toFixed(3), pitch: +P.pitch.toFixed(3), clk: Math.round(clk) }); memory = o; try { localStorage.setItem(HOME_KEY, JSON.stringify(o)); } catch (e) { } }
addEventListener('pagehide', () => remember(true)); document.addEventListener('visibilitychange', () => { if (document.hidden) remember(true); });
// ---------- the menu: Escape, a click elsewhere or another tab stops the world, and it goes on where it was. The title screen opens the same sheet.
function applySettings() { resize(); if (sound.m) sound.m.gain.value = SET.vol; sound.rest(); $('#ssound').checked = sound.on; for (const [k, f] of [['look', v => Math.round(v * 100) + ' %'], ['fov', v => v + '°'], ['vol', v => Math.round(v * 100) + ' %']]) { $('#s' + k).value = SET[k]; $('#v' + k).textContent = f(SET[k]); } }
function openMenu() { const e = $('#set'); $('#stitle').textContent = started ? 'Paused' : 'Settings'; $('#sclose').textContent = started ? 'Resume' : 'Close'; e.classList.toggle('title', !started); $('#smsg').textContent = ''; applySettings(); e.hidden = false; $('#sclose').focus(); }
function pause() { if (!started || paused) return; paused = true; for (const k in keys) keys[k] = 0; stick = null; $('#stick').style.display = 'none'; unlock(); remember(true); openMenu(); }
function resume() { $('#set').hidden = true; remember(true); if (!paused) return; paused = false; sound.rest(); lock(); }
function wireSettings() {
  for (const k of ['look', 'fov', 'vol']) $('#s' + k).addEventListener('input', e => { SET[k] = +e.target.value; applySettings(); }); $('#ssound').onchange = e => { SET.sound = sound.on = e.target.checked; applySettings(); };
  $('#sclose').onclick = resume; $('#sopen').onclick = openMenu; $('#shome').onclick = () => { goHome(); resume(); }; $('#sbench').onclick = () => { const no = P.sit || P.rise || P.train || lift.riding; if (no) { $('#smsg').textContent = 'Stand on solid ground first: not in a seat, a train or a moving lift.'; return; } $('#set').hidden = true; paused = false; sound.rest(); startBench(); };
}
