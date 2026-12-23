// Every ninth tower, from its lowest floor to its roof on foot. 9 parts between them climb all.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const towers = await page.evaluate((part) => B.map((_, i) => i).filter((i) => i % 9 === part), +part);
    const bad = [];
    for (const i of towers) {
        // A call of its own for each, so that the browser frees the floors of the last.
        const stuck = await page.evaluate((i) => {
            const b = B[i]; H.in(b.F, -3.4, 0, b.lo * FH);
            let f = b.lo; for (; f < b.hi; f++) if (!(H.go(b.F, -3.4, 3.3) && H.go(b.F, .7, 3.3) && H.go(b.F, .7, 1.85) && H.go(b.F, -3.4, 1.85))) break;
            return f < b.hi || Math.abs(P.y - b.hi * FH) > .3 ? [b.name, f, +(P.y / FH).toFixed(2)] : null;
        }, i);
        if (stuck) bad.push(stuck);
    }
    ok("every stair leads up to the roof", towers.length > 0 && !bad.length, `${towers.length} towers ${JSON.stringify(bad)}`);
};
