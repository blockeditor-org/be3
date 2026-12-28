// Looks at one button of the lift panel all the way: it stays the button looked at, up or down, however uneven the frames.
const RIDES = 24; // at most: how many are waiting at their doors differs from day to day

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
        const seen = [], good = (r) => r.moved > 20 && !(r.seen.length === 1 && r.seen[0] === null);
        for (const [b, i] of trips) if (seen.filter(good).length < 6) seen.push(await page.evaluate(([b, i]) => ride(B.find((q) => q.id === b), i), [b, i]));
        const rode = seen.filter(good); // the others were still waiting at the doors, or their panel has a gap there
        ok(`the button looked at stays the same on the way ${way}`, rode.length >= 4 && rode.every((r) => r.seen.length === 1), `${rode.length} rides, looking at ${rode.map((r) => r.seen.join(" then "))}`);
    }
    // What hangs in and beside a lift is drawn higher than it is on the upper floors: three.js must not take it for out of view.
    const hung = await page.evaluate(() => {
        const inView = (m) => { let o = false; raised(() => { camera.updateMatrixWorld(); m.updateWorldMatrix(true, false); o = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)).intersectsObject(m); }); return o; };
        const T = B.filter((b) => b.stops && b.hi - b.lo > 9 && riseAt(...toW(b.F, 2.8, 2.6).flatMap((v, i) => (i ? [(b.hi - 2) * FH, v] : [v]))) > 2).slice(0, 12), beside = [], within = [];
        lift.riding = lift.moving = false; ride2.b = null; ride2.L = []; P.x = P.z = 0; P.y = 900; frame(.016); // out of the last lift
        for (const b of T) {
            const f = b.hi - 2, [x, y, z] = landingAt(b, f); P.sit = P.rise = P.train = null; P.vx = P.vy = P.vz = P.eye = 0; P.in = b; P.x = x - Math.sin(b.a) * 1.2; P.z = z - Math.cos(b.a) * 1.2; P.y = f * FH + .05; P.yaw = b.a + Math.PI; P.pitch = 0; for (let k = 0; k < 12; k++) frame(.016);
            { const l = [...LANDS.at.values()].find((l) => l.k === b && l.f === f && l.m.visible); beside.push(!!l && inView(l.m.children[0]) || `${b.name} ${f}: ${l ? "out of view" : "not lit"}, standing at ${toL(b.F, P.x, P.z).map((v) => v.toFixed(1))}, floor ${(P.y / FH).toFixed(1)}`); }
            carMesh.position.y = f * FH; lift.y = f * FH; lift.b = b; lift.riding = true; const [u, v] = toW(b.F, 2.8, 2.6); carMesh.position.set(u, f * FH, v); carMesh.rotation.y = b.a; carMesh.updateMatrixWorld(true); camera.position.set(u, f * FH + 1.62, v); camera.rotation.set(0, b.a + HPI, 0); within.push(inView(disp.liftMesh)); lift.riding = false; ride2.b = null; ride2.L = [];
        }
        return { beside, within };
    });
    ok("the panel beside the lift is in view on high floors", hung.beside.length > 3 && hung.beside.every((q) => q === true), hung.beside);
    ok("the panel in the lift is in view on high floors", hung.within.length > 3 && hung.within.every(Boolean), hung.within);
    const dot = await page.evaluate(() => {
        let held = true; Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => (held ? $("#v") : null) }); const at = () => { frame(.016); return !$("#aim").hidden; }, o = [at()];
        toggleMap(); o.push(at()); toggleMap(); held = false; o.push(at()); held = true; pause(); o.push(!$("#aim").hidden); resume(false); o.push(at()); return o;
    });
    ok("the crosshair is there while the mouse looks around, and not over the map or the menu", JSON.stringify(dot) === "[true,false,false,false,true]", dot);
};
