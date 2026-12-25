// Homes: some stand empty, everybody's name is by their door, and nothing on the walls stands in the way.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
const homesOf = (type) => B.flatMap(b => Array.from({ length: b.hi - b.lo }, (_, i) => b.lo + i).filter(f => floorType(b, f)[1] === type).flatMap(f => units(b, f).map((u, i) => ({ b, f, u, i }))));
const rooms = homesOf("flat"), together = homesOf("shared");
const empty = rooms.filter(q => vacant(q.b, q.f, q.i));
ok("some flats are to let, most are not", empty.length / rooms.length > 0.03 && empty.length / rooms.length < 0.12, `${empty.length} of ${rooms.length}`);
ok("nobody lives in an empty flat", empty.every(q => !tenants(q.b, q.f, q.i).length), "");
ok("nor is the player's own one to let", !HOME || !vacant(HOME.b, HOME.f, HOME.u), HOME?.sign);
const old = B.filter(b => b.seg).map(b => b.seg[0].m >> 5);
ok("buildings are of all ages", old.some(k => k < 2) && old.some(k => k > 4), old.join(""));
ok("painters hang from a few towers", B.filter(b => b.hung).length > 2, B.filter(b => b.hung).map(b => b.name).join());
let homes = 0, named = 0, coats = 0, things = 0, blocked = 0;
const floors = [...new Set([...rooms, ...together].map(q => q.b.id * 64 + q.f + 16))].filter((k, i) => i % 9 === 0);
for (const k of floors) {
    const b = B[k >> 6], f = (k & 63) - 16, dry = placeOf.get(k).slots, chunk = buildChunk(b, f), marks = chunk.mesh.geometry.userData.marks.filter((_, i) => i % 3 === 2), names = chunk.sign?.geometry.userData.names || [];
    if (chunk.spots.length !== dry.length) blocked++;
    units(b, f).forEach((u, i) => { if (tenants(b, f, i).length) homes++; });
    named += names.filter(n => n?.startsWith("name by the door")).length; coats += new Set(chunk.mesh.geometry.userData.marks.filter((_, i, a) => i % 3 === 1 && a[i + 1] === "coats and shoes")).size + dry.filter(s => s.k === "coat").length; things += marks.filter(n => /things|drawings|photographs/.test(n || "")).length;
}
ok("a floor is furnished as it was planned", !blocked, `${blocked} of ${floors.length} differ`);
ok("there is a name by every door", named >= homes, `${named} names, ${homes} homes`);
ok("most homes have a place for coats", coats > homes * 0.6, `${coats} of ${homes}`);
ok("and things of their own on the walls", things > homes * 0.9, `${things} in ${homes}`);
