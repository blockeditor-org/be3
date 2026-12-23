// From one platform to the other: waits, gets in, rides, gets off, and has a seat for the way back.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const r = await page.evaluate(() => {
        const r = {}, tr = trains[0], open = (left = 0) => { let t = 0; while (!(tr.open === 1 && tr.s.left > left) && t++ < 9000) frame(1 / 60); };
        H.put(-256, 12, 5); open(); P.x = tr.x + 3.9; H.step(5); P.yaw = 0; H.keys({ KeyW: 1 }); H.step(70); H.keys({}); r.on = !!P.train; const x0 = P.x; r.shake = 0; for (let i = 0; i < 60 * 38; i++) { frame(1 / 60); r.shake = Math.max(r.shake, Math.abs(P.y - 12)); } r.ridden = Math.abs(P.x - x0); open(); P.yaw = Math.PI; H.keys({ KeyW: 1 }); H.step(80); H.keys({}); r.off = !P.train;
        open(8); P.y = 12.05; P.vy = 0; P.x = tr.x + .42; P.z = 1.2; H.step(6); const free = [...seatsNear()].filter(s => s.t === tr && !(TRAIN.occ?.[tr.k][s.si] >= crowdNow.tick - 1))[0]; P.x = free.x + Math.sin(free.yaw) * .7; P.z = free.z + Math.cos(free.yaw) * .7; P.yaw = free.yaw + Math.PI; H.step(3); H.keys({ KeyS: 1 }); H.step(90); H.keys({}); r.sits = !!P.sit; H.step(60 * 34); r.stays = !!P.sit && !!P.train; H.keys({ KeyW: 1 }); H.step(12); H.keys({}); H.step(50); r.up = !P.sit;
        return r;
    });
    ok("the train takes you across", r.on && r.ridden > 300 && r.off && r.shake < .3, r);
    ok("its seats hold you on the way", r.sits && r.stays && r.up, r);
};
