// The bodies of the people. One mesh holds every part anybody can have; each corner knows its bone, whose part it is and
// which of the look's colours it takes, and the shader folds away what somebody does not wear (game/life/looks.js). So a whole
// crowd is three draws: near with faces, middling, and far.
const CROWD = [{ n: 140, d: 13 }, { n: 700, d: 28 }, { n: 600, d: 41 }, { n: 1800, d: 1e9 }], POSE_KEYS = ['iP', 'iL', 'iR', 'iM', 'iB', 'iH', 'iA', 'iV'], PERSON = POSE_KEYS.length * 4;
const BONE = { body: 0, legR: 1, legL: 2, armR: 3, armL: 4, head: 5, skirt: 6 };
/** Head: height above its middle, half width, half depth, how far forward. */
const SKULL = [[-.128, .022, .026, .05], [-.118, .046, .05, .036], [-.095, .066, .071, .022], [-.06, .082, .089, .01], [-.02, .092, .1, .002], [.02, .0965, .105, -.002], [.06, .095, .105, -.005], [.095, .083, .094, -.008], [.12, .06, .07, -.01], [.135, .03, .036, -.01]], HEADY = 1.6;
function skullAt(y) { let i = 1; while (i < SKULL.length - 1 && SKULL[i][0] < y) i++; const a = SKULL[i - 1], b = SKULL[i], t = clamp((y - a[0]) / (b[0] - a[0]), 0, 1); return [1, 2, 3].map(k => lerp(a[k], b[k], t)); }
/** Where the face is, straight ahead at this height and so far to the side. */
const faceZ = (x, y) => { const [rx, rz, cz] = skullAt(y); return cz + rz * Math.sqrt(Math.max(0, 1 - (x / rx) ** 2)); };
/** fine: 2 near, 1 middling, 0 far. */
function bodyGeo(fine) {
  const tiny = fine < 0; if (tiny) fine = 0; // so far off that nobody is taller than thirty points of the picture
  const pos = [], nrm = [], col = [], tag = [], idx = []; let bone = 0, bit = 0, slot = 0, code = 0, own2 = 0xffffff, mat = 0;
  const v = (x, y, z, nx, ny, nz, shade = 1) => { const l = Math.hypot(nx, ny, nz) || 1; pos.push(x, y, z); nrm.push(nx / l * 127, ny / l * 127, nz / l * 127, 0); slot === SLOT.own ? col.push(own2 >> 16, own2 >> 8 & 255, own2 & 255, mat) : col.push(255 * shade, 0, 0, mat); tag.push(bone, bit, slot, code); return pos.length / 3 - 1; };
  const as = (b, s, k = '', c = 0) => { bone = b; slot = s; bit = k ? bitOf(k) : 0; code = c; mat = 0; }, own = (b, c, k = '', m = 0) => { as(b, SLOT.own, k); own2 = c; mat = m; };
  /** A surface over a grid of points; normals come from its neighbours. wrap: the last column meets the first. */
  const sheet = (n, m, at2, wrap, shade = null, flip = false) => {
    const P = [], id = []; for (let j = 0; j <= m; j++) for (let i = 0; i <= n; i++) P.push(at2(i / n, j / m, i, j)); const g = (i, j) => P[clamp(j, 0, m) * (n + 1) + (wrap ? (i + n) % n : clamp(i, 0, n))], s = flip ? -1 : 1;
    for (let j = 0; j <= m; j++) for (let i = 0; i <= n; i++) { const a = g(i - 1, j), b = g(i + 1, j), c = g(i, j - 1), d = g(i, j + 1), u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], w = [d[0] - c[0], d[1] - c[1], d[2] - c[2]], p = P[j * (n + 1) + i]; let N = [w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]]; if (Math.hypot(...N) < 1e-9) N = [0, j * 2 > m ? s : -s, 0]; id.push(v(p[0], p[1], p[2], N[0] * s, N[1] * s, N[2] * s, shade ? shade(i / n, j / m) : 1)); }
    for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const a = id[j * (n + 1) + i], b = a + 1, c = a + n + 1, d = c + 1; flip ? idx.push(a, b, d, a, d, c) : idx.push(a, c, d, a, d, b); }
  };
  /** Rings one above the other: [height, half width, half depth, forward, sideways]. a0, a1: only part of the way round, 90 degrees is the front. */
  const loft = (R, seg, o = {}) => { const a0 = (o.a0 ?? 0) * Math.PI / 180, a1 = (o.a1 ?? 360) * Math.PI / 180, whole = o.a0 === undefined, end = q => [q[0], 0, 0, q[3], q[4]], S = o.cap === false || !fine ? R : [...fine > 1 ? [end(R[0])] : [], ...R, end(R[R.length - 1])]; /* undersides show only from near */ sheet(seg, S.length - 1, (u, t, i, j) => { const q = S[j], a = lerp(a0, a1, u); return [(q[4] || 0) + Math.cos(a) * q[1], q[0], (q[3] || 0) + Math.sin(a) * q[2]]; }, whole, o.shade ? (u, t) => o.shade(t) : null); };
  const egg = (x, y, z, rx, ry, rz, n = 8) => { const m = Math.max(3, n >> 1); sheet(n, m, (u, t) => { const a = u * 6.28319, b = (t - .5) * Math.PI; return [x + Math.cos(a) * Math.cos(b) * rx, y + Math.sin(b) * ry, z + Math.sin(a) * Math.cos(b) * rz]; }, true); };
  /** Something flat laid on the face or the chest: a patch of so many columns and rows on the surface z(x, y). */
  const patch = (n, m, at2, z, lift) => sheet(n, m, (u, t) => { const [x, y] = at2(u, t); return [x, y, z(x, y) + lift]; }, false, null, true);
  const N = tiny ? 5 : [6, 8, 12][fine], L = tiny ? 3 : [4, 5, 8][fine], some = (R, a, b) => fine === 2 ? R : R.filter((_, i) => (fine ? a : b).includes(i)), less = R => tiny && R.length > 2 ? [R[0], R[R.length >> 1], R[R.length - 1]] : R;
  // trunk: hips in the colour of the trousers, everything above in the colour of the shirt
  const TRUNK = [[.93, .15, .108], [1.0, .143, .104], [1.08, .141, .102], [1.18, .153, .109, .002], [1.27, .172, .114, .002], [1.34, .186, .1, -.004], [1.38, .166, .084, -.008], [1.415, .108, .066, -.008], [1.445, .062, .058, -.004]], trunk = (y, k) => { let i = 1; while (i < TRUNK.length - 1 && TRUNK[i][0] < y) i++; const a = TRUNK[i - 1], b = TRUNK[i], t = clamp((y - a[0]) / (b[0] - a[0]), 0, 1); return [y, lerp(a[1], b[1], t) + k, lerp(a[2], b[2], t) + k, lerp(a[3] || 0, b[3] || 0, t)]; };
  const chestZ = k => (x, y) => { const [, rx, rz, cz] = trunk(y, k); return cz + rz * Math.sqrt(Math.max(.05, 1 - (x / rx) ** 2)); };
  as(BONE.body, SLOT.bottom); loft(less([[.87, .12, .085], [.9, .144, .1], [.93, .149, .107], [.96, .147, .106]]), N); as(BONE.body, SLOT.top); loft(some(TRUNK, [0, 2, 4, 5, 6, 8], [0, 2, 5, 8]), N, { shade: t => .86 + .14 * Math.min(1, t * 2.2) });
  // legs and shoes
  for (const [b, s] of [[BONE.legR, -1], [BONE.legL, 1]]) {
    const X = s * .08; as(b, SLOT.bottom); loft(some([[.5, .058, .063], [.56, .061, .067], [.68, .071, .08], [.8, .083, .097], [.87, .081, .103], [.905, .072, .1], [.93, .05, .08]], [0, 3, 6], [0, 4]).map(q => [...q, 0, X]), L); as(b, SLOT.shin); loft(some([[.07, .042, .046, -.004], [.2, .046, .05, -.004], [.34, .054, .06, -.006], [.44, .055, .06], [.51, .058, .063]], [0, 2, 4], [0, 4]).map(q => [q[0], q[1], q[2], q[3] || 0, X]), L);
    if (fine) { as(b, SLOT.bottom, 'wide'); loft([[.05, .068, .078, 0, X], [.3, .066, .074, 0, X], [.55, .073, .078, 0, X], [.8, .083, .094, 0, X]], L, { cap: false }); }
    as(b, SLOT.shoe); loft(some([[0, .043, .118, .045, X], [.03, .046, .122, .045, X], [.055, .042, .105, .035, X], [.085, .041, .062, .008, X], [.115, .045, .05, -.003, X]], [0, 2, 3], [0, 3]), fine ? L : 4); if (fine === 2) { own(b, 0xd8d2c4); loft([[-.004, .046, .121, .045, X], [.014, .0475, .1235, .045, X]], L, { cap: false }); }
  }
  // arms, hanging straight down
  for (const [b, s] of [[BONE.armR, -1], [BONE.armL, 1]]) {
    const X = s * .196; as(b, SLOT.sleeve); loft(some([[1.135, .048, .053], [1.18, .049, .054], [1.27, .052, .058], [1.34, .054, .062], [1.375, .045, .052], [1.395, .022, .03]], [0, 3, 5], [0, 3, 5]).map(q => [...q, 0, X]), L); as(b, SLOT.forearm); loft(some([[.862, .033, .036], [.95, .037, .041], [1.04, .041, .046], [1.1, .043, .047], [1.15, .043, .047]], [0, 2, 4], [0, 4]).map(q => [...q, 0, X]), L);
    as(b, SLOT.skin); loft(some([[.752, .009, .02, .008, X], [.775, .017, .034, .006, X], [.82, .02, .037, .004, X], [.85, .02, .029, 0, X], [.885, .022, .025, 0, X]], [0, 1, 4], [1, 4]), L); if (fine === 2) loft([[.79, .008, .01, .042, X - s * .006], [.825, .011, .012, .038, X - s * .006], [.85, .01, .013, .022, X - s * .003]], 5);
  }
  // neck, head, face
  as(BONE.head, SLOT.skin); if (fine) loft([[1.4, .062, .06, -.006], [1.45, .053, .055, -.004], [1.51, .052, .056, .002]], L, { cap: false, shade: t => .7 + .1 * t }); loft((fine === 2 ? SKULL : fine ? SKULL.filter((_, i) => i !== 1 && i !== 5) : SKULL.filter((_, i) => (tiny ? [1, 4, 7, 9] : [1, 3, 5, 7, 9]).includes(i))).map(q => [HEADY + q[0], q[1], q[2], q[3]]), N, { shade: t => .9 + .1 * Math.min(1, t * 3) });
  if (fine) for (const s of [-1, 1]) if (fine === 2) egg(s * .097, HEADY + .004, -.008, .013, .028, .019, 6);
  if (fine === 2) {
    loft([[HEADY - .036, .017, .016, faceZ(0, -.036) - .002], [HEADY - .028, .016, .022, faceZ(0, -.028)], [HEADY + .012, .008, .01, faceZ(0, .012) - .003], [HEADY + .03, .006, .003, faceZ(0, .03)]], 6);
    for (const s of [-1, 1]) {
      const eye = (r, h, y = .012) => (u, t) => { const a = u * 6.28319; return [s * .037 + Math.cos(a) * r * t, y + Math.sin(a) * h * t]; }, Z = (x, y) => faceZ(x, y);
      const disc = (n, r, h, lift, y) => { const f = eye(r, h, y); sheet(n, 1, (u, t) => { const [x, yy] = f(u, 1 - t); return [x, HEADY + yy, Z(x, yy) + lift + .0015 * t]; }, true, null, true); };
      own(BONE.head, 0xf6f3ee); code = 1; disc(10, .0172, .0098, .001, .012); as(BONE.head, SLOT.eye, '', 1); disc(10, .0094, .0096, .0026, .0115); own(BONE.head, 0x0c0a0a); code = 1; disc(6, .0048, .0052, .0036, .0115); as(BONE.head, SLOT.skin); lid(s);
      own(BONE.head, 0x1a1412, 'lashes'); code = 1; patch(4, 1, (u, t) => { const x = lerp(-.0195, .0195, u); return [s * .037 + x, HEADY + .0105 + .0098 * Math.sqrt(Math.max(0, 1 - (x / .02) ** 2)) + (t - .3) * .005]; }, (x, y) => faceZ(x, y - HEADY), .0035);
      as(BONE.head, SLOT.hair, '', 4); patch(3, 1, (u, t) => { const x = lerp(-.022, .022, s > 0 ? u : 1 - u), k = (x + .022) / .044; return [s * (.038 + x), HEADY + .0415 + .007 * Math.sin(k * 2.7 + .25) + (t - .5) * .008 * (1 - k * .5)]; }, (x, y) => faceZ(x, y - HEADY), .0035);
    }
    as(BONE.head, SLOT.lip); for (const low of [0, 1]) { code = low ? 3 : 2; patch(6, 1, (u, t) => { const x = lerp(-.027, .027, u), k = 1 - (x / .0275) ** 2; return [x, HEADY - .066 + (low ? lerp(-.0095, 0, t) : lerp(0, .0075, t)) * k]; }, (x, y) => faceZ(x, y - HEADY), .0025); } own(BONE.head, 0x3a1516); code = 5; patch(6, 1, (u, t) => { const x = lerp(-.026, .026, u); return [x, HEADY - .066 + (t - .5) * .001]; }, (x, y) => faceZ(x, y - HEADY), .002);
  }
  hairParts(); if (fine) hats(); clothes();
  /** The upper eyelid: a small fold that covers the top of the eye. */
  function lid(s) { patch(5, 1, (u, t) => { const x = lerp(-.0205, .0205, u), k = Math.sqrt(Math.max(0, 1 - (x / .021) ** 2)); return [s * .037 + x, HEADY + .012 + lerp(.0055, .0135, t) * k]; }, (x, y) => faceZ(x, y - HEADY), .0042); }
  /** Hair lies on the head: `thick` metres of it from the crown down to a hairline, which both depend on the direction. */
  function shellOn(thick, line, o = {}) { const m = tiny ? 1 : [2, 3, 6][fine], n = tiny ? 5 : [6, 7, 14][fine], a0 = (o.a0 ?? 0) * Math.PI / 180, a1 = (o.a1 ?? 360) * Math.PI / 180; sheet(n, m, (u, t) => { const a = lerp(a0, a1, u), top = o.top ?? .135, h = lerp(line(a), top, 1 - (1 - t) ** 1.35), [rx, rz, cz] = skullAt(h), e = t === 0 ? .001 : thick(a, t), k = t === 1 && !o.open ? 0 : 1; return [Math.cos(a) * (rx + e) * k, HEADY + h + (t > .8 ? e * .8 : e * .25) + (t === 1 && !o.open ? .004 : 0), cz + Math.sin(a) * (rz + e) * k]; }, o.a0 === undefined, (u, t) => .82 + .18 * t); }
  function hairParts() {
    const front = a => Math.max(0, Math.sin(a)), back = a => Math.max(0, -Math.sin(a)), side = a => Math.abs(Math.cos(a)), line = (f, s, b) => a => front(a) > .02 ? lerp(s, f, front(a) ** .7) : lerp(s, b, back(a) ** .8);
    as(BONE.head, SLOT.hair, 'cap'); shellOn((a, t) => .016 + .006 * back(a), line(.074, -.018, -.088)); as(BONE.head, SLOT.hair, 'crop'); shellOn(() => .006, line(.08, .0, -.07)); as(BONE.head, SLOT.hair, 'bob'); bob();
    as(BONE.head, SLOT.hair, 'long'); long(); as(BONE.head, SLOT.hair, 'curls'); shellOn((a, t) => (fine === 2 ? .036 + .012 * Math.sin(a * 7 + Math.floor(t * 6) * 2.1) : .036) * (1 - .35 * front(a) * (1 - t)), line(.07, -.045, -.1)); as(BONE.head, SLOT.accent, 'cloth'); shellOn((a, t) => .017, line(.07, -.09, -.118)); cloth();
    if (!fine) return;
    as(BONE.head, SLOT.hair, 'ring'); shellOn((a, t) => .011 * (1 - t * .5), a => front(a) > .3 ? .03 : lerp(-.02, -.085, back(a)), { a0: 150, a1: 390, top: .045, open: 1 });
    as(BONE.head, SLOT.hair, 'fringe'); sheet(fine * 4, 2, (u, t) => { const a = lerp(150, 30, u) * Math.PI / 180, h = lerp(.034, .1, t), [rx, rz, cz] = skullAt(h), e = [.008, .02, .012][Math.round(t * 2)]; return [Math.cos(a) * (rx + e), HEADY + h, cz + Math.sin(a) * (rz + e)]; }, false, (u, t) => .85 + .15 * t, true);
    as(BONE.head, SLOT.hair, 'quiff'); egg(0, HEADY + .118, .045, .07, .034, .058, [0, 6, 10][fine]); as(BONE.head, SLOT.hair, 'sweep'); egg(.02, HEADY + .1, .05, .075, .032, .048, [0, 6, 10][fine]); if (fine === 2) egg(-.05, HEADY + .078, .045, .04, .03, .045, 6);
    as(BONE.head, SLOT.hair, 'bun'); egg(0, HEADY + .11, -.085, .05, .046, .048, [0, 6, 10][fine]); as(BONE.head, SLOT.hair, 'tail'); loft([[HEADY - .19, .008, .008, -.15], [HEADY - .13, .024, .022, -.152], [HEADY - .04, .033, .03, -.15], [HEADY + .04, .026, .026, -.128], [HEADY + .06, .01, .01, -.1]], L);
    as(BONE.head, SLOT.hair, 'braids'); for (const s of [-1, 1]) { loft([[HEADY - .2, .006, .006, .0, s * .118], [HEADY - .17, .017, .017, 0, s * .118], [HEADY - .1, .019, .019, -.005, s * .116], [HEADY - .02, .019, .019, -.015, s * .104]], 5); if (fine === 2) { as(BONE.head, SLOT.accent, 'braids'); egg(s * .118, HEADY - .165, 0, .02, .009, .02, 6); as(BONE.head, SLOT.hair, 'braids'); } }
    const jaw = (lo, hi, e, k, a0, a1) => { as(BONE.head, SLOT.hair, k); sheet(fine * 5, 3, (u, t) => { const a = lerp(a1, a0, u) * Math.PI / 180, h = lerp(lo, hi(a), t), [rx, rz, cz] = skullAt(h), x = [.004, e, e, .001][Math.round(t * 3)]; return [Math.cos(a) * (rx + x), HEADY + h - (t < .1 ? e * .4 : 0), cz + Math.sin(a) * (rz + x)]; }, false, (u, t) => .85 + .15 * t, true); };
    jaw(-.13, a => lerp(-.076, -.01, Math.abs(Math.cos(a)) ** 1.5), .016, 'beard', 0, 180); jaw(-.13, () => -.082, .013, 'goatee', 52, 128); jaw(-.057, () => -.042, .007, 'tache', 60, 120); jaw(-.057, () => -.042, .006, 'beard', 62, 118);
  }
  function bob() { const n = [5, 6, 10][fine]; sheet(n, 3, (u, t) => { const a = lerp(158, 382, u) * Math.PI / 180, h = [-.125, -.09, 0, .07][Math.round(t * 3)], [rx, rz, cz] = skullAt(Math.max(h, -.03)), e = [.012, .032, .03, .012][Math.round(t * 3)]; return [Math.cos(a) * (rx + e), HEADY + h, cz + Math.sin(a) * (rz + e)]; }, false, (u, t) => .78 + .22 * t); }
  function long() { const n = tiny ? 4 : [5, 6, 10][fine]; sheet(n, tiny ? 2 : 4, (u, t) => { const a = lerp(165, 375, u) * Math.PI / 180, j = Math.round(t * 4), h = [-.33, -.25, -.12, 0, .07][j], rx = [.085, .105, .112, .118, .1][j], rz = [.04, .055, .085, .125, .11][j], cz = [-.085, -.075, -.045, -.004, -.006][j]; return [Math.cos(a) * rx, HEADY + h, cz + Math.sin(a) * rz]; }, false, (u, t) => .78 + .22 * t); }
  function cloth() { as(BONE.head, SLOT.accent, 'cloth'); loft([[1.385, .135, .098, -.004], [1.42, .115, .092, 0], [1.46, .08, .084, .004], [1.5, .088, .092, 0]], [6, 8, 12][fine], { cap: false, shade: t => .75 + .2 * t }); if (fine) { sheet(fine * 4, 2, (u, t) => { const a = lerp(25, -205, u) * Math.PI / 180, h = lerp(-.12, .07, t), [rx, rz, cz] = skullAt(h), e = .018; return [Math.cos(a) * (rx + e), HEADY + h, cz + Math.sin(a) * (rz + e) * (Math.sin(a) > 0 ? .9 : 1)]; }, false, null, true); as(BONE.head, SLOT.accent, 'cloth'); loft([[HEADY - .16, .06, .07, .012], [HEADY - .118, .062, .07, .028]], 10, { cap: false }); } }
  function hats() {
    const dome = (y0, y1, rx, rz, cz, n = N) => loft([[HEADY + y0, rx, rz, cz], [HEADY + lerp(y0, y1, .5), rx * .98, rz * .98, cz], [HEADY + lerp(y0, y1, .82), rx * .78, rz * .78, cz], [HEADY + y1, rx * .35, rz * .35, cz]], n);
    as(BONE.head, SLOT.accent, 'visor'); dome(.062, .16, .113, .122, -.006); loft([[HEADY + .058, .085, .115, .075], [HEADY + .068, .085, .115, .072]], L); as(BONE.head, SLOT.accent, 'beanie'); dome(.05, .175, .114, .124, -.006); loft([[HEADY + .045, .118, .128, -.006], [HEADY + .082, .12, .13, -.006]], N, { cap: false }); if (fine === 2) egg(0, HEADY + .185, -.006, .022, .02, .022, 6);
    as(BONE.head, SLOT.accent, 'sunhat'); dome(.07, .175, .112, .121, -.006); loft([[HEADY + .06, .225, .24, -.006], [HEADY + .078, .112, .122, -.006]], N); as(BONE.head, SLOT.accent, 'helmet'); dome(.06, .185, .125, .142, -.006); loft([[HEADY + .055, .135, .16, .008], [HEADY + .066, .13, .152, .006]], N); if (fine === 2) loft([[HEADY + .1, .014, .138, -.006], [HEADY + .175, .012, .075, -.006], [HEADY + .192, .01, .05, -.006]], 6);
    own(BONE.head, 0xf4f2ea, 'toque'); loft([[HEADY + .06, .108, .118, -.006], [HEADY + .11, .11, .12, -.006], [HEADY + .13, .135, .142, -.006], [HEADY + .18, .13, .138, -.01], [HEADY + .2, .08, .085, -.01]], N); as(BONE.head, SLOT.accent, 'band'); loft([[HEADY + .07, .113, .122, -.012], [HEADY + .092, .108, .117, -.018]], N, { cap: false });
    if (fine === 2) { own(BONE.head, 0x22252a, 'glasses'); for (const s of [-1, 1]) { sheet(10, 1, (u, t) => { const a = u * 6.28319, r = lerp(.0275, .0235, t), x = s * .038 + Math.cos(a) * r, y = .01 + Math.sin(a) * r * .82; return [x, HEADY + y, faceZ(s * .038, .01) + .012 - Math.abs(x) * .06]; }, true, null, true); sheet(1, 2, (u, t) => { const z = lerp(.09, -.02, t); return [s * lerp(.066, .1005, Math.min(1, t * 2)), HEADY + .013 + (u - .5) * .006, z]; }, false, null, s < 0); } patch(1, 1, (u, t) => [(u - .5) * .026, HEADY + .014 + (t - .5) * .005], () => faceZ(0, .014), .014); }
  }
  function clothes() {
    const ring = (k, b, s, R, o = {}) => { as(b, s, k); loft(less(R), o.n || N, { cap: false, ...o }); }, T2 = (ys, k) => ys.map(y => trunk(y, k));
    // from the waist down: what hangs follows the legs
    ring('skirt', BONE.skirt, SLOT.bottom, [[.5, .2, .175], [.62, .19, .165], [.78, .172, .142], [.9, .16, .12], [.985, .149, .11]]); ring('gown', BONE.skirt, SLOT.bottom, [[.13, .225, .2], [.35, .205, .182], [.55, .19, .165], [.75, .173, .142], [.9, .16, .12], [.985, .149, .11]]); ring('tails', BONE.skirt, SLOT.over, [[.46, .232, .212], [.65, .216, .19], [.82, .196, .162], [.97, .17, .127]], { a0: 102, a1: 438 });
    ring('jacket', BONE.body, SLOT.over, [[.88, .186, .15], [.95, .172, .128], ...T2([1.02, 1.1, 1.2, 1.28, 1.34, 1.38, 1.42], .02)], { a0: 104, a1: 436, shade: t => .84 + .16 * Math.min(1, t * 2) }); if (!fine) return; const Z = chestZ;
    // aprons and bibs lie on the front
    const front = (k, b, s, ys, w, e) => { as(b, s, k); sheet(4, ys.length - 1, (u, t, i, j) => { const y = ys[j], hw = w[j], x = lerp(hw, -hw, u), low = clamp((.985 - y) / .485, 0, 1); /* clear of a skirt under it */ return [x, y, b === BONE.skirt ? lerp(.11, .175, low) * Math.sqrt(1 - (x / lerp(.149, .2, low)) ** 2) + e : chestZ(e)(x, y)]; }, false); };
    front('apron', BONE.body, SLOT.over, [.93, 1.05, 1.15, 1.3], [.135, .13, .1, .082], .012); front('apron', BONE.skirt, SLOT.over, [.5, .65, .8, .95], [.14, .138, .134, .126], .016); ring('apron', BONE.body, SLOT.over, T2([.985, 1.025], .012)); as(BONE.body, SLOT.over, 'apron'); for (const s of [-1, 1]) strap(s * .075, .016, .012, 1.28);
    front('bib', BONE.body, SLOT.bottom, [.93, 1.0, 1.12, 1.26], [.14, .13, .1, .088], .009); ring('bib', BONE.body, SLOT.bottom, T2([.93, .97, 1.03], .007)); for (const s of [-1, 1]) { as(BONE.body, SLOT.bottom, 'bib'); strap(s * .078, .02, .01, 1.05); if (fine === 2) { own(BONE.body, 0xc9b06a, 'bib', 0); egg(s * .078, 1.24, Z(.012)(.078, 1.24), .009, .009, .005, 6); } }
    ring('vest', BONE.body, SLOT.over, T2([.96, 1.1, 1.24, 1.34, 1.385], .015)); if (fine) { own(BONE.body, 0xe9eef0, 'vest'); loft(T2([1.04, 1.075], .0175), N, { cap: false }); for (const s of [-1, 1]) strap(s * .1, .018, .0185, 1.07); }
    ring('hem', BONE.body, SLOT.top, T2([.915, .955], .008).map((q, i) => i ? q : [.915, .158, .116, 0])); ring('stripe', BONE.body, SLOT.accent, T2([1.19, 1.255], .0045)); for (const y of [1.01, 1.09, 1.17, 1.25]) ring('stripes', BONE.body, SLOT.accent, T2([y, y + .032], .004)); own(BONE.body, 0x4a3324, 'belt'); loft(T2([.945, .985], .009), N, { cap: false });
    // round the neck
    ring('neck', BONE.head, SLOT.top, [[1.405, .072, .068, -.004], [1.44, .06, .062, -.003], [1.475, .056, .06, 0]], { n: L }); as(BONE.body, SLOT.top, 'collar'); loft([[1.415, .08, .074, -.004], [1.45, .062, .062, -.002]], L, { cap: false }); if (fine === 2) for (const s of [-1, 1]) { as(BONE.body, SLOT.top, 'collar'); sheet(1, 1, (u, t) => [s * lerp(.012, .062, s > 0 ? u : 1 - u) , lerp(1.392 + .02 * (s > 0 ? u : 1 - u), 1.442, t), lerp(.084, .062, t) - .02 * (s > 0 ? u : 1 - u)], false, null, true); }
    as(BONE.head, SLOT.accent, 'scarf'); loft([[1.405, .085, .082, 0], [1.43, .098, .096, .002], [1.465, .088, .088, .004], [1.482, .064, .066, .003]], N, { cap: false }); as(BONE.body, SLOT.accent, 'scarf'); sheet(1, 3, (u, t) => { const y = lerp(1.13, 1.42, t), x = lerp(.09, .035, u); return [x, y, Z(.02)(x, y) + (t > .9 ? .012 : 0)]; }, false); as(BONE.body, SLOT.top, 'hood'); loft([[1.33, .085, .03, -.105], [1.39, .1, .05, -.085], [1.44, .085, .05, -.06], [1.465, .06, .035, -.05]], L);
    as(BONE.body, SLOT.accent, 'tie'); sheet(1, 7, (u, t, i, j) => { const y = [1.06, 1.1, 1.17, 1.24, 1.3, 1.36, 1.385, 1.415][j], w = [.003, .025, .023, .019, .016, .012, .012, .018][j], x = (.5 - u) * 2 * w; return [x, y, Z(.011)(x, y) + (j > 5 ? .012 : 0)]; }, false); own(BONE.body, 0xb9bec2, 'zip'); sheet(1, 5, (u, t) => { const y = lerp(.94, 1.41, t), x = (.5 - u) * .012; return [x, y, Z(.004)(x, y)]; }, false); if (fine === 2) { own(BONE.body, 0xe8d8a8, 'buttons'); for (let k = 0; k < 5; k++) egg(0, 1.0 + k * .085, Z(.002)(0, 1.0 + k * .085), .0085, .0085, .005, 6); }
    as(BONE.body, SLOT.accent, 'pocket'); sheet(2, 1, (u, t) => { const x = lerp(.105, .065, u), y = 1.215 + t * .012; return [x, y, Z(.0235)(x, y)]; }, false);
    // on the back and at the side
    as(BONE.body, SLOT.accent, 'pack'); loft([[1.0, .1, .05, -.165], [1.03, .115, .066, -.17], [1.25, .108, .064, -.168], [1.34, .08, .04, -.15]], L); for (const s of [-1, 1]) strap(s * .1, .016, .008, 1.12); as(BONE.body, SLOT.shoe, 'satchel'); loft([[.78, .03, .1, 0, .2], [.8, .036, .108, 0, .2], [.94, .034, .106, 0, .197], [.96, .026, .1, 0, .195]], L); sling();
    own(BONE.armR, 0x6b4a2c, 'cane'); loft([[-.02, .009, .009, .012, -.205], [.8, .011, .011, .012, -.205]], 5); loft([[.79, .012, .05, .02, -.205], [.815, .012, .05, .02, -.205]], 5);
  }
  /** A strap over the shoulder, from the front at height y to the back. */
  function strap(x, w, e, y) { sheet(1, 9, (u, t, i, j) => { const X = x + (.5 - u) * w, y1 = 1.375 - Math.abs(X) * .16, z1 = chestZ(e)(X, y1), Y = j < 4 ? lerp(y, y1, j / 3) : j > 5 ? lerp(y1, y, (j - 6) / 3) : y1 + .022; return [X, Y, j < 4 ? chestZ(e)(X, Y) : j > 5 ? 2 * trunk(Y, e)[3] - chestZ(e)(X, Y) : (j === 4 ? .5 : -.5) * z1]; }, false); }
  function sling() { sheet(1, 7 * fine, (u, t) => { const a = t * 6.28319, k = (1 - Math.cos(a)) / 2, y = lerp(.95, 1.4, k), x = lerp(.185, -.09, k), z = Math.sin(a) * (y > 1.37 ? .07 : trunk(y, .014)[2]) * (1 + .1 * Math.abs(Math.sin(a))), w = (u - .5) * .022; return [x + w * .6, y + w * .8, z]; }, false, null, true); }
  const g = new THREE.BufferGeometry(), A = THREE.BufferAttribute; g.setAttribute('position', new A(new Float32Array(pos), 3)); g.setAttribute('anrm', new A(new Int8Array(nrm), 4, true)); g.setAttribute('acol', new A(new Uint8Array(col), 4, true)); g.setAttribute('part', new A(new Uint8Array(tag), 4)); g.setIndex(new A(new Uint16Array(idx), 1)); return g;
}
/** The meshes of the crowd, from near to far: `each` is one of them, with its poses, one line of numbers a person. */
const folk = { each: [], n: CROWD.map(() => 0), sun: true, hides: null /* page/hidden.js: is somebody there behind a wall? */ }; // sun: does it shine, so that people out of sight cast shadows into the picture?
function makeFolk() {
  CROWD.forEach((o, k) => { const g0 = bodyGeo(2 - k), g = new THREE.InstancedBufferGeometry(); g.index = g0.index; for (const a in g0.attributes) g.setAttribute(a, g0.attributes[a]); const A = new Float32Array(o.n * PERSON), buf = new THREE.InstancedInterleavedBuffer(A, PERSON, 1); POSE_KEYS.forEach((a, i) => g.setAttribute(a, new THREE.InterleavedBufferAttribute(buf, 4, i * 4))); g.instanceCount = 0; const m = new THREE.Mesh(g, MAT.npc); m.frustumCulled = false; m.layers.mask = k < 3 ? NEAR : FAR; scene.add(m); folk.each.push({ g, A, buf, m }); });
}
/** How fast whoever is drawn next is going, in metres a second. Where people are only moved in every third picture (page/pace.js) the shader
 *  lets them glide on in the two between; whoever carries something stays with it, and nobody glides who has just appeared or jumped. */
