// Looks at one button of the lift panel all the way: it stays the button looked at, up or down, however uneven the frames.
export default async (page, ok) => {
    const q = await page.evaluate(() => {
        document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {};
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
