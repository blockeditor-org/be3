// What moves in the Dock: a pod every half minute or so; the crates it leaves on the rollers, the crane that stacks them, and the ice.
// All of it follows from the hour and from what the books say the dock holds (days/materials.js).
const PODTIME = PODS.trip * 2 / 6; // seconds from one pod to the next
/** The next four pods: [number, seconds until it moors]. */
const podNumbers = (t = clk) => { const n = Math.floor(t / PODTIME); return Array.from({ length: 4 }, (_, i) => [n + i, (n + i + 1) * PODTIME - t]); };
/** How the crane stands u of the way through a turn: over which stack, how far out, how deep the hook hangs and whether something is on it. */
function craneAt(t) {
  const n = Math.floor(t / PODTIME), u = t / PODTIME - n, L = n & 1 ? DOCK.worn : DOCK.bays, [x, z] = L[(n * 5 >> 1) % 12], k = between01(u, .22, .45) * (1 - between01(u, .68, .92)), hook = Math.max(between01(u, .04, .12) * (1 - between01(u, .14, .22)), between01(u, .47, .56) * (1 - between01(u, .58, .67))); return { x: lerp(0, x, k), z: lerp(9.3, z, k), y: lerp(6.6, k > .5 ? 1.5 : 1.75, hook), load: u > .13 && u < .57 && !(n & 1) || n & 1 && u > .57, u, n };
}
function dockStep(cx, cz) {
  const s = DOCK.site; if (!s || !game.matter || Math.hypot(cx - s.mid[0], cz - s.mid[1]) > 75) return; const H = flat(0, 0, 0, 0), F = s.F, c = Math.cos(F.a), q = Math.sin(F.a); H[0] = F.x; H[1] = 0; H[2] = F.z; H[3] = c; H[4] = 0; H[5] = -q; H[6] = 0; H[7] = 1; H[8] = 0; H[9] = q; H[10] = 0; H[11] = c; const room = siteAirOf(s, 'hall'), cold = siteAirOf(s, 'melt'), W = (x, z) => toW(F, x, z), M9 = game.matter, or = 0xd9692c;
  const crate = (x, y, z, L, worn, i) => { const [X, Z] = W(x, z), K = Object.keys(LOOKS9); partsCrate(X, y, Z, F.a + HPI, 8, K[(i * 3 + 1) % K.length], worn, room, 1.5); };
  // on the rollers: four crates out of the last pod, one after another
  const u = (clk / PODTIME) % 1; for (let i = 0; i < 4; i++) { const v = (u - .05 - i * .13) / .34; if (v > 0 && v < 1) crate(0, .72, lerp(17.4, 10.4, v), 0, 0, i); }
  // the stacks: as many crates as the books say, two or three high
  for (const [L, a, worn] of [[DOCK.bays, M9.dock, 0], [DOCK.worn, M9.worn, 1]]) { const n = Math.min(72, Math.ceil(level(a) / 8)); for (let i = 0; i < n; i++) { const [x, z] = L[i % 12], h = i / 12 | 0, side = h & 1 ? .3 : -.3; crate(x + (h >= 4 ? 0 : 0), .13 + (h >> 1) * .32, z + side, 0, worn, i); } }
  const C9 = craneAt(clk), y = DOCK.rail; for (const e of [-.42, .42]) pbox(H, C9.x + e, y + .3, 11, .2, .42, 13.7, or, 11, room); for (const z of [4.3, 17.7]) pbox(H, C9.x, y + .3, z, 1.3, .24, .3, 0x3f4b52, 11, room); pbox(H, C9.x, y + .72, C9.z, 1.1, .3, .8, 0x3f4b52, 11, room); const L9 = y + .7 - C9.y; for (const e of [-.12, .12]) pbox(H, C9.x + e, C9.y, C9.z, .025, L9, .025, 0x23282e, 11, room); pbox(H, C9.x, C9.y - .16, C9.z, .34, .2, .2, or, 11, room); if (C9.load) { crate(C9.x, C9.y - .52, C9.z, 0, C9.n & 1, C9.n); pbox(H, C9.x, C9.y - .24, C9.z, .5, .05, .7, 0x23282e, 11, room); }
  // blocks of ice on their racks, smaller by the hour, and the drops they lose
  if (Math.hypot(...W(-15.4, 8).map((v, i) => v - [cx, cz][i])) < 45) for (let i = 0; i < 3; i++) { const k = 1 - ((clk / (PODTIME * 6) + i / 3) % 1), z = 6.2 + i * 2.2, w = .5 + .5 * k; pbox(H, -15.4, 1.02, z, 1.5 * w, .85 * k + .06, .95 * w, 0xbfe4f2, 11, cold); pbox(H, -15.4 + .1 * k, 1.02 + .85 * k, z + .05, 1.1 * w, .1 * k + .02, .6 * w, 0xe4f6fc, 11, cold); for (let j = 0; j < 5; j++) { const v = (game.time * 1.3 + j * .23 + i * .4) % 1; pball(H, -15.9 + j * .25, .98 - v * .42, z + (j & 1 ? .3 : -.3), .014, 0xd4eef8, cold); } }
}
CHORE.drive9 = (c, t) => { const h = tall(c), a = swing9(t, 1.1, .08), b = swing9(t, .7, .07); handTo(c, 0, -.12 + a, .42, 1.14, { still: 1 }); armTo(1, h, .14 + b, .42, 1.14, .4); const s = DOCK.site; if (s) watch(c, a * 3, 1.2, 1.9 + b * 2); };
