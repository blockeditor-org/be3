// Rides along with 1,500 lift journeys the residents make: the car takes the player with it, wherever it goes and however fast time runs.
const T = [...B.flatMap(carsOf), ...CAGES].filter(b => b.stops && b.stops.length > 40), lost = []; let tried = 0, jumps = 0;
for (let r = 0; tried < 1500 && r < 90; r++) for (const b of T) {
    const i = (r * 17 + b.id * 5 + 20) % (b.stops.length - 3), s = b.stops[i]; if (!(s.lit || []).length) continue;
    clk = mod(s.a + 1); P.in = b.cage ? null : towerOf(b); takeOver(b); lift.riding = false; [P.x, P.z] = toW(b.F, 2.8 + b.dx, 2.8); P.y = s.f * FH + .05; tried++; const fast = r % 3 === 2 ? 8 : 1; let y = null;
    for (let k = 0; k < 60 * 90 / fast; k++) { clk = mod(clk + fast / 60); stepLift(1 / 60); if (k > 3) { if (!lift.riding) { lost.push([b.name, +(P.y / FH).toFixed(1), +(lift.y / FH).toFixed(1)]); break; } if (y !== null && Math.abs(lift.y - y) > .2 * fast) jumps++; } y = lift.y; }
}
ok("no car leaves you behind", tried >= 1500 && !lost.length, `${tried} rides, lost ${lost.length} ${JSON.stringify(lost.slice(0, 5))}`);
ok("no car jumps", !jumps, jumps);
