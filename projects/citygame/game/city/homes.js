// Time and tenants: how old a building is, and which rooms stand empty.
/** Years somebody has been living up here. The dates on the buildings count from there. */
const YEAR = 63;
const TO_LET = { bg: '#f4efe4', fg: '#9c2f22' }, DATED = { bg: '#5b4a3a', fg: '#f4e6c8' }, NAMEPLATE = { bg: '#f4ecd8', fg: '#3a2f24' };
/** Is nobody renting this room? One in twenty or so, and in a few buildings more. */
const EMPTY9 = { flat: .055, office: .3, lab: .25, studio: .25 }, vacant = (b, f, ui) => { const t = floorType(b, f); return t[0] === 'priv' && t[1] in EMPTY9 && !isSky(b, f) && hsh(b.id, f, ui, 71) < (hsh(b.id, 72) < .14 ? .2 : EMPTY9[t[1]]); };
/** Ages go into the material of an outside wall, 32 a step from 0 to 6, and the shader stains, fades and chips it by that. The middle was built first, and what was put on top came later. */
function settleAges() {
  const step = y => Math.min(6, Math.round(y / 8)) * 32;
  for (const b of B) { if (!b.seg) continue; const d = Math.hypot(b.x - PLAT[b.p].cx, b.z) / 95; let y = clamp(56 - d * 34 + (hsh(b.id, 73) - .5) * 34, 1, 60); if (hsh(b.id, 74) < .1) y = 2; b.year = Math.max(1, Math.round(YEAR - y)); const base = b.m; b.seg.forEach((s, i) => { s.m += step(i ? Math.max(0, y - i * (6 + hsh(b.id, i, 75) * 22)) : y); }); if (base === b.seg[0].m % 32) b.m = b.seg[0].m; }
  for (const h of HOUSES) h.m += step(hsh(h.x * 8 | 0, h.z * 8 | 0, 76) * 58);
}
/** Half way up, a few towers are being painted: new colour above, old wall below, and the cradle hangs where the painters stopped. */
function repaint() {
  for (const p of PS) { let n = 0; for (const b of B) {
    if (n > 1 || b.p !== p || b.poly || !b.seg || b.hi - b.g < 8 || b.tiers[b.tiers.length - 1][0] - b.g > (b.hi - b.g) * .6) continue; const s = b.seg[b.seg.length - 1], f = Math.max(s.f0, b.g) + 2 + Math.ceil((b.hi - Math.max(s.f0, b.g)) * .35); if (f > b.hi - 3 || f < b.tiers[b.tiers.length - 1][0] || ['timber', 'capsule', 'bay', 'green'].includes(s.kit) || s.m < 64) continue;
    const c = pickR(rng(b.seed + 5), QUARTER[p].flatMap(q => q.c).filter(c => c !== s.c)); b.seg.push({ ...s, f0: f, c, m: s.m % 32, trim: s.trim === s.c ? c : s.trim, paint: 1 }); b.cradle = f; n++; } }
}
/** The painters' cradle, on whichever wall has nothing in its way up to the roof. */
function hangCradle(b) {
  const f = b.cradle, up = (b.hi - f) * FH + .5, make = (w, x) => () => at(0, f * FH, 0, w.a / HPI, () => piece('painters\' cradle', () => { if (!TRYING) b.hung = 1;
    const z = w.h + .75, c = b.seg[b.seg.length - 1].c; box(x - 2, -1.2, z - .32, x + 2, -1.13, z + .32, 0xb8bec2, 11); for (const q of [-.32, .3]) for (const y of [-.65, -.15]) box(x - 2, y, z + q, x + 2, y + .03, z + q + .02, 0xe0a030, 11); for (const s of [-1, 1]) { for (const q of [-.3, .3]) box(x + s * 1.97 - .02, -1.13, z + q - .02, x + s * 1.97 + .02, -.12, z + q + .02, 0xe0a030, 11); beam([x + s * 1.7, -.15, z], [x + s * 1.7, up + .35, z], .025, .025, 0x2a2e33, 11); beam([x + s * 1.7, up + .35, z + .06], [x + s * 1.7, up + .35, w.h - 1.2], .08, .1, 0xe0a030, 11); }
    for (const [i, k] of [[-1.3, c], [-.95, c], [.9, 0xf4efe4]]) { cyl(x + i, -1.13, z, .12, .14, .26, 0xd0d4d6, 11, 9); cyl(x + i, -.885, z, .125, .125, .012, k, 0, 9); } beam([x + .2, -1.1, z - .1], [x + .5, .5, z - .28], .03, .03, 0xc79a68, 3);
  }));
  later(...walls(b, f).flatMap(w => [.5, .3, .7].map(t => make(w, lerp(w.x0, w.x1, t)))));
}
/** An empty room: what the last tenant left, or a ladder and paint for the next one. */
function bareRoom(u) {
  const { x0, x1, z0, z1, dx } = u, w = x1 - x0, d = z1 - z0, k = hsh(x0 * 64 | 0, z1 * 64 | 0, CH.b.id, CH.f); cyl((x0 + x1) / 2, 2.75, (z0 + z1) / 2, .012, .012, .85, 0x222222, 0, 4); blob((x0 + x1) / 2, 2.7, (z0 + z1) / 2, .07, 0xffe6b8, 6);
  if (k < .45 && w > 3) { const x = x1 - 1.1, z = Math.max(z0 + 1.6, z1 - 1.5); bx(x, .012, z, 1.7, .018, 1.9, 0xe9e3d2, 4); for (const s of [-1, 1]) { beam([x - .25, 0, z + s * .5], [x - .25, 1.75, z + s * .06], .05, .04, 0xc79a68, 3); beam([x + .25, 0, z + s * .5], [x + .25, 1.75, z + s * .06], .05, .04, 0xc79a68, 3); for (let i = 1; i < 6; i++) box(x - .25, i * .3, z + s * (.5 - i * .076) - .02, x + .25, i * .3 + .03, z + s * (.5 - i * .076) + .02, 0xc79a68, 3); } solid(x - .3, 0, z - .5, x + .3, 1.75, z + .5); for (let i = 0; i < 3; i++) { cyl(x - .65 + i * .3, .02, z + .75, .11, .12, .22, 0xd0d4d6, 11, 9); cyl(x - .65 + i * .3, .235, z + .75, .1, .1, .012, u.wall, 0, 9); } }
  else if (k < .75) { const boxes = (x, z) => () => { bx(x, 0, z, .6, .42, .5, 0xc79a68, 1, 1); bx(x - .05, .42, z, .45, .3, .4, 0xb98a58, 1, 1); }, free = [[x1 - .45, z1 - .5], [x0 + .45, z1 - .5], [(x0 + x1) / 2, z1 - .5], [(x0 + x1) / 2, (z0 + z1) / 2]].map(q => boxes(...q)).find(f => !SP || !tryOn(f).some(b => SP[SP.length - 1].hit(b, .02))); free?.(); }
}
