// Not more pictures than the graphics card can draw. A browser takes orders for pictures without waiting for them: on a slow card, a
// phone above all, they pile up, and the screen shows ever older ones while the game believes that all is well. Behind every
// picture goes a fence that tells when it is done. When the oldest is late, the next picture is left out until it has come.
const PACE = { q: [], lag: 0, worst: 0, left: 0, given: 0, told: 0, late: 100, script: 0, slow: 0, fast: 0, wait: 600, brisk: false, run: 0, seen: 0, kept: 0, rest: 0, nap: 5000, odd: 0, owed: 0, sum: 0, n: 0, late9: 0, easy: 0, turn: 0, owed2: 0, since: 0, bare: 4 /* ms the script takes for a picture in which storeys have their turn, without furnishing them */, spent: 0 };
/** A screen that shows more than about ninety pictures a second leaves too little time to do everything for each of them. There the people,
 *  then the doors and lamps, and then the storeys being furnished have their turn, while walking, looking and drawing go on with every picture. If the pictures do not come
 *  that fast all the same, it is dropped for a while, since then people would only move in larger steps for nothing. ms: since the last picture. */
function pace(ms) {
  const p = PACE, now = performance.now(), quick = ms > 3 && ms < 12; p.run = quick ? p.run + 1 : 0; if (p.run > 5) p.known = true;
  if (!p.brisk) { if (p.known && now > p.rest) { p.brisk = true; p.seen = p.kept = 0; } return; }
  p.seen++; if (quick) p.kept++; if (p.seen < 90) return; if (p.kept < 36) { p.brisk = false; p.rest = now + p.nap; p.nap = Math.min(60000, p.nap * 2); } else p.nap = 5000; p.seen = p.kept = 0;
}
/** Whether a train is going by close at hand, where one sees what its passengers hold: that does not glide along with them (glide() in player/bodies.js). */
function trainSeen(t) {
  if (!t.dx || Math.abs(t.x - P.x) > 52 || Math.abs(P.z) > 26 || Math.abs(P.y - 12) > 14) return false; const V = VIEW9, e = V.e; if (!e) return true;
  for (let u = -21; u <= 21; u += 6) { const x = t.x + u - V.x, y = 13.5 - V.y, z = t.z - V.z, k = -(x * e[8] + y * e[9] + z * e[10]); if (k < -4 || Math.abs(x * e[0] + y * e[1] + z * e[2]) - k * V.tw > 6 * V.lw || Math.abs(x * e[4] + y * e[5] + z * e[6]) - k * V.th > 6 * V.lh || hiddenBall(t.x + u, 13.5, t.z, 3.8)) continue; return true; } return false;
}
/** The storeys around and everybody in them, both at once or by turns. */
function stepCity(dt) {
  const p = PACE; game.calm = p.brisk && lapse <= 1 && !lift.riding && !P.train && !game.eager; game.brisk = game.calm; p.odd ^= 1; p.owed += dt;
  p.turn = game.brisk ? (p.turn + 1) % 3 : 0; p.owed2 += dt; p.since += dt; const people = !game.brisk || p.turn === 0 || trains.some(trainSeen), doors = !game.brisk || p.turn === 1; // storeys: a picture of their own if they can have it
  if (!game.calm || (game.brisk ? p.turn === 2 : p.odd)) { const t = performance.now(); attempt('the floors around', stream); p.spent = performance.now() - t; } else p.spent = -1;
  if (people && doors) { const d = Math.min(.05, p.owed2); p.owed = p.owed2 = p.since = 0; dyn.stale = true; attempt('doors, trains and people', () => doorsAndPeople(d)); }
  else if (people) { const d = Math.min(.05, p.owed); p.owed = p.since = 0; dyn.stale = true; attempt('people and what they carry', () => doorsAndPeople(d, 1)); }
  else if (doors) { const d = Math.min(.05, p.owed2); p.owed2 = 0; attempt('doors, trains and lamps', () => doorsAndPeople(d, 2)); } U.uSince.value = Math.min(p.since, .03);
}
/** Looks which pictures are done. True when another one may be ordered. */
function mayDraw() {
  const g = renderer.getContext(), now = performance.now(), { q } = PACE; if (!g.fenceSync || PACE.given > 2) return true; if (g.isContextLost()) { q.length = 0; return true; }
  while (q.length && g.getSyncParameter(q[0].s, g.SYNC_STATUS) === g.SIGNALED) { const f = q.shift(); PACE.lag = now - f.t; PACE.worst = Math.max(PACE.worst, PACE.lag); g.deleteSync(f.s); }
  if (q.length < 3 || now - q[0].t < PACE.late) return true; if (now - PACE.told > 5000) { PACE.told = now; jot(`the graphics card is behind: ${q.length} pictures waiting, the oldest for ${Math.round(now - q[0].t)} ms`); }
  if (now - q[0].t > 4000) { PACE.given++; PACE.lag = 0; for (const f of q) g.deleteSync(f.s); q.length = 0; jot('no word from the graphics card for 4 s, drawing anyway'); return true; } PACE.left++; return false;
}
/** The graphics card is slow: before the picture gets coarse all over, do without what is hardly larger than a point of it, and with fewer samples at the edges. */
function thrift() { if (PACE.thrift) return false; PACE.thrift = true; if (TOUCH) return false; FINE9 = 2.5; if (post.fine > 2) { post.rt.dispose(); post.fine = 2; } return true; }
/** After a picture has been ordered. */
function ordered() { const g = renderer.getContext(); if (!g.fenceSync || PACE.given > 2) return; const s = g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE, 0); if (s) PACE.q.push({ s, t: performance.now() }); g.flush(); }
/** How fine the picture is, by what the graphics card manages. A phone is to show sixty pictures a second, so there it is behind once a
 *  picture takes more than about three of them; elsewhere a slower one will do. Frames that are late because of the script do not count:
 *  a coarser picture would not make them any faster. Where there is no word from the card, only the clock is left to go by. */
