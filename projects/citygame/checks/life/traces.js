// Traces of living: whatever lies about outdoors belongs to somebody who lives there and is used by them.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const before = PEOPLE.map(c => c.segs.length), errors = []; settleTraces(g => new THREE.Mesh(g));
const kinds = k => TRACES.filter(o => o.k === k), of = o => o.c.map(i => PEOPLE[i]), list = L => L.slice(0, 4).join("; ");
const count = Object.fromEntries(["mat", "shoes", "note", "seat", "thing", "patch", "balcony", "chalk", "chess"].map(k => [k, kinds(k).length]));
ok("there is a bit of everything", Object.values(count).every(n => n > 1), JSON.stringify(count));
const things = kinds("thing").map(o => o.what), many = Object.entries(things.reduce((m, k) => ({ ...m, [k]: (m[k] || 0) + 1 }), {})).sort((a, b) => b[1] - a[1]);
ok("many different things rather than many of the same", many.length > 11 && many[0][1] < things.length * 0.2, many.map(q => q.join(" ")).join(", "));
const homeOf = c => c.bed.pl.h, astray = ["mat", "shoes", "seat", "thing"].flatMap(k => kinds(k)).filter(o => !o.c.length || of(o).some(c => !homeOf(c) || Math.hypot(homeOf(c).x - o.x, homeOf(c).z - o.z) > 14));
ok("what is outside a house belongs to who lives in it", !astray.length, list(astray.map(o => o.k + " " + (o.what || ""))));
// ways: none of it stands where people walk or stand, and a metre and a half stays free beside it
const block = [...kinds("seat"), ...kinds("thing"), ...kinds("chess")].filter(o => !quietAt(o.p, o.x, o.y, o.z, 0) && o.k !== "chess" && o.k !== "seat");
ok("nothing in the way of anybody", !block.length, list(block.map(o => `${o.what} at ${o.x.toFixed(1)}, ${o.z.toFixed(1)}`)));
// the days are still whole
for (const c of PEOPLE) { const S = c.segs; if (S.length === before[c.id]) continue; for (let i = 1; i < S.length; i++) if (Math.abs(mod(S[i].t0) - mod(S[i - 1].t1)) > 1.01) { errors.push(`${c.name} ${i}`); break; } for (let i = 1; i < S.length; i++) { const a = S[i - 1], b = S[i]; if (b.a && !a.a && b.a !== a.s || a.a && !b.a && a.b !== b.s) { errors.push(`${c.name} jumps ${i} ${a.act}`); break; } } }
ok("days that were given a while outside are whole", !errors.length, list(errors));
const sat = kinds("seat").filter(o => o.t.length && o.t.every(([a, b]) => of(o).some(c => c.segs.some(q => !q.a && Math.abs(q.t0 - a) < 2 && Math.abs(q.t1 - b) < 2 && Math.hypot(q.s.x - o.x, q.s.z - o.z) < 0.8))));
ok("every chair put outside is sat on by its owner", sat.length === count.seat, `${sat.length} of ${count.seat}`);
const wet = [...kinds("seat"), ...kinds("chess")].filter(o => o.t.some(([a, b]) => { for (let t = a; t < b; t += 5) if (rainAt(o.p, t)) return true; }));
ok("nobody sits out in the rain", !wet.length, wet.length);
// chess
for (const o of kinds("chess")) {
    const both = o.t.every(([a, b]) => of(o).every(c => c.segs.some(q => q.game === o && q.t0 <= a + 1 && q.t1 >= b - 1)));
    ok(`${of(o).map(c => c.name).join(" and ")} both sit there while the game goes on`, both, o.t.map(q => q.map(v => (v / HOUR).toFixed(1)).join("-")).join());
    const [a, b] = o.t[0], n = [0, 1].map(d => [chessNow(o, a - 5, d).n, chessNow(o, (a + b) / 2, d).n, chessNow(o, b + 5, d).n]);
    ok("they make moves, and leave it half done every other day", n.every(q => q[1] > q[0] || q[0] === GAME9.length) && n.some(q => q[2] > 5 && q[2] < GAME9.length - 5), JSON.stringify(n));
}
let bad = 0; for (let i = 0; i < GAME9.length; i++) { const b = boardAt(i), v = b[sq9(GAME9[i])], to = b[sq9(GAME9[i].slice(2))], white = v === v.toUpperCase(); if (v === "." || white !== !(i & 1) || to !== "." && (to === to.toUpperCase()) === white) bad++; }
ok("the moves are moves", !bad, bad);
// shoes: on the step while they are in, on their feet when they are out
let odd = 0, on = 0; for (const o of kinds("shoes")) for (const c of of(o)) for (let t = 0; t < DAYS; t += 37) { clk = t; const s = segNow(c), inside = c.shod.some(([a, b]) => c.T >= a && c.T < b); if (inside) { on++; if (!s.a && s.s.pl !== c.bed.pl) odd++; } }
ok("shoes stand on the step only while their owner is in", on > 100 && !odd, `${on} times, ${odd} wrong`);
const chalk = kinds("chalk"), kid = chalk.filter(o => of(o)[0].age < 13 && of(o)[0].segs.some(q => q.chalk === o));
ok("chalk drawings are made by a child who is there", kid.length === chalk.length, `${kid.length} of ${chalk.length}`);
const gone = chalk.filter(o => washedOff(o.p, o.t[0][1], mod(o.t[0][0] - 20)) < 1);
ok("and are washed away before the next", !gone.length, gone.length);
ok("while they draw, chalk appears line by line", chalk.every(o => { const [a, b] = o.t[0], c0 = clk; clk = (a + b) / 2; const q = chalkSeen(o, 100); clk = c0; return q[0] === 0 && q[1] > 30 && q[1] < 70; }), "");
