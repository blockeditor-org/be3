// The current: the day ends with the batteries as full as it began, they never run empty, and the sails give nothing at night.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const day = Array.from({ length: 480 }, (_, i) => powerAt(i * DAYS / 480)), full = day.map(p => p.full);
ok("the batteries end the day as they began it", Math.abs(POWER.store[0] - POWER.store[POWER.n]) < POWER.cap * .001, POWER.cap | 0); ok("they are never empty and never overfull", Math.min(...full) > .05 && Math.max(...full) < .95, [Math.min(...full), Math.max(...full)].map(v => v.toFixed(2)));
ok("there is current by day only", powerAt(0).sun === 0 && powerAt(12 * HOUR).sun > powerAt(12 * HOUR).use * .7); ok("something runs at every hour", day.every(p => p.use >= ALWAYS));
