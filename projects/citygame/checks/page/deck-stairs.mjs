// Up and down half of the stair towers between the street and the decks. 2 parts between them try all.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [n, bad] = await page.evaluate((part) => {
        const bad = [];
        let n = 0;
        STEPS.forEach((s, i) => {
            if (i % 2 !== part) return;
            n++; H.in(s.F, 0, -3.6, s.y0, 15); const N = Math.round((s.y1 - s.y0) / 4), go = (...L) => L.every(([x, z]) => H.go(s.F, x, z, 300, .14)); let good = Math.abs(P.y - s.y0) < .1;
            for (let k = 0; k < N && good; k++) good = go([-.8, -2.1], [-.8, 2.1], [.8, 2.1], [.8, -2.1]); if (!good || !go([.4, -3.6]) || Math.abs(P.y - s.y1) > .1) return bad.push(["up", s.u.name, +P.y.toFixed(2)]);
            for (let k = 0; k < N && good; k++) good = go([.8, -2.1], [.8, 2.1], [-.8, 2.1], [-.8, -2.1]); if (!good || Math.abs(P.y - s.y0) > .1) bad.push(["down", s.u.name, +P.y.toFixed(2)]);
        });
        return [n, bad];
    }, +part);
    ok("every deck stair leads up and down", n > 0 && !bad.length, `${n} stairs ${JSON.stringify(bad)}`);
};
