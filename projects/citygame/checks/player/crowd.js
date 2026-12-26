// Watches the people in a busy lobby for a minute and a half at the morning rush: nobody moves further in a frame than walking or a lift explains.
game.crowd = true;
const b = B.filter(b => b.stops).sort((a, b) => b.stops.length - a.stops.length)[2], [x, z] = toW(b.F, 2.8, 0), last = new Map(), far = []; let seen = 0, most = 0;
P.sit = P.rise = null; P.x = x; P.z = z; P.y = b.g * FH + .05; clk = 8 * HOUR; for (let k = 0; k < 30; k++) frame(1 / 60);
for (let k = 0; k < 5400; k++) { P.x = x; P.z = z; P.vx = P.vz = 0; frame(1 / 60); const S = crowdNow.seen, now = []; for (let i = 0; i < S.length; i += 4) { const o = last.get(S[i]); now.push([S[i], [S[i + 1], S[i + 2], S[i + 3]]]); if (!o) continue; seen++; const d = Math.hypot(S[i + 1] - o[0], S[i + 2] - o[1], S[i + 3] - o[2]); if (d > most) most = d; if (d > 2.5) far.push([S[i].name, S[i].segs[S[i].i].act || "on the way", +d.toFixed(1)]); } last.clear(); for (const [c, v] of now) last.set(c, v); }
ok("nobody teleports", seen > 1e5 && !far.length, `${seen} steps seen, longest ${most.toFixed(2)} m ${JSON.stringify(far.slice(0, 5))}`);
