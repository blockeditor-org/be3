// Every fifteenth tower, from its lowest floor to its roof on foot. 15 parts between them climb all.
const part = +values.part, bad = [];
let n = 0;
for (const b of B.filter((_, i) => i % 15 === part)) {
    n++; H.in(b.F, -3.4, 0, b.lo * FH);
    let f = b.lo; for (; f < b.hi; f++) if (!(H.go(b.F, -3.4, 3.3) && H.go(b.F, .7, 3.3) && H.go(b.F, .7, 1.85) && H.go(b.F, -3.4, 1.85))) break;
    if (f < b.hi || Math.abs(P.y - b.hi * FH) > .3) bad.push([b.name, f, +(P.y / FH).toFixed(2)]);
}
ok("every stair leads up to the roof", n > 0 && !bad.length, `${n} towers ${JSON.stringify(bad)}`);

// From the stairs onto a floor that is not for everybody it takes a card; back out to the stairs it never does.
const open = [], shut = [], stuck = [];
let locked = 0;
for (const b of B.filter((_, i) => i % 15 === part)) for (let f = b.lo; f <= b.hi; f++) {
    const d = ensure(b, f)?.doors.find((o) => o.stair), closed = levelOf(b, f) !== "open";
    if (!!d !== closed) (closed ? open : shut).push([b.name, f]);
    if (!d) continue;
    locked++; if (d.lock.own) d.lock = { ...d.lock, own: false };
    H.in(b.F, -3.4, 1.9, f * FH, 4); if (H.go(b.F, -3.4, 0.3, 40, 0.12, false)) open.push([b.name, f, "walked in"]);
    H.in(b.F, -3.4, 0.3, f * FH, 4); if (!H.go(b.F, -3.4, 1.9, 120, 0.12, false)) stuck.push([b.name, f]);
}
ok("a floor that is not public has a locked door to the stairs", locked > 9 && !open.length && !shut.length, `${locked} doors ${JSON.stringify([open, shut].map((q) => q.slice(0, 6)))}`);
ok("nobody is locked in on a floor", !stuck.length, JSON.stringify(stuck.slice(0, 8)));