function govern(dt) {
  const p = PACE, now = performance.now(), lag = Math.max(p.lag, p.q.length ? now - p.q[0].t : 0), told = renderer.getContext().fenceSync && p.given < 3, script = p.script > dt * 600, behind = told ? lag > (TOUCH ? 50 : 90) || dt > .027 && lag > 40 && !script : dt > .027 && !script;
  if (p.known && told) { // a screen of 120 pictures a second: the card has eight thousandths of a second for each. Forty at a time are looked at
    p.sum += dt * 1000; p.late9 += lag > 13 ? 1 : 0; if (++p.n < 40) return; const ms = p.sum / p.n, late = p.late9 / p.n, was = p.before; p.before = null; p.sum = p.late9 = p.n = 0; p.easy = ms < 8.8 && late < .1 ? p.easy + 40 : 0;
    if (was && ms > was.ms * .96) { post.q = was.q; p.leave = now + 30000; resize(); return; } // coarser was no faster: something else holds it up
    if (ms > 9.4 && late > .5 && post.q > .62 && now > (p.leave || 0) && p.script < 7) { if (thrift()) return; p.before = { q: post.q, ms }; if (post.q < p.tried) p.wait *= 2; post.q = Math.max(.62, post.q * .9); p.tried = 0; p.easy = 0; resize(); }
    else if (p.easy > p.wait * 2 && post.q < 1) { post.q = Math.min(1, post.q / .9); p.tried = post.q + .01; p.easy = 0; resize(); } return;
  }
  p.slow = behind ? p.slow + 1 : Math.max(0, p.slow - .5); p.fast = !behind && dt < .019 && lag < 25 ? p.fast + 1 : 0;
  if (p.slow > 45 && post.q > .5) { if (thrift()) { p.slow = p.fast = 0; return; } if (post.q < p.tried) p.wait *= 2; post.q *= .84; p.slow = p.fast = 0; p.tried = 0; resize(); }
  else if (p.fast > p.wait && post.q < 1) { post.q = Math.min(1, post.q / .84); p.tried = post.q + .01; p.fast = 0; resize(); } // and finer again once it has had time to spare, but more and more rarely if that was too much
}
const paceText = now => { const { q } = PACE; return `${q.length} pictures waiting${q.length ? `, the oldest for ${Math.round(now - q[0].t)} ms` : ''}, the last took ${Math.round(PACE.lag)} ms, the slowest ${Math.round(PACE.worst)} ms, ${PACE.left} left out${PACE.given ? `, given up ${PACE.given} times` : ''}`; };
