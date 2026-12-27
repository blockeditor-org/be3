// Everybody's day: it is whole, it ends where it began, and nothing is made or lost in it.
census(); for (const p of PS) buildNet(p); seatSlots(); populate(); settleTraces(g => new THREE.Mesh(g));
ok("the day could be planned", !game.planErr, game.planErr && game.planErr.stack.slice(0, 300));
const near = (a, b, e) => Math.abs(a - b) <= e, share = (n, all) => n / all;

// money and goods: the loop stays sealed
const open = ACCTS.filter(a => a.net !== 0 && !["rock", "ship"].includes(a.cls)); ok("every account but the rock and the ship is back where it was at midnight", !open.length, open.slice(0, 4).map(a => [a.cls, a.name, a.net]));
ok("no account goes below zero", !ACCTS.some(a => a !== game.soil && a.v && a.v.some(v => v < 0)));
const total = (L, t) => L.reduce((s, k) => s + level(CLASS[k], t), 0), sums = L => { const o = new Set(); for (let t = 0; t < DAYS; t += 7) o.add(total(L, t)); return [...o]; };
for (const [what, L] of [["food", BOOK.map(k => k[0])], ["coins", COINS.map(k => k[0])], ["things", ["ready", "bench", "hands", "home"]], ["plates", ["plates"]]]) { const o = sums(L); ok(what + " stay the same number all day", o.length === 1, o.slice(0, 4)); }
ok("every shop that sells food is visited", !OUTS.some(o => o.food && !o.vis.length)); ok("no shop is without staff", !OUTS.some(o => !o.crew.length));

// the day itself
const sleep = PEOPLE.map(c => c.segs.reduce((s, q) => s + (q.act === "asleep" ? q.t1 - q.t0 : 0), 0) / HOUR), meals = c => c.segs.filter(q => !q.a && /breakfast|lunch|supper/.test(q.act)).length, works = c => c.segs.some(q => !q.a && /at work|at school/.test(q.act));
ok("everybody sleeps", Math.min(...sleep) > 4.5, Math.min(...sleep).toFixed(1) + " h at least"); ok("everybody eats", PEOPLE.every(meals)); ok("everybody with a job goes to it", PEOPLE.every(c => !c.job || works(c)));
ok("days have no gaps", !PEOPLE.some(c => c.segs.some((q, i) => i && Math.abs(q.t0 - c.segs[i - 1].t1) > .5 || q.t1 < q.t0))); ok("nobody runs over into the next day", !PEOPLE.some(c => c.over)); ok("nobody shares a name", new Set(PEOPLE.map(c => c.name)).size === PEOPLE.length, PEOPLE.length);

// lifts and walks
let bad = 0, walks = 0; for (const c of PEOPLE) for (const q of c.segs) if (q.a) { const L = legs(c, q); L.forEach((l, i) => { if (l.k === "stair") walks++; if (l.k === "lride" && (l.t1 < l.t0 || !l.s0 || !l.s1) || i && Math.abs(l.t0 - L[i - 1].t1) > .6) bad++; }); }
let points = 0, inside = 0; for (const c of PEOPLE) for (const q of c.segs) if (q.a) for (const l of legs(c, q)) if (l.k === "in") { inside++; if (!l.P) indoors(l); if (l.P.length < 2) points++; l.P = l.c = null; }
ok("every way indoors leads from somewhere to somewhere", inside > 1e4 && !points, `${points} of ${inside} are a single point`);
ok("ways hang together", bad <= 8, bad + " broken legs"); let jumps = 0; for (const b of [...B.flatMap(carsOf), ...CAGES]) for (let i = 0; i < (b.stops || []).length; i++) { const A = stopNo(b, i), Z = stopNo(b, i + 1); if (Z.a - A.o < (Z.f === A.f ? 0 : runOn(A, Z)) - .01) jumps++; } ok("no lift outruns itself", !jumps, jumps);
const W = game.liftStat.W, wait = p => W[(W.length - 1) * p | 0]; ok("lifts come soon enough", wait(.5) < 10 && wait(.9) < 50, `median ${wait(.5).toFixed(1)} s, 90 % ${wait(.9).toFixed(1)} s, ${game.liftStat.rides} rides, ${walks} walks by stairs`);
ok("nobody waits for a lift for ever", W[W.length - 1] < 300, `${W[W.length - 1].toFixed(0)} s at most`);
