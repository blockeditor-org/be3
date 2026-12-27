// What is built and rebuilt, and where it goes. A pod a day is made of new metal at the Slip and joins those that go to and fro between
// the dock and the rock; the oldest of them ends in the furnace the same night, and is the metal of tomorrow. The panels of the
// two scaffolds go the same round. So there is building every day, and never more city than before.
const WORKS = { from: 6.6, to: 21.4, off: 21.9, metal: 134, panel: 4, swaps: [10.2, 17.8] }, PANELS = 12;
/** How many days have passed since the page was opened first; it only says which panel is the newest. */
let day9 = 0;
/** How far the pod is by hour h: which of its `n` pieces is being fetched and how far on that is; `gone`, seconds since it left. */
function podAt(h, n = 67) { const u = clamp((h - WORKS.from) / (WORKS.to - WORKS.from), 0, 1) * n, i = Math.min(n, Math.floor(u)); return { i, k: i < n ? u - i : 0, busy: h > WORKS.from && h < WORKS.to, gone: h >= WORKS.off ? (h - WORKS.off) * HOUR : -1 }; }
/** The two panels of a scaffold that are changed today, and how old each of the others is, in days. */
const panelsOf = d => [mod9(d * 2, PANELS), mod9(d * 2 + 1, PANELS)], mod9 = (a, n) => (a % n + n) % n;
function panelAge(i, d, h) { const j = panelsOf(d).indexOf(i); if (j >= 0) { const t = h - WORKS.swaps[j]; return t < -.35 ? PANELS / 2 : t < 0 ? -1 : 0; } return mod9(d - (i >> 1), PANELS / 2); }
/** Books the metal; called with the parts of the day (game/days/materials.js). */
function bookWorks(r, M9) {
  const yard = r('stores', 'the Slip'), slip = r('building', 'on the slip'), pods = r('building', 'pods'); M9.yard = yard; M9.slip = slip;
  const panels = REFITS.length * 2 * WORKS.panel; handOver(4.5 * HOUR, M9.oven, yard, WORKS.metal); for (let i = 0; i < 67; i++) handOver((WORKS.from + (i + .8) / 67 * (WORKS.to - WORKS.from)) * HOUR, yard, slip, 2); handOver(WORKS.off * HOUR, slip, pods, WORKS.metal); handOver((WORKS.off + .6) * HOUR, pods, M9.oven, WORKS.metal);
  for (const s of REFITS) { const foot = r('stores', 'foot of a scaffold'), wall = r('building', 'on the wall'), old = r('wornout', 'old panels'); handOver(4.6 * HOUR, M9.oven, foot, 2 * WORKS.panel); for (const t of WORKS.swaps) { handOver((t - .35) * HOUR, wall, old, WORKS.panel); handOver(t * HOUR, foot, wall, WORKS.panel); } handOver(4.4 * HOUR, old, M9.oven, 2 * WORKS.panel); } M9.panels = panels;
}
/** What somebody who works there says about it. */
function worksTalk(c) {
  const s = c.job?.s.pl.site, hang = { 'reed cutter': 'You cut a third of a bed and leave the rest standing. The water needs something to be slow in.', 'weir keeper': 'Five jars, one from each garden. If the last is not clearer than the first, I open the gate a little less.', 'basket maker': 'Cut in the garden, dried two gardens down, and it carries your shopping by the end of the week.' }[c.job?.t]; if (s && hang) return hang; if (!s?.works) return null; const h = c.T / HOUR % 24;
  if (s.works === 'dock') { const n = game.matter; return { sorter: `Pod ${podNumbers()[0][0] % 6 + 1} is next. Soles left, felt right, whatever rattles goes back.`, 'customs officer': `${level(n.dock)} new parts on the floor, ${level(n.worn)} worn ones. Nothing in this city is lost, and I would know.`, docker: 'A pod comes every half minute. You learn to talk in between.', 'crane driver': 'New ones to the left, worn ones to the right. The hook does not swing if you do not.', 'ice melter': 'This was a comet’s, once. By tonight it is in your kettle, and as much old water leaves with the ship.' }[c.job.t] || null; }
  if (s.works === 'refit') return c.id % 2 ? `Two panels a day, twelve on this stretch. When the last is on, the first is worn again. ${s.b.name} has never been without a scaffold.` : 'The old ones go to the furnace tonight and come back as somebody else\'s wall.';
  const q = podAt(h); if (q.gone >= 0) return 'There she goes. Tomorrow we start with an empty cradle.'; return c.id % 3 === 0 ? 'Every night the oldest pod goes into the furnace. That is the metal we are building with.' : q.i < 16 ? `Still ribs. ${q.i} of 16 are in.` : q.i < 64 ? `Plating. ${64 - q.i} to go, and she leaves tonight at ten.` : 'Last things: the ends, the engine, the lamps. She leaves tonight at ten.';
}