const GLIDE = [0, 0, 0];
function glide(c, x, y, z) {
  const g = c.at9 ??= [x, y, z, -9], t = game.time, d = t - g[3], k = d > 0 && d < .06 && !c.toolN ? 1 / d : 0, u = (x - g[0]) * k, v = (y - g[1]) * k, w = (z - g[2]) * k, on = u * u + v * v + w * w < 36; g[0] = x; g[1] = y; g[2] = z; g[3] = t; GLIDE[0] = on ? u : 0; GLIDE[1] = on ? v : 0; GLIDE[2] = on ? w : 0;
}
/** Put somebody into this frame's picture, in the mesh for the distance. pose: the twenty numbers of game/life/gestures.js. */
function drawFolk(k, x, y, z, yaw, pose, look, room, ly, extra, me = false) {
  if (!me) while (k < 2 && folk.n[k] >= CROWD[k].n - 1) k++; const n = folk.n[k]; if (!me && n >= CROWD[k].n - 1) return; /* the last place is the player's */ const A = folk.each[k].A, o = n * PERSON; A[o] = x; A[o + 1] = y; A[o + 2] = z; A[o + 3] = yaw; for (let i = 0; i < 20; i++) A[o + 4 + i] = pose[i]; A[o + 24] = look; A[o + 25] = room; A[o + 26] = ly; A[o + 27] = extra; A[o + 28] = GLIDE[0]; A[o + 29] = GLIDE[1]; A[o + 30] = GLIDE[2]; folk.n[k] = n + 1;
}
/** Hand the poses to the graphics card. The last one near may be the player, who only casts a shadow. */
function sendFolk(player) { folk.each.forEach((e, k) => { const n = folk.n[k]; e.g.instanceCount = k ? n : n - player; e.buf.clearUpdateRanges(); if (n) { e.buf.addUpdateRange(0, n * PERSON); e.buf.needsUpdate = true; } }); }
/** The player, seen only as a shadow. */
const SELF = { id: LOOKS / 4 - 1, name: 'You', p: 0, age: 30, segs: [{ act: '', s: {} }], i: 0 };
/** Everybody at home, at work and dressed: what follows once the city stands. */
function bringLife() { census(); for (const p of PS) buildNet(p); seatSlots(); populate(); if (game.planErr) console.error(game.planErr); dressAll(); setLook(lookNo(SELF), outfit(SELF, false)); }
function myShadow() { const v = P.bob > .02 ? Math.min(3, Math.hypot(P.vx, P.vz)) : 0; TARGET.fill(0); if (v > .2) gait(SELF, game.bt || 0, v, manner(SELF)); else standing(SELF, 0, manner(SELF)); GLIDE.fill(0); drawFolk(0, P.x + Math.sin(P.yaw) * .12, P.y, P.z + Math.cos(P.yaw) * .12, P.yaw + Math.PI, TARGET, lookNo(SELF), P.air?.room || 0, 0, 0, true); }
// ---------- babies
const BABE = new Float32Array(20);
/** A baby is carried in front of its parent, sits on their lap, and lies beside them at night. */
function carryBaby(c, k, x, y, z, yaw, room, ly) {
  const h = tall(c), b = tall(c.baby), p = c.pose, sn = Math.sin(yaw), cs = Math.cos(yaw), t = game.time; BABE.fill(0); if (ly > .5) { const s = (c.bed.twin ? -1 : 1) * .37; return drawFolk(k, x + cs * s, y, z - sn * s, yaw, BABE, lookNo(c, 1), room, ly, c.bed.col || 0); }
  BABE[0] = BABE[2] = 1.25; BABE[1] = BABE[3] = 1.5 + .12 * Math.sin(t * 1.7 + c.id); BABE[4] = BABE[8] = 1.05; BABE[5] = BABE[9] = .35; BABE[6] = BABE[10] = .7 + .15 * Math.sin(t * 1.1 + c.id); BABE[12] = .06; BABE[16] = glance(c.baby, t, 1); BABE[17] = -.12; BABE[19] = .5; const f = .2 * h + .02 + Math.sin(p[12]) * .3 * h; drawFolk(k, x + sn * f, y + h * 1.0 - .82 * b - p[15], z + cs * f, yaw + Math.PI, BABE, lookNo(c, 1), room, 0, 0);
}
