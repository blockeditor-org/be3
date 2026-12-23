// Rides along with 1,500 lift journeys the residents make: the car takes the player with it, wherever it goes and however fast time runs.
export default async (page, ok) => {
    const r = await page.evaluate(() => {
        document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {}; const T = B.filter(b => b.stops && b.stops.length > 40), lost = []; let tried = 0, jumps = 0;
        for (let r = 0; tried < 1500 && r < 90; r++) for (const b of T) {
            const i = (r * 17 + b.id * 5 + 20) % (b.stops.length - 3), s = b.stops[i]; if (!(s.lit || []).length) continue;
            clk = mod(s.a + 1); ride2.b = null; ride2.L = []; ride2.me = false; ride2.t = undefined; ride2.want.clear(); P.in = b; [P.x, P.z] = toW(b.F, 2.8, 2.8); P.y = s.f * FH + .05; tried++; const fast = r % 3 === 2 ? 8 : 1; let y = null;
            for (let k = 0; k < 60 * 90 / fast; k++) { clk = mod(clk + fast / 60); stepLift(1 / 60); if (k > 3) { if (!lift.riding) { lost.push([b.name, +(P.y / FH).toFixed(1), +(lift.y / FH).toFixed(1)]); break; } if (y !== null && Math.abs(lift.y - y) > .2 * fast) jumps++; } y = lift.y; }
        }
        return { tried, lost, jumps };
    });
    ok("no car leaves you behind", r.tried >= 1500 && !r.lost.length, `${r.tried} rides, lost ${r.lost.length} ${JSON.stringify(r.lost.slice(0, 5))}`);
    ok("no car jumps", !r.jumps, r.jumps);
};
