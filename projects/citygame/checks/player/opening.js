// Shops open while people stand at their doors, and if one of the people cannot be drawn, everything else goes on.
game.eager = game.crowd = true; clk = 13 * HOUR; camera = new THREE.PerspectiveCamera(72, 1.6, 0.09, 2600); camera.rotation.order = "YXZ"; started = true;
const stand = (x, y, z) => { P.x = x; P.y = y; P.z = z; camera.position.set(x, y + 1.62, z); camera.updateMatrixWorld(); };
const tills = OUTS.filter((o) => o.staff?.pl), wrong = new Set();
let opened = 0, places = 0;
for (const o of tills.filter((_, i) => i % 10 === 0)) {
    let t = 0; while (t < 24 * HOUR && !(!isOpen(o, t) && isOpen(o, t + 5))) t += 5;
    if (t >= 24 * HOUR) continue;
    places++; clk = t - 1; const s = o.staff; stand(s.x, s.y, s.z); game.time += 5;
    const shut = new Set();
    for (let i = 0; i < 26; i++) {
        stepTime(0.4);
        try { stream(); doorsAndPeople(0.4); } catch (e) { wrong.add(e.message); }
        for (const d of TAPS) if (d.lk?.level === "closed") shut.add(d); else if (shut.delete(d)) opened++;
        for (const d of shut) for (const k of [0, 1, 2, 3]) try { tapsIn(PEOPLE[0], d.x + Math.sin(d.a + k * HPI) * 0.8, d.y, d.z + Math.cos(d.a + k * HPI) * 0.8, d.a + (k + 2) * HPI, null); } catch (e) { wrong.add(e.message); }
        for (const d of TAPS) if (!d.lk) try { tapsIn(PEOPLE[0], d.x, d.y, d.z, d.a, null); } catch (e) { wrong.add(e.message); }
    }
    for (const d of shut) if (!d.lk) opened++;
}
ok("shops open while people stand at the door", places > 5 && opened > 3 && !wrong.size, `${places} shops, ${opened} doors unlocked, ${[...wrong]}`);

// One of the people is broken: in the game the others, the doors and the lifts carry on without them.
clk = 13 * HOUR; const host = PEOPLE.find((c) => segNow(c).s?.pl.out).segs.find((q) => q.s?.pl.out && q.t0 <= 13 * HOUR && q.t1 > 13 * HOUR + 5) ?? segNow(PEOPLE.find((c) => segNow(c).s?.pl.out)); stand(host.s.x, host.s.y, host.s.z); for (let i = 0; i < 6; i++) { stepTime(0.1); stream(); doorsAndPeople(0.1); }
const before = crowdNow.seen.length, sick = crowdNow.seen.find((q) => q?.segs), said = [];
const whole = mishap; mishap = (e) => said.push(e.message); const segs = sick.segs; sick.segs = null; sick.nap = 0;
for (let i = 0; i < 3; i++) { stepTime(0.02); stream(); doorsAndPeople(0.02); }
sick.segs = segs; mishap = whole;
ok("one broken person does not stop the rest", before > 20 && said.length && crowdNow.seen.length > before * 0.7 && doorMesh.count > 0, `${before / 4} people before, ${crowdNow.seen.length / 4} after, ${said.length} times: ${said[0]}`);
