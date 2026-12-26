// What people look like: age, build, skin, hair, clothes, and what they wear for their work. Everybody has four looks: for
// the day, for the place they work at, where the apron, the coat or the helmet goes on, for indoors without coat and shoes, and for a swim. A look is twelve colours, each
// with one number beside it, in one table that the shader reads by the look's number (game/player/bodies.js has the parts).
const LOOKW = 16, LOOKH = 1024, LOOKN = 12, LOOKS = LOOKW * LOOKH, lookData = new Float32Array(LOOKS * LOOKN * 4);
/** Which colour is which. A sleeve is the jacket's if there is one, a forearm or a shin is skin if the clothes leave it bare. */
const SLOT = { skin: 0, hair: 1, top: 2, bottom: 3, over: 4, shoe: 5, accent: 6, eye: 7, sleeve: 8, forearm: 9, shin: 10, lip: 11, own: 255 };
/** The parts that only some people have: hair, hats and faces by the first name, clothes by the second. The order is the bit in the table. */
const HEADS = ['cap', 'crop', 'ring', 'fringe', 'quiff', 'bob', 'long', 'bun', 'tail', 'curls', 'braids', 'sweep', 'cloth', 'beard', 'tache', 'glasses', 'visor', 'beanie', 'sunhat', 'helmet', 'toque', 'goatee', 'band', 'lashes'];
const WEAR = ['collar', 'tie', 'zip', 'jacket', 'tails', 'apron', 'vest', 'scarf', 'hood', 'bib', 'pack', 'satchel', 'belt', 'neck', 'skirt', 'gown', 'wide', 'hem', 'stripe', 'buttons', 'stripes', 'pocket', 'cane'];
const bitOf = k => { const i = HEADS.indexOf(k); return i >= 0 ? i + 1 : 25 + WEAR.indexOf(k); };
const maskOf = (names, all) => names.reduce((m, k) => m | 1 << all.indexOf(k), 0);
const SHE = new Set('Ada Cleo Edda Greta Ines Kaya Mira Oona Rosa Thea Vera Xenia Zita Anouk Cora Esme Gwen Iris Klara Maeve Petra Suki Una Willa Yara'.split(' ')), HE = new Set('Bram Dov Finn Hale Jonas Leif Nils Pavel Sami Ugo Yusuf Basil Dilan Farid Hugo Jun Luca Otis Ravi Tomas Viggo Zeno'.split(' '));
const SKINS = [0xf2d3bf, 0xecc4a8, 0xe3b48f, 0xd9a47c, 0xc98f66, 0xb57a52, 0x9c6542, 0x7f4f33, 0x643d28, 0x4e2f20], HAIRS = [0x1d1714, 0x2b1d15, 0x3d281a, 0x54351f, 0x6e4526, 0x8c5a2e, 0xb07a3e, 0xd0a45c, 0x9a4320, 0x7a2f1c], GREYS = [0x8d8a86, 0xb4b1ab, 0xd8d5cf, 0xece9e3];
/** Cloth, by platform: Lantern dresses in wool and warm dyes, the others cooler and plainer; a third of everybody's things come from elsewhere. */
const FABRIC = [
  { top: [0xb5533a, 0xd79a3a, 0x7a8a4a, 0x3f6b5c, 0xe9dcc0, 0x8c3f3a, 0x506b8a, 0xc98a6a, 0x6a4f7a, 0xd8c6a0, 0x9a6a3c, 0xe0b8a0], over: [0x5b3f2c, 0x37504a, 0x7a2f28, 0x8a7448, 0x3d4a63, 0x9c5a34, 0x4d5a36] },
  { top: [0xe8eef0, 0x3f7fb0, 0x2f8f8a, 0x9fb8c4, 0xf0c04a, 0xd9603c, 0x52606c, 0xc4d3d6, 0x6f86c0, 0x23384f, 0xb8dcd0, 0xe59a86], over: [0x2a3a4c, 0xdfe5e8, 0x3c4a52, 0xe07a3c, 0x2f6f8f, 0x7c8a94, 0x1f2a30] },
  { top: [0xd9a13a, 0xc2552d, 0x1f6f6b, 0xe6d9c0, 0x5a7f9c, 0xe08f6a, 0x7a4a6a, 0x9db08a, 0x3a4a5a, 0xf0c98a, 0xa83a34, 0xc8d4cc], over: [0x2f4a4a, 0x8a4a2c, 0xc98a2c, 0x4a3f52, 0x6a7468, 0x23383c, 0xb8a48a] },
];
const LEGS = [0x2b3448, 0x3a3a40, 0x5a4a38, 0x7a6a50, 0x4a5a6c, 0x39453a, 0x8a8478, 0x6b3f38, 0x24262c, 0x566a80], SHOES = [0x2a211c, 0x5a3a26, 0xe8e4da, 0x31363c, 0x8a5a36, 0x7a2f2a], EYES = [0x2a1a10, 0x3a2616, 0x4a5a3a, 0x3f5a70, 0x503518];
const ACCENTS = [0xd9503a, 0xe8b23c, 0x2f7f7c, 0x4a6fb0, 0xf0e6d2, 0x7a3f6a, 0x86a04a];
/** What goes with a trade. `day` is worn from home, `at` is put on at work. */
const DRESS = [
  [/nurse/, { top: [0x4fa3a0, 0x5b8fc0, 0x7f9fc8], bottom: 'top', short: 1, day: ['pocket'], shoe: 0xf0ece2 }], [/doctor/, { smart: 1, over: 0xf4f4ee, at: ['jacket', 'tails', 'pocket'] }],
  [/chemist|biologist|physicist|tester|optics eng|night technician/, { smart: .5, over: 0xf4f4ee, at: ['jacket', 'tails', 'pocket'] }], [/cook/, { top: [0xf2efe6], at: ['buttons', 'apron', 'toque'], over: 0xf2efe6 }], [/barista/, { at: ['apron'], over: [0x3a4a3c, 0x4a332a, 0x2f3f52] }],
  [/stallholder|Bakery|Cheese|Honey|Soup|Tea|Coffee|Juice|Noodles|Ramen|Dumplings/, { at: ['apron'], over: [0xe8dcc0, 0x3f6b5c, 0x9c4a35, 0x3f5f8a, 0xf0ece2] }], [/porter/, { top: [0x6e2430], bottom: 0x23252c, day: ['collar', 'buttons', 'belt'], at: ['visor'], accent: 0x6e2430, shoe: 0x1d1a18, long: 1 }],
  [/grower/, { bottom: 0x4f6a3a, day: ['bib'], at: ['sunhat'], accent: 0xd8bd82, long: 1, trousers: 1 }], [/carrier/, { bottom: 0x4a4f58, day: ['vest', 'visor'], over: 0xe8763a, accent: 0xe8763a, trousers: 1 }], [/loader|storekeeper/, { bottom: 0x3a5068, day: ['bib'], at: ['vest', 'beanie'], over: 0xf0c040, trousers: 1 }],
  [/water|air tech|power|mechanic/, { bottom: [0x33507a, 0xa8532e, 0x5a6068], day: ['bib', 'belt'], at: ['helmet'], accent: 0xf0c040, trousers: 1, long: 1 }], [/teacher|secretary/, { smart: .6, day: ['collar', 'jacket'] }], [/architect/, { top: [0x202228], day: ['neck'] }], [/navigator/, { top: [0x23385a], bottom: 0x23385a, day: ['collar', 'buttons'], long: 1 }],
  [/clerk|accountant|planner|editor|cartographer/, { smart: 1 }], [/painter|sculptor|model/, { at: ['apron'], over: [0xd8d0bc, 0x7a8690] }], [/tailor|Tailor|Suits|Hats|projectionist/, { smart: 1, day: ['collar', 'belt'] }], [/shop/, { smart: .4 }],
];
/** Height, as a share of a grown person's, at an age in years. */
const growth = a => a < 18 ? .4 + .56 * Math.pow(clamp(a / 17, 0, 1), .85) : a > 60 ? 1 - (a - 60) * .0012 : 1;
const ageOf = c => c.age ??= (r => c.role === 'kid' ? 6 + Math.floor(r() * 10) : c.role === 'old' ? 64 + Math.floor(r() * 22) : 20 + Math.floor(r() * 43))(rng(c.id * 57 + 5));
/** The traits somebody is born with. Always the same for the same person. */
function traits(c) {
  if (c.traits) return c.traits; const r = rng(c.id * 97 + 13), age = ageOf(c), first = c.name.split(' ')[0], w = SHE.has(first) ? 1 : HE.has(first) ? 0 : r() < .5 ? .75 : .25, grown = clamp((age - 11) / 6, 0, 1), fem = w > .5, rnd = (a, b) => a + r() * (b - a), bell = () => (r() + r() + r()) / 1.5 - 1;
  const kin = c.kin?.seed !== undefined ? rng(c.kin.seed * 31 + 7) : r, tone = clamp(kin() * 10 + (c.kin ? rnd(-.8, .8) : 0), 0, 9.99) | 0, dark = tone > 5, root = kin() * (dark ? 3 : HAIRS.length) | 0;
  const heavy = clamp(bell() * .8 + (age > 35 ? .12 : 0) - (age < 20 ? .25 : 0), -.7, 1), h = growth(age) * (1 + (w > .5 ? -.035 : .035) * grown + bell() * .055);
  const greyAt = rnd(42, 68), grey = age > greyAt ? clamp((age - greyAt) / 18, 0, 1) : 0, cut = [];
  const P = (L, ...a) => pickR(r, L, ...a); let hair = HAIRS[c.kin && r() < .7 ? root : r() * (dark ? 3 : HAIRS.length) | 0]; if (grey) hair = mixCol(hair, GREYS[Math.min(3, grey * 4 | 0)], .35 + .65 * grey); else if (age > 15 && age < 45 && r() < .05) hair = P([0x3f8f8a, 0xc0506a, 0x5a5fb0, 0xd8862c]);
  const bald = !fem && age > 30 && r() < (age - 25) / 75; let style;
  if (fem) style = age < 12 ? P(['braids', 'tail', 'bob', 'long', 'fringe']) : age > 62 ? P(['bun', 'bob', 'curls', 'short', 'sweep']) : P(['long', 'tail', 'bun', 'bob', 'curls', 'sweep', 'fringe', 'longf', 'short', 'cloth']); else style = bald ? P(['ring', 'crop', 'ring', 'shaved']) : age < 12 ? P(['fringe', 'short', 'curls', 'sweep']) : P(['short', 'quiff', 'sweep', 'crop', 'fringe', 'curls', 'short', 'quiff', 'tail', 'bun']);
  cut.push(...{ braids: ['cap', 'braids', 'fringe'], tail: ['cap', 'tail'], bob: ['cap', 'bob', r() < .5 ? 'fringe' : 'sweep'], long: ['cap', 'long', 'sweep'], longf: ['cap', 'long', 'fringe'], fringe: ['cap', 'fringe'], bun: ['cap', 'bun'], curls: ['curls'], short: ['cap'], sweep: ['cap', 'sweep'], quiff: ['cap', 'quiff'], crop: ['crop'], ring: ['ring'], shaved: [], cloth: ['cloth'] }[style]);
  if (!fem && age > 19) { const k = r(); if (k < .2) cut.push('beard'); else if (k < .28) cut.push('tache'); else if (k < .36) cut.push('goatee'); } if (fem && age > 13) cut.push('lashes'); if (r() < (age > 55 ? .6 : age < 3 ? 0 : age < 13 ? .12 : .24)) cut.push('glasses');
  c.h = h; return c.traits = { age, fem, w, h, heavy, tone, style, cut, hair, skin: mixCol(SKINS[tone], SKINS[Math.min(9, tone + 1)], r()), eye: P(dark ? EYES.slice(0, 2) : EYES), grown, r2: r() * 1e6 | 0, shoulders: bell(), frame: bell() };
}
/** What somebody has on. duty: at the place they work at; off: with coat, hat and shoes put away. */
function outfit(c, duty, off = false) {
  const t = traits(c), r = rng(t.r2), job = c.job?.t || c.trade || '', D = DRESS.find(d => d[0].test(job))?.[1] || {}, P = L => L[r() * L.length | 0], one = v => Array.isArray(v) ? P(v) : v, set = FABRIC[(r() < .33 ? c.p + 1 : c.p) % FABRIC.length], kid = t.age < 14, smart = r() < (D.smart || 0), W = [];
  let top = P(set.top), bottom = P(LEGS), over = P(set.over), accent = P(ACCENTS), shoe = P(SHOES), long = r() < .6, bare = false; const cold = r(), sort = r(), extra = r(), hat = r(), legs = r(), bag = r();
  if (kid) { bottom = r() < .4 ? P(set.over) : bottom; } if (smart) { top = P([0xeef0ee, 0xcfdce8, 0xe6d8c4, 0xb8c8d8, 0xe8d0cc, 0x3a4252]); W.push('collar'); if (!t.fem && extra < .5) W.push('tie'); if (cold < .6) { W.push('jacket', 'pocket'); over = P([0x2f3542, 0x4a4038, 0x5a5f68, 0x3c4a44, 0x6a5a48]); } long = true; }
  else if (sort < .18) W.push('collar', 'buttons'); else if (sort < .32) { W.push('hood', 'zip'); long = true; } else if (sort < .46) { W.push('jacket'); long = true; } else if (sort < .58) { W.push('stripes'); } else if (sort < .7) { W.push('neck', 'hem'); long = true; } else if (sort < .82) W.push('hem'); else if (sort < .9) W.push('stripe');
  if (!smart && !W.includes('jacket') && cold < .16) { W.push('jacket', 'tails'); long = true; } if (cold > .8) W.push('scarf');
  let skirt = t.fem && !D.trousers && !D.bottom && legs < .42; if (skirt) { const g = legs < .15; W.push(g ? 'gown' : 'skirt'); bare = !g && r() < .55; if (legs > .3 || g && r() < .6) bottom = top; else if (r() < .6) bottom = P(set.top); } else if (!D.trousers && !D.bottom && !smart && (kid ? legs < .4 : legs > .92)) bare = true; else if (legs > .75) W.push('wide');
  if (D.top) top = one(D.top); if (D.bottom !== undefined) bottom = D.bottom === 'top' ? top : one(D.bottom); if (D.over !== undefined && (duty || !D.at)) over = one(D.over); if (D.accent !== undefined && (duty || !D.at || D.day?.includes('visor'))) accent = D.accent; if (D.shoe) shoe = D.shoe; if (D.short) long = false; if (D.long) long = true;
  if (D.top && !D.smart) for (const k of ['stripes', 'stripe', 'hood', 'zip', 'collar', 'hem', 'tie']) { const i = W.indexOf(k); if (i >= 0) W.splice(i, 1); } if (D.day) W.push(...D.day);
  const drop = L => { for (const k of L) { let i; while ((i = W.indexOf(k)) >= 0) W.splice(i, 1); } }; let H = [...t.cut];
  if (duty && D.at) { if (D.at.includes('jacket') || D.at.includes('apron') || D.at.includes('vest')) drop(['jacket', 'tails', 'scarf', 'hood']); W.push(...D.at); } if (W.includes('vest') || W.includes('bib')) drop(['jacket', 'tails', 'scarf', 'hood', 'stripe', 'hem', 'tie', 'pocket']); if (W.includes('neck')) drop(['collar', 'tie', 'scarf']);
  const worn = W.find(k => HEADS.includes(k)); if (!worn && t.style !== 'cloth' && !duty) { if (hat < .07) W.push('beanie'); else if (hat < .1) W.push('visor'); else if (hat < .13) W.push('sunhat'); else if (hat < .16 && t.fem) W.push('band'); }
  if (!duty && t.age > 3) { if (c.role === 'kid' || bag < .1) W.push('pack'); else if (bag < .3) W.push('satchel'); if (t.age > 76 && extra < .6) W.push('cane'); }
  if (off) { drop(['jacket', 'tails', 'scarf', 'pack', 'satchel', 'cane', 'beanie', 'visor', 'sunhat', 'helmet', 'toque']); shoe = SOCKS[t.r2 & 3]; }
  const hats = W.filter(k => HEADS.includes(k)); if (hats.length) { H.push(hats[hats.length - 1]); if (hats.some(k => k !== 'band')) H = H.map(k => k === 'curls' ? 'bob' : k).filter(k => !['quiff', 'bun', 'sweep'].includes(k)); if (H.includes('bob') && !H.includes('cap')) H.push('cap'); }
  const coat = W.includes('jacket'), a = maskOf([...new Set(H)], HEADS), b = maskOf([...new Set(W.filter(k => WEAR.includes(k)))], WEAR); if (skirt && !bare) bare = 0;
  return { t, a, b, top, bottom, over, accent, shoe, sleeve: coat ? over : top, forearm: coat ? over : long ? top : t.skin, shin: bare ? t.skin : skirt ? mixCol(bottom, 0x20222a, .75) : bottom, W, H };
}
/** The same person with next to nothing on. */
function swimwear(c) { const o = outfit(c, false, true), s = o.t.skin, k = ACCENTS[o.t.r2 % ACCENTS.length]; return { ...o, a: maskOf(o.H.filter(h => o.t.cut.includes(h)), HEADS), b: 0, top: o.t.fem ? k : s, bottom: k, sleeve: s, forearm: s, shin: s, shoe: s }; }
/** Which look: 0 for the day, 1 at work, 2 without coat and shoes, 3 for a swim. */
const lookNo = (c, n = 0) => c.id * 4 + n, wearing = (c, q) => { const o = offNow(c); return o && o[2] === 3 ? 3 : onDuty(c, q) ? 1 : o ? 2 : 0; };
/** Write a look into the table. */
function setLook(i, o) {
  const t = o.t, k = i * LOOKN, x = (i % LOOKW) * LOOKN, y = Math.floor(i / LOOKW), at0 = (y * LOOKW * LOOKN + x) * 4, kid = 1 - t.grown, lip = mixCol(mixCol(t.skin, 0x8a2f2a, .42), 0x000000, .08);
  const col = [t.skin, t.hair, o.top, o.bottom, o.over, o.shoe, o.accent, t.eye, o.sleeve, o.forearm, o.shin, lip], f = t.w > .5 ? t.grown : 0, big = Math.max(0, t.heavy), num = [t.h, (1.07 + kid * .32 * (1 - (t.age / 17) * .4)) , 1 + t.heavy * .14 + kid * .06 + t.frame * .03, (1 - f * .1 + (1 - f) * t.grown * .05 - kid * .1) * (1 + t.shoulders * .04), 1 + f * .07 - (1 - f) * .02, big * .075 + (t.age > 45 && t.w < .5 ? .018 : 0), f * (.03 + big * .012), o.a, o.b, 1 + t.heavy * .16 - f * .07 + kid * .08, 0, 0];
  for (let j = 0; j < LOOKN; j++) { const q = at0 + j * 4, v = col[j]; const g = ((v >> 16) * .3 + (v >> 8 & 255) * .59 + (v & 255) * .11) * (j === 0 ? 0 : .22), s = j === 0 ? .97 : .74; lookData[q] = ((v >> 16) * s + g) / 255; lookData[q + 1] = ((v >> 8 & 255) * s + g) / 255; lookData[q + 2] = ((v & 255) * s + g) / 255; /* sunlight is strong: dyes a little softer than on paper */ lookData[q + 3] = num[j]; }
}
function dressAll() { for (const c of PEOPLE) { setLook(lookNo(c), outfit(c, false)); setLook(lookNo(c, 2), outfit(c, false, true)); setLook(lookNo(c, 3), swimwear(c)); setLook(lookNo(c, 1), c.baby ? outfit(c.baby, false) : outfit(c, true)); /* whoever is at home with a baby has no work clothes on: that look is the baby's */ } }
/** How tall somebody is beside a grown person, for what they carry and where they look. */
const tall = c => traits(c).h;
/** Are they where they work? Outdoors, and in a house they also live in, that is only the very spot; elsewhere the whole floor. */
const onDuty = (c, q) => { const j = c.job; if (!j || c.role === 'kid') return false; const s = q.a ? q.a.pl === q.b.pl ? q.b : null : q.s, pl = j.s.pl; return !!s && (s === j.s || s.pl === pl && !pl.out && pl !== c.bed.pl); };
