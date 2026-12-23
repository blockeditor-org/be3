// Backs into seats of every kind of room, on two floors each, and gets up again.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [L, no] = await page.evaluate(() => {
        const L = [], kinds = {}, no = [];
        for (const b of B) for (let f = b.g; f < b.hi; f++) {
            const t = floorType(b, f)[1]; if (kinds[t] > 1) continue; kinds[t] = (kinds[t] || 0) + 1; H.in(b.F, -1, 0, f * FH); let n = 0, sat = 0, up = 0, jump = 0;
            for (const s of (ensure(b, f).spots.seats || []).filter((_, i) => i % 5 === 0).slice(0, 8)) {
                if (s.taken || seatTaken(s)) continue; P.x = s.x + Math.sin(s.yaw) * .95; P.z = s.z + Math.cos(s.yaw) * .95; P.y = f * FH + .05; P.vx = P.vy = P.vz = 0; P.sit = null; H.keys({}); gather(); if (hit(P.x, P.y, P.z) > -1e8) continue; H.step(10); n++;
                P.yaw = s.yaw + Math.PI; H.keys({ KeyS: 1 }); H.step(60); if (!P.sit) { const [u, v] = toL(b.F, s.x, s.z), d = Math.hypot(P.x - s.x, P.z - s.z); no.push([b.name, f, t, +u.toFixed(1), +v.toFixed(1), +d.toFixed(2), +(s.y - P.y).toFixed(2)]); continue; } sat++; H.keys({}); H.step(20); let y = camera.position.y, x = P.x, z = P.z; H.keys({ KeyW: 1 });
                for (let i = 0; i < 60; i++) { if (i > 5) H.keys({}); frame(1 / 60); jump = Math.max(jump, Math.hypot(camera.position.y - y, P.x - x, P.z - z)); y = camera.position.y; x = P.x; z = P.z; } if (!P.sit && !P.rise && hit(P.x, P.y + .01, P.z) < -1e8 && Math.abs(P.y - f * FH) < .6) up++;
            }
            L.push([t, n, sat, up, +jump.toFixed(2)]);
        }
        return [L, no];
    });
    const sum = (k) => L.reduce((s, r) => s + r[k], 0);
    ok("free seats can be sat on", sum(1) > 15 && sum(2) > sum(1) * .85, `${sum(2)} of ${sum(1)}, not ${JSON.stringify(no)}`);
    ok("and left again", sum(3) === sum(2), JSON.stringify(L.filter((r) => r[3] !== r[2])));
    ok("without the view jumping", Math.max(...L.map((r) => r[4])) < .2, Math.max(...L.map((r) => r[4])));
};
