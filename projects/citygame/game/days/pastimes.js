// What people do for themselves. Everybody has something they like, chosen by their seed, their age and a little by their work, and in
// most homes there is a corner for it: u.nooks in game/city/parlour.js keeps the room, life/keepsakes.js puts there what it takes, and
// whoever it belongs to spends free evenings at it (their day) and has their hands on it (life/chores.js).
/** [name, what the hands do at it (CHORE), how much it comes up, by which work more often] */
const PASTIMES = [['music', 'play', 1.3, /teach|bar|stall/], ['chess', 'ponder', 1, /clerk|account|librar/], ['sewing', 'sew', 1, /tailor|launder|net|rope/], ['models', 'build', 1, /mechan|crane|dock|rail/], ['plants', 'plant', 1.2, /grow|garden|cook|bio/], ['birds', 'read', .8, /weir|reed|garden/], ['stars', 'write', .8, /research|lab|navig|orbit/], ['running', 'write', .7, /carr|deliver|post/], ['painting', 'touch', 1.1, /paint|design|model/], ['radio', 'build', .9, /technic|engine|lift/], ['weaving', 'knit', .9, /nurs|weav|launder/], ['clay', 'mould', .8, /cook|bak|glass/], ['writing', 'type', .9, /office|edit|write|recept/], ['books', 'read', 1, /librar|teach/]];
const HOBBY = Object.fromEntries(PASTIMES.map(q => [q[0], q])), CHILDS = ['drawing', 'drawing', 'drawing', 'models'], PUPILS9 = ['homework', 'homework', 'music', 'radio', 'painting', 'models', 'chess'];
Object.assign(HOBBY, { drawing: ['drawing', 'write'], homework: ['homework', 'write'], cot: ['cot', 'read'] });
/** What somebody likes; the k-th thing, for whoever has room for more than one. */
function hobbyOf(c, k = 0) {
  const q = hsh(c.id, 71 + k * 5, 3); if (c.age < 11) return CHILDS[(q * CHILDS.length + k * 3 | 0) % CHILDS.length]; if (c.age < 18) return PUPILS9[(q * PUPILS9.length + k * 3 | 0) % PUPILS9.length];
  const job = c.job?.t || c.trade || '', W = PASTIMES.map(h => h[2] * (h[3].test(job) ? 2.2 : 1) * (c.age > 70 && h[0] === 'running' ? 0 : 1)); let a = q * W.reduce((s, w) => s + w, 0), i = 0; while (i < W.length - 1 && (a -= W[i]) > 0) i++; return PASTIMES[(i + k * 5) % PASTIMES.length][0];
}
/** Whose corner is it: the i-th in a home of these people, in the bedroom rm or, with -1, in the room they share. [who, what for], or null where nobody has a use for it. */
function nookOwner(L, rm, i) {
  const baby = L.find(c => c.baby); if (baby && !i && (rm < 0 || rm === baby.bed.rm)) return [baby, 'cot']; const E = L.filter(c => c.age > 5 && (rm < 0 || c.bed.rm === rm)).sort((a, b) => hsh(a.id, 9, 7) - hsh(b.id, 9, 7)); if (!E.length) return null; if (rm < 0 && baby) i--; const c = E[i % E.length]; return [c, hobbyOf(c, i / E.length | 0)];
}
/** The place at home where somebody follows it, if they have one. */
function nookOf(c) {
  if (c.nook !== undefined) return c.nook; const L = c.house.who.filter(o => o.bed.pl === c.bed.pl && o.bed.u === c.bed.u), N = {}; for (const o of L) o.nook = null;
  for (const s of c.bed.pl.slots) if (s.k === 'pastime' && s.u === c.bed.u) { const rm = s.rm ?? -1, q = nookOwner(L, rm, N[rm] = (N[rm] ?? -1) + 1); s.for = q; if (q && s.n >= 0 && !q[0].nook && q[1] !== 'cot') q[0].nook = s; } return c.nook ??= null;
}
/** What they say about it while they are at it. */
const SAYS9 = { music: 'I only ever get the left hand right.', chess: 'White has a way out of this. I just cannot see it.', sewing: 'It will be a coat when it is done.', models: 'The glue has to dry before I can go on.', plants: 'They like it when somebody talks to them.', birds: 'I am writing down which ones came today.', stars: 'It is clear enough to see something tonight.', running: 'I write down how far I got every day.', painting: 'Do not look yet, it is not finished.', radio: 'Listen. Somebody is sending again.', weaving: 'One more row, then I stop. I said that an hour ago.', clay: 'This one is meant to be a bowl.', writing: 'I have been on this page for a week.', books: 'Just to the end of the chapter.', drawing: 'This is our house, and that is the train.', homework: 'It is due tomorrow.' };
