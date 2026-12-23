// What the player sees and hears of the world below: gauges, the board of the air, the visor, and less of everything that cannot be seen.
const DEEP = { set: null, on: false };
/** From passages with no view of the sky the city above is not drawn, nor what lies below from far up in the streets. */
function hideUnseen() {
  const c = camera.position; let deep = false; if (started || game.free) { const a = c.y < -.6 && underAir(c.x, c.y, c.z); deep = !!a && !a[7]?.includes('sky') && !(P.hull && a[0] !== 'lock') && !(a[0] === 'lock' && UNDER.some(d => d.locks.some(l => l.outer > 0 && Math.abs(PLAT[d.p].cx - c.x) < 105))); if (a && a[0] === 'port') deep = false; }
  for (const d of UNDER) { const [u, z] = underL(d, c.x, c.z), near9 = d.stairs.some(q => Math.hypot(q.u + 2.5 - u, q.z - z) < 45) || d.hoists.some(h => h.y[1] === 0 && Math.hypot(h.u - u, h.z - z) < 45), out = c.y < -.6 && Math.abs(u) < 130; d.mesh.visible = out || c.y >= -.6 && c.y < 30 && near9; } return deep;
}
/** Takes the city above out of the picture again after cull() has put it in. */
function cullBelow() { DEEP.set ??= new Set(UNDER.map(d => d.mesh)); for (const m of FIXED) if (!DEEP.set.has(m)) m.layers.mask = 0; }
function boardsBelow() {
  for (const d of UNDER) {
    if (Math.abs(camera.position.x - PLAT[d.p].cx) > 130 || camera.position.y > 3) continue; if (!d.screens) { const P9 = PLAT[d.p], s = P9.s > 0 ? 0 : Math.PI, put = (D, w, h, q) => { const m = D.mesh(w, h), [x, z] = underW(d, q.u, q.z); m.position.set(x, q.y, z); m.rotation.y = q.r * HPI + s; scene.add(m); return D; }; d.screens = d.locks.map(l => put(new Display(256, 176), .36, .247, l.screen)); d.big = put(new Display(1200, 640), 3, 1.6, d.board); }
    d.locks.forEach((l, i) => { const t = l.no > 0 ? 'Suit first' : l.want === 'in' ? l.inner === 1 ? 'Air in' : l.outer ? 'Closing' : 'Filling' : l.outer === 1 ? 'Open to space' : l.inner ? 'Closing' : 'Emptying', a = Math.round(l.air * 20); d.screens[i].draw(t + a, (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.lineWidth = 14; x.strokeStyle = '#39424c'; x.beginPath(); x.arc(w / 2, 104, 72, Math.PI, 0); x.stroke(); x.strokeStyle = a > 19 ? '#5fe08a' : a ? '#ffb35a' : '#ff5a4a'; x.beginPath(); x.arc(w / 2, 104, 72, Math.PI, Math.PI * (1 + a / 20)); x.stroke(); x.fillStyle = PAPER; font(x, 700, 44); x.textAlign = 'center'; x.fillText(a * 5 + ' %', w / 2, 106); fit(x, t, 600, 38, w - 20); x.fillText(t, w / 2, 156); x.textAlign = 'left'; }); });
    const b = d.airbook; if (!b) continue; const kg = v => (v / 1000).toFixed(1) + ' kg', h9 = Math.floor(mod(clk) / 60), rows = [['In the air', level(b.air)], ['Breathed out, on its way back', level(b.out)], ['In the tanks', level(b.tank)]], lamps = h9 >= 12 && h9 < 40; d.big.draw(clockText().slice(0, 4) + rows.map(r => r[1]), (x, w, h) => { x.fillStyle = '#0d1214'; x.fillRect(0, 0, w, h); x.fillStyle = d.p ? '#8fd0ff' : '#ffb868'; font(x, 700, 62); x.fillText('Oxygen on ' + PLAT[d.p].name, 44, 82); x.fillStyle = '#9fb0b6'; font(x, 500, 38); x.fillText(`${b.n[h9].toLocaleString('en')} people breathing. Machines ${((b.all - b.leaves) / 24000).toFixed(1)} kg an hour, leaves ${lamps ? (b.leaves / 14000).toFixed(1) + ' kg' : 'asleep'}.`, 44, 140); [...rows, ['Total, always', rows.reduce((s, r) => s + r[1], 0)]].forEach((r, i) => { const y = 240 + i * 100; if (i === 3) { x.fillStyle = '#39424c'; x.fillRect(44, y - 66, w - 88, 4); } x.fillStyle = PAPER; font(x, i === 3 ? 700 : 500, 50); x.fillText(r[0], 44, y); x.textAlign = 'right'; font(x, 700, 56); x.fillText(kg(r[1]), w - 44, y); x.textAlign = 'left'; }); });
  }
}
let visor = null, breathT = 0;
/** The rim of the helmet, and the sounds that are left when there is no air. */
function stepSuit(dt) {
  if (!visor) { visor = document.createElement('div'); visor.style.cssText = 'position:fixed;inset:0;pointer-events:none;opacity:0;background:radial-gradient(ellipse 62% 74% at 50% 48%,#0000 78%,#0b0e10aa 90%,#0b0e10 99%),linear-gradient(115deg,#0000 62%,#bfe4ff12 66%,#0000 74%)'; document.body.insertBefore(visor, $('#hud')); }
  const o = P.suit ? clamp(P.hull ? 1 : P.thin * 1.5 + (lockHere()?.in ? .75 : 0), 0, 1) : 0; if (Math.abs(+visor.style.opacity - o) > .004) visor.style.opacity = lerp(+visor.style.opacity, o, .12).toFixed(3); sound.muffle?.(P.thin); if (P.suit && (P.thin > .5)) { breathT -= dt; if (breathT <= 0) { breathT = 3.6; sound.breath(); } }
}
Object.assign(game, { hoistHere, lockHere });
