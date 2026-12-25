// Not more pictures than the graphics card can draw. A browser takes orders for pictures without waiting for them: on a slow card, a
// phone above all, they pile up, and the screen shows ever older ones while the game believes that all is well. Behind every
// picture goes a fence that tells when it is done. When the oldest is late, the next picture is left out until it has come.
const PACE = { q: [], lag: 0, worst: 0, left: 0, given: 0, told: 0, late: 100 };
/** Looks which pictures are done. True when another one may be ordered. */
function mayDraw() {
  const g = renderer.getContext(), now = performance.now(), { q } = PACE; if (!g.fenceSync || PACE.given > 2) return true; if (g.isContextLost()) { q.length = 0; return true; }
  while (q.length && g.getSyncParameter(q[0].s, g.SYNC_STATUS) === g.SIGNALED) { const f = q.shift(); PACE.lag = now - f.t; PACE.worst = Math.max(PACE.worst, PACE.lag); g.deleteSync(f.s); }
  if (q.length < 3 || now - q[0].t < PACE.late) return true; if (now - PACE.told > 5000) { PACE.told = now; jot(`the graphics card is behind: ${q.length} pictures waiting, the oldest for ${Math.round(now - q[0].t)} ms`); }
  if (now - q[0].t > 4000) { PACE.given++; for (const f of q) g.deleteSync(f.s); q.length = 0; jot('no word from the graphics card for 4 s, drawing anyway'); return true; } PACE.left++; return false;
}
/** After a picture has been ordered. */
function ordered() { const g = renderer.getContext(); if (!g.fenceSync || PACE.given > 2) return; const s = g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE, 0); if (s) PACE.q.push({ s, t: performance.now() }); g.flush(); }
const paceText = now => { const { q } = PACE; return `${q.length} pictures waiting${q.length ? `, the oldest for ${Math.round(now - q[0].t)} ms` : ''}, the last took ${Math.round(PACE.lag)} ms, the slowest ${Math.round(PACE.worst)} ms, ${PACE.left} left out${PACE.given ? `, given up ${PACE.given} times` : ''}`; };
