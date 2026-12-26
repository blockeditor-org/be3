// Forty parcels, each put down where it belongs, in rooms and on doorsteps.
newJob(true);
let steps = 0;
const bad = [];
for (let i = 0; i < 40; i++) {
    const j = game.job;
    P.rise = P.sit = null;
    if (j.h) {
        steps++;
        H.put(j.h.door[0], j.h.y, j.h.door[1], 5);
        if (game.job === j) H.go(mkFrame(0, 0, 0), j.x, j.z, 60, 0.7);
    } else { [P.x, P.z] = toW(mkFrame(j.x, j.z, dropMesh.rotation.y), 0.6, 0); P.y = j.y; P.vx = P.vy = P.vz = 0; H.step(3); }
    if (game.job === j) { bad.push(j.h ? adrH(j.h) : j.b.name); newJob(); }
}
ok("every parcel is taken", game.done + bad.length === 40 && !bad.length, `${game.done} ${JSON.stringify(bad)}`);
ok("some of them go to small houses", steps > 3, steps);
