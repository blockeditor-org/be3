// Looks at one button of the lift panel all the way: it stays the button looked at, up or down, however uneven the frames.
const RIDES = 10;

export default async (page, ok) => {
    await page.evaluate(() => {
        document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; post.render = () => {}; game.crowd = false;
        /** The player gets in for a trip the residents make and looks at the panel. Which buttons were lit up under the crosshair? */
        window.ride = (b, i) => {
            clk = mod(b.stops[i].a + 1); ride2.b = null; ride2.L = []; ride2.me = false; ride2.t = undefined; ride2.want.clear(); P.sit = P.rise = P.train = null; P.in = b; [P.x, P.z] = toW(b.F, 2.8, 2.8); P.y = b.stops[i].f * FH + .05; P.vx = P.vy = P.vz = P.eye = 0;
            const seen = new Set(); let moved = 0, first = null;
            for (let k = 0; k < 400 && moved < 80; k++) {
                const y = lift.y; frame(k % 3 ? .012 : .03); if (!lift.riding) { if (k > 30) break; continue; }
                if (first === null) { if (k > 5) { carMesh.updateMatrixWorld(true); const m = new THREE.Vector3(.2, -.1, 0).applyMatrix4(disp.liftMesh.matrixWorld).sub(camera.position); P.yaw = Math.atan2(-m.x, -m.z); P.pitch = Math.atan2(m.y, Math.hypot(m.x, m.z)); first = k; } continue; }
                if (k > first + 2 && Math.abs(lift.y - y) > .01) { moved++; seen.add(hover); }
            }
            return { moved, seen: [...seen] };
        };
    });
    for (const way of ["up", "down"]) {
        const trips = await page.evaluate(([way, rides]) => B.flatMap((b) => { const i = (b.stops || []).findIndex((s, i) => i > 20 && (s.lit || []).length && b.stops[i + 1] && (way === "up" ? b.stops[i + 1].f - s.f > 2 : s.f - b.stops[i + 1].f > 2)); return i < 0 ? [] : [[b.id, i]]; }).slice(0, rides), [way, RIDES]);
        // One ride a call, so that the browser can clear up between them.
        const seen = [];
        for (const [b, i] of trips) seen.push(await page.evaluate(([b, i]) => ride(B.find((q) => q.id === b), i), [b, i]));
        const rode = seen.filter((r) => r.moved > 20); // the others were still waiting at the doors
        ok(`the button looked at stays the same on the way ${way}`, rode.length >= 4 && rode.every((r) => r.seen.length === 1 && r.seen[0] !== null), `${rode.length} rides, looking at ${rode.map((r) => r.seen.join(" then "))}`);
    }
};
