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
    // Look at one button of the panel all the way: the button looked at stays the same, up or down, however uneven the frames.
    const q = await page.evaluate(() => {
        const moved = { up: 0, down: 0 }, slips = [];
        for (const b of B.filter(b => b.stops && b.stops.length > 40)) for (let i = 20; i < b.stops.length - 3 && Math.min(moved.up, moved.down) < 400; i += 11) {
            const s = b.stops[i]; if (!(s.lit || []).length) continue;
            clk = mod(s.a + 1); ride2.b = null; ride2.L = []; ride2.me = false; ride2.t = undefined; ride2.want.clear(); P.sit = P.rise = P.train = null; P.in = b; [P.x, P.z] = toW(b.F, 2.8, 2.8); P.y = s.f * FH + .05; P.vx = P.vy = P.vz = P.eye = 0;
            let first = null; const seen = new Set();
            for (let k = 0; k < 600; k++) {
                const y = lift.y; frame(k % 3 ? .012 : .03); if (!lift.riding) { if (k > 30) break; continue; }
                if (first === null && k > 5) { carMesh.updateMatrixWorld(true); const m = new THREE.Vector3(.2, -.1, 0).applyMatrix4(disp.liftMesh.matrixWorld).sub(camera.position); P.yaw = Math.atan2(-m.x, -m.z); P.pitch = Math.atan2(m.y, Math.hypot(m.x, m.z)); first = k; continue; }
                if (first === null || k < first + 3) continue;
                if (Math.abs(lift.y - y) > .01) { moved[lift.y > y ? "up" : "down"]++; seen.add(hover); }
            }
            if (seen.size > 1 || seen.has(null)) slips.push([b.name, ...seen]);
        }
        return { moved, slips };
    });
    ok("the button looked at stays the same on the way", q.moved.up >= 400 && q.moved.down >= 400 && !q.slips.length, `${JSON.stringify(q.moved)} frames, slips ${q.slips.length} ${JSON.stringify(q.slips.slice(0, 4))}`);
};
