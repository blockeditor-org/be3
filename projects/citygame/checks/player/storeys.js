// A storey furnished bit by bit, while others are being furnished in between, is the same as one furnished in one go.
const mine = new Mesher(9999), yours = new Mesher(9999), all = [];
for (const b of B) for (let f = b.lo; f <= b.hi; f++) all.push([b, f]);
const leave = (c) => { chainRooms(c.b.rooms[c.f], 0, 0, []); freeRooms.push(...c.rooms.filter(Boolean)); };
const text = (c) => JSON.stringify([c.col.map((q) => q.slice(0, 6)), c.spots.map((s) => [s.x, s.y, s.z, s.k]), c.doors.map((d) => [d.x, d.y, d.z, d.a, d.w])]);
const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
const bad = [];
let other = null, at = 0, n = 0, bits = 0;
for (let i = 3; i < all.length; i += 7) {
    const [b, f] = all[i], whole = buildChunk(b, f); leave(whole); const next = slowChunk(b, f, mine); let c = null;
    while (!c) {
        c = next(); bits++; if (!other) { const [b2, f2] = all[(at += 11) % all.length]; other = slowChunk(b2, f2, yours); }
        const o = other(); if (o) { leave(o); other = null; }
    }
    n++; const A = whole.mesh.geometry.attributes, Z = c.mesh.geometry.attributes; leave(c);
    if (!["position", "anrm", "acol"].every((k) => same(A[k].array, Z[k].array)) || text(whole) !== text(c)) bad.push([b.name, f, floorType(b, f)[1]]);
}
ok("a storey furnished bit by bit is the same as in one go", n > 150 && bits > 5 * n && !bad.length, `${n} storeys in ${bits} bits ${JSON.stringify(bad.slice(0, 8))}`);
