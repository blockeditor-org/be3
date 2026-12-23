// In through a third of the doors that lead to streets, decks and bridges. 3 parts between them try all.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [n, bad] = await page.evaluate((part) => {
        const bad = [];
        let n = 0;
        for (const b of B) for (let f = b.g; f < b.hi; f++) for (const d of openings(b, f)) {
            if ((f + b.id) % 3 !== part) continue;
            n++; const s = Math.sin(d.a), c = Math.cos(d.a); H.in(b.F, d.x + s * .9, d.z + c * .9, f * FH);
            if (Math.abs(P.y - f * FH) > .4) bad.push(["no floor outside", b.name, f, d.to]); else if (!H.go(b.F, d.x - s, d.z - c, 120)) bad.push([b.name, f, d.to, floorType(b, f)[1]]);
        }
        return [n, bad];
    }, +part);
    ok("every door lets you in", n > 100 && !bad.length, `${n} doors ${JSON.stringify(bad.slice(0, 8))}`);
};
