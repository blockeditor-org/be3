// Which flat is the player's own.
/** A flat with a double bed and a balcony, high up in Lantern and not too far from the trains. It is kept free when the others move in. */
function planHome() {
  let best = null; for (const pl of PLACES) { const b = pl.b; if (!b || pl.p || pl.type !== 'p:flat' || !hasBalcony(b, pl.f)) continue; const up = pl.f - b.g; if (up < 7) continue;
    units(b, pl.f).forEach((u, i) => { if (vacant(b, pl.f, i) || u.n < 3 || !roomOut(b, pl.f, u) || openings(b, pl.f).some(o => o.r === u.r && o.i === u.i1 - 1)) return; const s = u.r === 2 ? -1 : 1, [x, z] = toW(b.F, s * (u.x0 + u.x1) / 2, s * (u.z1 + 6)); let gap = 30; for (const o of B) if (o !== b && o.p === b.p && o.hi * FH > pl.f * FH) gap = Math.min(gap, Math.hypot(o.x - x, o.z - z) - o.rad); const v = gap * 2 + Math.min(up, 14) - Math.abs(b.x - PLAT[0].cx - 21) * .12; if (!best || v > best.v) best = { v, pl, b, f: pl.f, u: i, U: u }; }); }
  if (best) { best.name = flo(best.f, best.b) + best.U.letter; best.sign = best.name + '  Yours'; } return best;
}
const isHomeUnit = (b, f, u) => !!HOME && HOME.b === b && HOME.f === f && HOME.u === u;
const atHome = () => { if (!HOME || Math.abs(P.y - HOME.f * FH) > 2.5) return false; const [x, z] = toL(HOME.b.F, P.x, P.z), s = HOME.U.r === 2 ? -1 : 1; return s * x > HOME.U.x0 && s * x < HOME.U.x1 && s * z > HOME.U.z0 - .1 && s * z < HOME.U.z1 + .3; };
