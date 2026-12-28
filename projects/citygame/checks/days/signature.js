// Every kind of public floor and every shop upstairs has something one remembers it by, and the frequent kinds come in several versions.
const KNOWN = {
    lobby: "reception desk|tree with a ring seat|display model|sculpture|parcel trolley|piano", cafe: "bar|long table|booth|high table", market: "market stall", library: "reading table|bookshelf|globe|card index", gallery: "sculpture|display model|bench",
    gym: "climbing wall|boxing ring|punchbag", arcade: "dance floor|air hockey table|arcade machine", garden: "pond|pergola", pool: "hot pool|water slide", cinema: "ticket window|popcorn cart|cinema seat", works: "heat drum|great fan|flywheel", farm: "washing trough|seedling table|salad column",
};
const bare = [], sets = {}, trades = new Set(), own = new Map(), without = []; let floors = 0;
for (const b of B) for (let f = b.lo; f < b.hi; f++) {
    const [use, type] = floorType(b, f), where = `${b.name} ${f} ${type}`; if (["flat", "shared", "hotel"].includes(type)) continue;
    BUILT.clear(); buildChunk(b, f, 1); floors++; (sets[type] ??= new Set()).add([...BUILT].sort().join());
    // a slim floor is a corridor with a toilet: there is no room for more than what hangs on its walls
    if (use === "pub" && (b.poly || !oneSided(ext(b, f))) && !KNOWN[type].split("|").some((n) => BUILT.has(n))) bare.push(where);
    if (type === "shops") { const T = units(b, f).map((u, i) => tradeAt(b, f, i)); for (const t of T) { trades.add(t); if (!SOLD9[t]) without.push(`${where}: ${t}`); } if (!BUILT.has("shelf") || !BUILT.has("shop table")) without.push(where); }
}
ok("every public floor has something to know it by", floors > 300 && !bare.length, `${floors} floors, ${bare.length} ${JSON.stringify(bare.slice(0, 6))}`);
ok("no frequent kind is furnished the same way over and over", ["cafe", "office", "lobby", "studio", "works", "gym", "farm", "lab"].every((t) => sets[t].size >= 8), JSON.stringify(Object.fromEntries(Object.entries(sets).map(([t, s]) => [t, s.size]))));
ok("every trade upstairs sells goods of its own", trades.size >= 12 && !without.length, `${[...trades].join(", ")}; without: ${JSON.stringify(without.slice(0, 6))}`);
