// Parts: they come from the rock, go to the workshops in somebody's arms, and come back worn; nothing gets lost and nobody runs out.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const M9 = game.matter, R9 = ACCTS.filter(a => a.kind === "r"), total = t => R9.reduce((s, a) => s + level(a, t), 0), t0 = total(0);
ok("there are as many parts at every hour", Array.from({ length: 97 }, (_, i) => total(i * 29.9)).every(v => v === t0), t0); ok("no store or workshop runs out", R9.every(a => (a.v || [0]).every(v => v >= 0)));
const real = HAULS.filter(h => h.n), shops = OUTS.filter(o => o.mends), served = shops.filter(o => real.some(h => h.o === o)); ok("storekeepers bring most workshops what they need", served.length > shops.length * .6, `${served.length} of ${shops.length} workshops, ${real.length} rounds, ${M9.used} parts a day`);
ok("they come while somebody is behind the counter", real.every(h => isOpen(h.o, h.seg.t0 + 3)), real.filter(h => !isOpen(h.o, h.seg.t0 + 3)).length); ok("every part is used in a repair", shops.reduce((s, o) => s + o.mends.length, 0) === M9.used);
