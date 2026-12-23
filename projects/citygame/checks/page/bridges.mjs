// Over every skybridge, and through every roofed alley both ways.
import { walking } from "../walking.mjs";

export default async (page, ok, { part = 0 }) => {
    await page.evaluate(walking);
    const [n, bad] = await page.evaluate((part) => {
        const bad = [];
        let n = 0;
        const W = mkFrame(0, 0, 0), out = (A, k) => [A.x - Math.sin(A.n) * k, A.z - Math.cos(A.n) * k];
        for (const q of BRIDGES) { n++; const [x, z] = out(q.A, .9); H.put(x, q.A.f * FH, z); const over = H.go(W, ...q.a, 200, .2) && H.go(W, ...q.b, 900, .2) && H.go(W, ...out(q.Z, .9), 200, .2); if (!over || Math.abs(P.y - q.Z.f * FH) > .35) bad.push([q.style, q.n, q.Z.b.name, q.Z.f]); }
        for (const c of PASS) for (const L of [c.S, [...c.S].reverse()]) { n++; const mid = q => { const k = (q.r - q.l) / 2; return [q.x + c.uz * k, q.z - c.ux * k]; }, [x, z] = mid(L[0]); H.put(x, c.y, z, 5); if (!L.slice(1).every(q => H.go(W, ...mid(q), 90, .35))) bad.push([c.name]); }
        return [n, bad];
    }, +part);
    ok("every bridge and alley can be walked", n > 100 && !bad.length, `${n} ways ${JSON.stringify(bad.slice(0, 8))}`);
};
