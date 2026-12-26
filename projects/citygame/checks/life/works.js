// What is being built: a pod a day at the Slip, and the panels of the scaffolds. Somebody is at it whenever something grows,
// the cradle is empty again every morning, and the city never gets any larger by it.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const crews = SITES.filter(s => s.works), at = h => crews.map(s => PEOPLE.filter(c => { const q = c.segs.find(q => { const t = mod(h * HOUR - q.t0); return t < q.t1 - q.t0; }); return q && !q.a && q.act === "at work" && q.s.pl.site === s; }).length);
ok("a yard, and a scaffold on each of the older platforms", SLIP.site && REFITS.length === 2 && REFITS[0].p !== REFITS[1].p, crews.map(s => s.name));
const hours = [7.5, 9, 11, 13, 15.5, 17.5, 19, 21]; ok("somebody is at work wherever something grows", hours.every(h => at(h).every(n => n > 0)), hours.map(h => h + ": " + at(h)).join("; "));
const ends = []; podGeo(ends); ok("every piece makes the pod larger", ends.length === 67 && ends.every((n, i) => n > (ends[i - 1] || 0)), `${ends.length} pieces, ${ends.at(-1) / 3} triangles`);
let last = -1, back = 0; for (let h = 5; h < 24; h += .02) { const q = podAt(h); if (q.i < last) back++; last = q.i; } ok("it is empty in the morning, done by the evening and gone at night", !back && podAt(5).i === 0 && podAt(WORKS.to).i === 67 && podAt(WORKS.to).gone < 0 && podAt(23).gone > 0);
// panels
let oldest = 0, seen = new Set(); for (let d = 0; d < PANELS; d++) { for (const i of panelsOf(d)) if (d < PANELS / 2) seen.add(i); for (let i = 0; i < PANELS; i++) oldest = Math.max(oldest, panelAge(i, d, 9)); } ok("every panel has its turn", seen.size === PANELS && oldest <= PANELS / 2, `${seen.size} of ${PANELS} in ${PANELS / 2} days, the oldest ${oldest} days`);
ok("one goes on where one came off", WORKS.swaps.every((t, k) => { const i = panelsOf(5)[k]; return panelAge(i, 5, t - 1) === PANELS / 2 && panelAge(i, 5, t - .1) === -1 && panelAge(i, 5, t + .1) === 0 && panelAge(i, 6, 9) === 1; }));
// where the metal goes
const own = ACCTS.filter(a => a.cls === "building"); ok("the city is as large at the end of the day as at its beginning", own.length === 4 && own.every(a => Math.abs(a.net) < 1e-6), own.map(a => a.name + " " + a.net)); ok("nothing is built of nothing", [...own, game.matter.yard].every(a => a.v.every(v => v >= 0)));
