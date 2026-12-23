// What one sees indoors, as city/faces.js has it for the outdoors: the rooms of every floor of the towers of platform `part`,
// together with the walls around them.
const p = +values.part, { name } = PLAT[p], r = rng(3), at = (q) => q.map((v) => v.toFixed(2)).join(), both = [], behind = [], flipped = [], glow = new Map(), through = [];
const shell = MESHES.filter((q) => q[1] === "main").map(([m]) => { m.updateMatrix(); m.geometry.computeBoundingBox(); return [m, m.geometry.boundingBox.clone().applyMatrix4(m.matrix)]; });
let floors = 0, rays = 0, sum = 0, looks = 0;
for (const b of B) {
    if (b.p !== p) continue;
    const chunks = []; for (let f = b.lo; f <= b.hi; f++) chunks.push(buildChunk(b, f)); const rooms = chunks.map((c) => c.mesh);
    const R = b.rad + 2, box = [b.x - R, b.lo * FH - 0.5, b.z - R, b.x + R, b.hi * FH + 5, b.z + R], round = shell.filter(([, q]) => q.max.x > box[0] && q.min.x < box[3] && q.max.z > box[2] && q.min.z < box[5]).map((q) => q[0]);
    const soup = new Soup([...rooms, ...round], box, 1.5), what = (i) => `${soup.name(i)} m${soup.mat(i)}`, mine = (q) => soup.of[q.i] < rooms.length || soup.of[q.j] < rooms.length || (q.at[1] < b.hi * FH - 0.1 && sdPoly(footAt(b, clamp(Math.floor(q.at[1] / FH + 0.05), b.lo, b.hi - 1)), q.at[0], q.at[2]) < -0.12);
    floors += rooms.length;
    for (const q of soup.fights()) if (mine(q)) { sum += q.area; both.push([q.area, `${b.name}: ${what(q.i)} and ${what(q.j)}`, at(q.at)]); }
    for (const q of soup.pierced()) if (mine(q)) through.push([`${q.name} through ${q.by}`, `${b.name} ${at(q.at)} by ${q.d.toFixed(2)}`]);
    for (const i of soup.flip) flipped.push(`${b.name}: ${what(i)}`);
    // with the lights of one room off, all of it is dark: whatever one sees within it has its light and not that of the storey
    for (let f = b.lo; f < b.hi; f++) for (const id of chunks[f - b.lo].rooms.slice(floorType(b, f)[0] === "priv" ? 2 : 1)) {
        const D = roomData.subarray(id * 12, id * 12 + 8), u = lerp(D[0], D[4], 0.5), w = lerp(D[2], D[6], 0.5), [x, z] = toW(b.F, u, w), e = [x, f * FH + 1.9, z];
        if (!id || lightAt(b.rooms[f], u, e[1], w) !== id || sdPoly(footAt(b, f), x, z) > -0.5) continue;
        for (let k = 0; k < 40; k++) {
            const y = r() * 1.6 - 0.8, a = r() * 6.283, s = Math.sqrt(1 - y * y), v = [Math.cos(a) * s, y, Math.sin(a) * s], h = soup.ray(e, v, 12);
            if (!h || h[2]) continue;
            const q = e.map((c, j) => c + v[j] * h[0]), N = [0, 1, 2].map((j) => soup.N[h[1] * 3 + j] * 0.12), [m, o] = toL(b.F, q[0] + N[0], q[2] + N[2]);
            if (m < D[0] || m > D[4] || o < D[2] || o > D[6] || q[1] + N[1] > D[5] || q[1] + N[1] < D[1]) continue; // out of the door or the window
            looks++; const to = lightAt(Math.floor(soup.look[h[1]] / 4294967296), m, q[1] + N[1], o);
            const { rooms: R3, unit } = chunks[f - b.lo], want = lightAt(b.rooms[f], m, q[1] + N[1], o);
            if (to && to !== want && to !== R3[0] && !(unit[to] >= 0 && unit[to] === unit[want])) { const w2 = `${floorType(b, f)[1]} ${what(h[1])}`, g = glow.get(w2) || glow.set(w2, [0, `${b.name} floor ${f} ${at(q)}`]).get(w2); g[0]++; }
        }
    }
    for (let f = b.lo; f < b.hi; f++) for (let n = 0; n < 6; n++) {
        const [x0, z0, x1, z1] = ext(b, f), [x, z] = toW(b.F, lerp(x0, x1, r()), lerp(z0, z1, r())), e = [x, f * FH + 1.62, z], back = [];
        if (sdPoly(footAt(b, f), x, z) > -0.8) continue;
        for (let k = 0; k < 80; k++) { const y = r() * 2 - 1, a = r() * 6.283, s = Math.sqrt(1 - y * y), v = [Math.cos(a) * s, y, Math.sin(a) * s], h = soup.ray(e, v, 30); rays++; if (h && h[2]) back.push([`${b.name}: ${what(h[1])}`, `${at(e.map((c, j) => c + v[j] * h[0]))} from ${at(e)}`]); }
        if (back.length < 24) behind.push(...back); // more than that, and the eye itself is in a wall or a cupboard
    }
    for (const c of chunks) freeRooms.push(...c.rooms.filter(Boolean));
}
const big = both.filter((q) => q[0] > 0.06).sort((a, b) => b[0] - a[0]);
ok(`${name}: no surface lies in another`, floors > 200 && !big.length && sum < 3, `${sum.toFixed(2)} m² in ${both.length} places on ${floors} floors${big.slice(0, +(values.top || 6)).map(([a, k, q]) => `; ${a.toFixed(2)} m² ${k} at ${q}`).join("")}`);
ok(`${name}: every face is lit from the side it is seen from`, !flipped.length, tally(flipped, (q) => q, (q) => q).slice(0, 6));
ok(`${name}: nobody sees a face from behind`, rays > 5e4 && behind.length < rays * 1e-3, `${behind.length} of ${rays} looks${tally(behind, (q) => q[0], (q) => q[1]).slice(0, 6).map((t) => `; ${t}`).join("")}`);
const wrong = [...glow.values()].reduce((n, g) => n + g[0], 0);
ok(`${name}: a room with its lights off is dark all round`, looks > 5000 && wrong < looks * 2e-3, `${wrong} of ${looks} looks${[...glow].sort((a, b) => b[1][0] - a[1][0]).slice(0, 8).map(([k, [n, q]]) => `; ${n} x ${k} at ${q}`).join("")}`);
ok(`${name}: no piece of furniture runs through another or through a wall`, !through.length, `${through.length}${tally(through, (q) => q[0], (q) => q[1]).slice(0, +(values.top || 6)).map((t) => `; ${t}`).join("")}`);
