// Twenty parcels, each put down where it belongs.
newJob(true);
for (let i = 0; i < 20; i++) { const j = game.job; P.rise = P.sit = null; [P.x, P.z] = toW(mkFrame(j.x, j.z, dropMesh.rotation.y), .6, 0); P.y = j.y; P.vx = P.vy = P.vz = 0; H.step(3); }
ok("every parcel is taken", game.done === 20, game.done);
