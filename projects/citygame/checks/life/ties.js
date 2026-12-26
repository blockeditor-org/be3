// Who lives with whom, and whether people who planned something together really do it together.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const share = (n, all) => n / Math.max(1, all), pct = v => (v * 100).toFixed(0) + " %";
ok("everybody belongs to a household", PEOPLE.every(c => c.house && c.house.who.includes(c)));
ok("no child lives without a parent", !HOUSEHOLDS.some(h => h.who.some(c => c.age < 18) && !h.who.some(c => c.as === "parent")), HOUSEHOLDS.filter(h => h.kind === "family").length + " families");
ok("children go to school and nobody else does", PEOPLE.every(c => (c.age < 18) === (c.role === "kid" && c.job.t === "pupil")));
ok("parents are old enough", HOUSEHOLDS.every(h => h.who.every(c => c.as !== "child" || c.kin && h.who.some(a => a.kin === c.kin && a.age - c.age > 17))));
ok("children have a parent's name", HOUSEHOLDS.every(h => h.who.every(c => c.as !== "child" || h.who.some(a => a.as === "parent" && a.name.split(" ")[1] === c.name.split(" ")[1]))));
ok("ties go both ways", PEOPLE.every(c => c.ties.every(t => t.c !== c && t.c.ties.some(u => u.c === c))));
const alone = PEOPLE.filter(c => !c.ties.length); ok("nearly everybody knows somebody", share(alone.length, PEOPLE.length) < .01, alone.length + " know nobody");
for (const p of PS) { const L = PEOPLE.filter(c => c.p === p), off = L.filter(c => c.why === "day off"), ill = L.filter(c => c.why === "ill"), late = L.filter(c => c.late); ok(PLAT[p].name + ": days are uneven", off.length > 5 && ill.length > 1 && late.length > 3, `${off.length} off, ${ill.length} ill, ${late.length} late, ${L.filter(c => c.role === "night").length} on nights, ${L.filter(c => c.baby).length} with a baby`); }
ok("the ill stay at home", PEOPLE.every(c => c.why !== "ill" || c.segs.every(q => q.a || q.s.pl === c.bed.pl || /food/.test(q.act))));

const kinds = {}, odd = []; let seats = 0, together2 = 0, off = 0, joint = 0; for (const d of DATES) {
  const o = kinds[d.kind] ??= [0, 0]; o[0]++; if (d.came.length === d.who.length) o[1]++; if (d.came.length < 2) continue; const S = d.came.map(c => d.S[d.who.indexOf(c)]);
  S[0].forEach((q, k) => { for (const L of S.slice(1)) { const m = L[k]; if (q.joint) { joint++; if (Math.abs(q.t0 - m.t0) > .01 || Math.abs(q.t1 - m.t1) > .01) { off++; odd.push([d.kind, d.came.map(c => c.id), k, q.t0, m.t0, q.t1, m.t1, q.R?.length].join(' ')); } } else if (!q.a && k && m.s.pose !== 2) { seats++; if (m.s !== q.s && Math.hypot(m.s.x - q.s.x, m.s.z - q.s.z) < (q.s.pl === d.came[0].bed.pl ? 6 : 4) && Math.abs(m.s.y - q.s.y) < .3) together2++; } } });
}
ok("people keep their appointments", share(DATES.filter(d => d.came.length === d.who.length).length, DATES.length) > .85, Object.entries(kinds).map(([k, v]) => `${k} ${v[1]}/${v[0]}`).join(", "));
ok("every kind of meeting happens", ["school walk", "lunch", "outing", "family outing", "friends", "supper", "visit", "sick call"].every(k => kinds[k]?.[1] > 2)); ok("they leave and arrive as one", joint > 300 && !off, `${off} of ${joint} trips ${odd.slice(0, 3)}`); ok("they sit and stand next to each other", together2 > seats * .99, `${together2} of ${seats}`);
const busy2 = DATES.filter(d => d.kind === "visit" && d.came.length > 1); ok("visitors come from another platform", busy2.every(d => new Set(d.came.map(c => c.p)).size > 1), busy2.length + "");
