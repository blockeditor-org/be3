// The player's checks: everybody at home and out, one player, and H to move them as the keys would. No crowd unless a check asks for it.
census(); for (const p of PS) buildNet(p); seatSlots(); populate(); settleTraces(g => new THREE.Mesh(g));
scene = new THREE.Scene(); camera = new THREE.PerspectiveCamera(72, 1, .09, 2600); camera.rotation.order = "YXZ"; started = true;
{ S = signSink(); C = []; makeTrains(); extras(); respawn(0); newJob(true); game.crowd = false; }
const frame = (dt) => { stepTime(dt); stepPlayer(dt); stepAround(dt); };
const H = {};
H.keys = (o) => { for (const k in keys) keys[k] = 0; Object.assign(keys, o); };
H.step = (n) => { for (let i = 0; i < n; i++) frame(1 / 60); };
H.put = (x, y, z, n = 20) => { P.sit = P.rise = null; [P.x, P.y, P.z] = [x, y + 0.05, z]; P.vx = P.vy = P.vz = P.eye = 0; H.keys({}); H.step(n); };
H.in = (F, lx, lz, y, n) => { const [x, z] = toW(F, lx, lz); H.put(x, y, z, n); };
// Walks straight to a point of frame F, opening locked doors by hand unless `hands` is false; false if something is in the way.
H.go = (F, lx, lz, n = 400, near = 0.12, hands = true) => {
    for (let k = 0; k < n; k++) {
        const [x, z] = toL(F, P.x, P.z), dx = lx - x, dz = lz - z;
        if (Math.hypot(dx, dz) < near) { H.keys({}); return true; }
        P.yaw = Math.atan2(-(dx * F.c + dz * F.s), -(-dx * F.s + dz * F.c));
        if (atDoor && hands) openDoor();
        H.keys({ KeyW: 1 }); frame(1 / 60);
    }
    H.keys({}); return false;
};
