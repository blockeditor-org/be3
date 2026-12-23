// Into a quarter of the small houses and up to their top floor. 4 parts between them try all.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [n, bad] = await page.evaluate((part) => {
        const bad = [];
        let n = 0;
        HOUSES.forEach((h, i) => {
            if (i % 4 !== part) return;
            n++; H.put(h.door[0], h.y, h.door[1]); if (Math.abs(P.y - h.y) > .3) return bad.push([h.id, "stands on nothing"]); const go = (x, z) => H.go(h.F, x, z, 260), X = h.w / 2, Z = h.d / 2, N = Math.ceil(h.fh / .2), run = Math.min(.25, (h.d - 2.1) / N), z0 = -N * run / 2, s = -X + .65, a = -X + 1.6;
            if (!(h.long ? go(X - .8, 0) : go(h.w * .16, Z - .9))) return bad.push([h.id, "door"]);
            for (let f = 0; f < (h.roof === "flat" ? h.n : h.n - 1); f++) if (!((f || go(a, Z - .75)) && go(a, z0 - .45) && go(s, z0 - .45) && go(s, z0 + N * run + .35) && go(a, z0 + N * run + .35)) || Math.abs(P.y - h.y - (f + 1) * h.fh) > .12) return bad.push([h.id, "stair", f]);
        });
        return [n, bad];
    }, +part);
    ok("every house can be entered and climbed", n > 20 && !bad.length, `${n} houses ${JSON.stringify(bad)}`);
};
