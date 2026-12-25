// Into every room of a seventh of the private floors, from the corridor; `part` of 3 of them.
const bad = [];
let n = 0;
for (const b of B) for (let f = b.lo; f < b.hi; f++) {
    if ((f + b.id) % 7 || (f + b.id) / 7 % 3 !== +values.part || floorType(b, f)[0] !== "priv") continue;
    for (const u of units(b, f)) { n++; const s = u.r === 2 ? -1 : 1; H.in(b.F, u.dx * s, 0, f * FH); if (!H.go(b.F, u.dx * s, 2.7 * s, 150)) bad.push([b.name, f, u.letter, floorType(b, f)[1]]); }
}
ok("every room can be entered", n > 100 && !bad.length, `${n} rooms ${JSON.stringify(bad.slice(0, 8))}`);
