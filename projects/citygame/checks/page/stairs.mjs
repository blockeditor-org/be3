// Every ninth tower, from its lowest floor to its roof on foot. 9 parts between them climb all.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [n, bad] = await page.evaluate((part) => {
        const bad = [];
        let n = 0;
        for (const b of B.filter((_, i) => i % 9 === part)) {
            n++; H.in(b.F, -3.4, 0, b.lo * FH);
            let f = b.lo; for (; f < b.hi; f++) if (!(H.go(b.F, -3.4, 3.3) && H.go(b.F, .7, 3.3) && H.go(b.F, .7, 1.85) && H.go(b.F, -3.4, 1.85))) break;
            if (f < b.hi || Math.abs(P.y - b.hi * FH) > .3) bad.push([b.name, f, +(P.y / FH).toFixed(2)]);
        }
        return [n, bad];
    }, +part);
    ok("every stair leads up to the roof", n > 0 && !bad.length, `${n} towers ${JSON.stringify(bad)}`);
};
