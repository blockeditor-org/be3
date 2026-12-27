// The Kettle: its water is warmed by somebody, people rest on the deck above it, and who leaves the pool leaves wet feet.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const s = HEAT9.site, here = PEOPLE.flatMap(c => c.segs.filter(q => !q.a && q.s.pl.site === s).map(q => [c, q])), works = t => PEOPLE.filter(c => c.job?.t === t && c.job.s.pl.site === s);
ok("somebody tends the heat and somebody makes the tea", works("heat keeper").length > 1 && works("tea maker").length > 0, `${works("heat keeper").length} heat keepers, ${works("tea maker").length} tea makers`);
{ const L = here.filter(([, q]) => q.s.lies), hall = L.every(([, q]) => q.s.y > REST9.y - .1); ok("people lie down on the deck during the day", L.length > 6 && hall, L.length); }
{ const W = wetWays(), out = W.filter(([c, q]) => legs(c, q).some(l => l.k === "out" && l.P.length > 1 && l.t1 > l.t0)); ok("whoever climbs out of the pool walks off on the tiles", W.length > 10 && out.length > W.length * .9, `${out.length} of ${W.length}`); }
{ const K = s.tank; ok("its tank fills at night and never runs dry", K.v?.every(v => v > 0) && K.all > 500, `${K.all} litres a day from ${K.cap}`); }
ok("the warmth of the machines has a room of its own beside the pool", HEAT9.room && HEAT9.hall && HEAT9.room !== HEAT9.hall && HEAT9.dials.length === 5 && HEAT9.wheels.every(([u, y, v]) => siteRoom(...(([x, z]) => [x, y, z])(toW(s.F, u, v))) === HEAT9.room));
{ const off = HEAT9.dials.map((d) => toL(HEAT9.site.F, d[0], d[2])).filter(([u, v]) => u < 3.8 || u > 4 || v < -5.2 || v > -3.2); ok("the hands of the gauges turn on their dials", !off.length, off.map((q) => q.map((v) => v.toFixed(1)).join()).join(" ")); }
