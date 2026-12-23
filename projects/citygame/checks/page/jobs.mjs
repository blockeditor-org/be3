// Twenty parcels, each put down where it belongs.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [done, first] = await page.evaluate(() => {
        const first = game.done;
        for (let i = 0; i < 20; i++) { const j = game.job; P.rise = P.sit = null; [P.x, P.z] = toW(mkFrame(j.x, j.z, dropMesh.rotation.y), .6, 0); P.y = j.y; P.vx = P.vy = P.vz = 0; H.step(3); }
        return [game.done, first];
    });
    ok("every parcel is taken", done - first === 20, done - first);
};
