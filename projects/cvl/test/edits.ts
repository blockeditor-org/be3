// Makes random edits. After each one, updates the stored build and compares it with a build from nothing, for which nothing is turned into JavaScript.
//   node test/edits.ts SEED EDITS [pig|cards|basics|proofs|programs|waiting]
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import vm from 'node:vm'
import { outputs, recover, sweep, write } from '../src/build.ts'
import { differences, open } from '../src/cli.ts'
import { enter, RunProblem, world } from '../src/core.ts'
import { start } from './host.ts'
import { Host, playOut } from './player.ts'
import { printed } from '../src/prims.ts'
import type { Compiler } from '../src/facts.ts'

let seed = Number(process.argv[2] ?? 1) * 7919 + 1
const random = (n: number) => { seed = (seed * 48271) % 2147483647; return seed % n }
const pick = <T>(xs: T[]): T => xs[random(xs.length)]
const which = process.argv[4] ?? 'pig', both = ['programs', 'waiting'], builds = ['pig', 'cards', ...both], plays = ['pig', ...both], from = path.join(import.meta.dirname, both.includes(which) ? '.' : '../examples'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), files = which === 'pig' ? ['pig.cvl', 'dice.cvl', 'dice-js.cvl', 'dice-rules.cvl', 'page.cvl', 'squeeze.cvl', 'runtime.js'] : which === 'cards' ? ['hoyle.cvl', ...(fs.readdirSync(path.join(from, 'cards'), { recursive: true }) as string[]).filter(f => /^(games.)?\w[\w-]*\.(cvl|js|css)$/.test(f) && f !== 'hoyle.cvl').sort()].map(f => path.join('cards', f)).concat(fs.readdirSync(path.join(from, 'table')).filter(f => /^\w[\w-]*\.(cvl|js|css)$/.test(f)).sort().map(f => path.join('table', f))) : [which + '.cvl']
for (const f of files) { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.copyFileSync(path.join(from, f), path.join(dir, f)) }
const read = (f: string) => fs.readFileSync(path.join(dir, f), 'utf8'), main = path.join(dir, files[0]), root = path.dirname(main)
// A few of the card games are enough here, and test/cards.ts plays them all.
const games = which === 'cards' ? ['hearts', 'last-card', 'rummy'] : []
if (games.length) { const f = path.join(dir, files[0]), s = fs.readFileSync(f, 'utf8'); fs.writeFileSync(f, s.replace(/(games: List\(CardGame\) = )\(.*\)/, `$1(${games.map(g => g.replace(/-./g, x => x[1].toUpperCase())).join(', ')})`)) }
/** How a game went, or why it stopped. It is null if it took too long. */
const how = (bytes: Uint8Array): string | null => {
  const module = new WebAssembly.Module(new Uint8Array(bytes));
  (globalThis as any).playing = () => { const r = playOut(module, new Host.Game(module, 1).show(0).seating?.best ?? 2, 1, { most: 400 }); return JSON.stringify([r.choices, r.winners, r.log]) }
  try { return vm.runInThisContext('playing()', { timeout: 3000 }) } catch (x: any) { return x.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT' ? null : `it stopped: ${x.message}` }
}
let count = 0
const edits: Record<string, (s: string, f: string) => string> = {
  number: s => { const all = [...s.matchAll(/\b\d+\b/g)]; if (!all.length) return s; const m = pick(all); return s.slice(0, m.index) + random(120) + s.slice(m.index! + m[0].length) },
  comment: s => { const l = s.split('\n'); l.splice(random(l.length), 0, '// note ' + ++count); return l.join('\n') },
  blank: s => { const l = s.split('\n'); l.splice(random(l.length), 0, ''); return l.join('\n') },
  words: s => { const all = [...s.matchAll(/"([a-zA-Z ]{4,})"/g)]; if (!all.length) return s; const m = pick(all); return s.slice(0, m.index) + `"${m[1]}${pick([' now', ' again and again and again', ''])}"` + s.slice(m.index! + m[0].length) },
  deleteLine: s => { const l = s.split('\n'); l.splice(random(l.length), 1); return l.join('\n') },
  swapLines: s => { const l = s.split('\n'), i = random(l.length - 1); [l[i], l[i + 1]] = [l[i + 1], l[i]]; return l.join('\n') },
  deleteWord: s => { const all = [...s.matchAll(/[A-Za-z]+/g)], m = pick(all); return s.slice(0, m.index) + s.slice(m.index! + m[0].length) },
  copyWord: s => { const all = [...s.matchAll(/[A-Za-z]+/g)], m = pick(all), n = pick(all); return s.slice(0, m.index) + n[0] + s.slice(m.index! + m[0].length) },
  moveDefinition: s => { const p = s.split(/\n(?=\w[^\n]*:)/); if (p.length < 3) return s; const [x] = p.splice(1 + random(p.length - 1), 1); p.splice(1 + random(p.length), 0, x.endsWith('\n') ? x : x + '\n'); return p.join('\n') },
  add: (s, f) => f !== 'pig.cvl' ? s : (n => s.replace(/\n {4}takeTurn\(\)/, `\n    takeTurn()\n    extra${n}()`) + `\nextra${n} "do extra thing ${n}" := () {\n${'  score += 1\n'.repeat(1 + random(6))}}\n`)(++count),
  grow: (s, f) => f !== 'pig.cvl' ? s : s.replace(/\n {2}turnTotal = 0/, '\n  turnTotal = 0' + '\n  score += 0'.repeat(random(12))),
  title: (s, f) => f !== 'pig.cvl' ? s : s.replace(/(CardGame|Page)\(title: "\w+"/g, (_, it) => `${it}(title: "Pig${random(50)}"`),
  file: (s, f) => f !== 'pig.cvl' ? s : / {4}File\("play\.js"/.test(s) ? s.replace(/ {4}File\("play\.js"/, '    File("web/play.js"') : s.replace('File("web/play.js"', 'File("play.js"'),
  // Text from a compiler joined with more, and looked at while building.
  join: (s, f) => f !== 'pig.cvl' ? s : s.includes('"// \\(') ? s.replace(/"\/\/ .*play\)"/, 'play') : s.replace(/(File\("[\w./]*play\.js", )play\)/, (_, a) => `${a}"// \\(${pick(['play.length()', 'squeeze(play).length()', '1'])}) is ${random(99)}\\n\\(play)")`),
  layout: (s, f) => f !== 'pig.cvl' ? s : s.includes('.clean') ? s.replace(', layout: .clean', '') : s.replace(/compile\(game\)/, 'compile(game, layout: .clean)'),
  circle: (s, f) => f !== 'pig.cvl' ? s : s.includes('ping :=') ? s.replace(/\nping := [^]*?\n}\n/, '\n') : s + '\nping := () {\n  pong()\n}\n\npong := () {\n  ping()\n}\n',
  compiler: (s, f) => f !== 'dice-js.cvl' ? s : s.replace(/ >= \\\(| > \\\(/, m => m === ' >= \\(' ? ' > \\(' : ' >= \\('),
}
const last: Record<string, string> = {}; let good = 0, wrong = 0, bytes = 0, sizes = 0, ms = 0, redone = 0, facts = 0, played = 0
const total = Number(process.argv[3] ?? 60)
for (let e = 0; e < total; e++) {
  const broken = Object.keys(last), f = broken.length ? broken[0] : pick(files.filter(f => f.endsWith('.cvl') && (!games.length || !f.includes('games/') || games.some(g => f.endsWith(`/${g}.cvl`))))), kind = broken.length ? 'undo' : pick(Object.keys(edits)), was = read(f)
  if (kind === 'undo') { fs.writeFileSync(path.join(dir, f), last[f]); delete last[f] } else fs.writeFileSync(path.join(dir, f), edits[kind](was, f))
  const t = performance.now(), a = open(main); recover(a.c)
  const all = (c: Compiler, mod: string) => { if (!builds.includes(which)) return { outs: [], errs: [] }; try { return outputs(c, mod, []) } catch (x) { if (x instanceof RunProblem) return { outs: [], errs: [{ g: mod + '#build', id: 0, message: x.message, notes: [] }] }; throw x } }
  const errs = a.c.problems(a.mod), built = errs.length ? null : all(a.c, a.mod)
  if (built && !built.errs.length) { const w = write(a.c, built.outs); sweep(a.c, built.outs); bytes += w.reduce((n, x) => n + x.bytes, 0); sizes += w.reduce((n, x) => n + x.size, 0); good++ } else a.c.store.save()
  ms += performance.now() - t; redone += a.c.store.ran.length
  const b = open(main, null); b.c.often = Infinity; b.c.adopted = a.c; const errs2 = b.c.problems(b.mod), built2 = errs2.length ? null : all(b.c, b.mod); facts += b.c.store.ran.length
  const bad = [...b.c.flaws, ...differences(a.c, b.c)], clean = () => cleaned ??= (() => { const x = open(main, null); x.c.clean = true; x.c.problems(x.mod); return all(x.c, x.mod) })(); let cleaned: ReturnType<typeof all> | undefined, silent = false
  const text = (es: any[] | undefined) => JSON.stringify(es ?? null)
  if (text(errs) !== text(errs2)) bad.push('mistakes')
  if (errs.some(x => x.message.startsWith('this depends on'))) bad.push(`no mistake is reported where it is: ${errs[0].g}`)
  if (text(built?.errs) !== text(built2?.errs)) bad.push('target mistakes')
  if (built?.outs.length && !built.errs.length) {
    const there = fs.readdirSync(path.join(root, 'out'), { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => path.relative(root, path.join(f.parentPath, f.name))).sort()
    if (there.join() !== built.outs.map(o => o.path).sort().join()) bad.push(`out holds ${there}`)
  }
  // What the JavaScript printed, if it ended. Then the other targets do too.
  let said: string | null = null
  if (built && !built.errs.length) built.outs.forEach((o, i) => {
    if (which === 'cards' && o.path.endsWith('.wasm') && path.dirname(o.path).endsWith(games[e % games.length])) { // one of the games, patched and from nothing
      const [x, y] = [fs.readFileSync(path.join(root, o.path)), clean().outs[i].bytes()].map(how)
      if (x === null || y === null) silent = true; else if (x !== y) { bad.push(`${o.path} plays differently`); if (process.env.SHOW) console.log(`--- patched\n${x.slice(-600)}\n--- fresh\n${y.slice(-600)}`) } else played++
    }
    if (!built2!.outs[i]?.bytes().equals(fs.readFileSync(path.join(root, o.path)))) bad.push(`${o.path} is wrong`)
    if (o.path.endsWith('.wasm') && said !== null) for (const [what, bytes] of [['patched', fs.readFileSync(path.join(root, o.path))], ['clean', clean().outs[i].bytes()]] as const) {
      const p = start(bytes); let limit = false
      try { for (let at = p.it.main(0); at;) at = p.it.main(at) } catch (e: any) { limit = /too large|no memory|plain letters/.test(e.message); p.lines.push('Error') }
      const own = (ls: string[]) => ls.filter(l => !l.startsWith('player ')).join('\n')   // what players see of each other while they choose at once isn't the same in turn
      if (!limit && own(p.lines) !== own(said.split('\n'))) { bad.push(`the ${what} module differs`); if (process.env.SHOW) { const a = said.split('\n'), i = a.findIndex((l, i) => l !== p.lines[i]); console.log(`line ${i}: ${a[i]}\n  module: ${p.lines[i]}`) } }
    }
    if (plays.includes(which) && o.path.endsWith('.js')) {
      const rel = path.join(dir, 'fresh.js'); fs.writeFileSync(rel, clean().outs[i].bytes())
      const go = (f: string) => {                                     // stops after 3000 lines, or when a loop does nothing at all
        const out: string[] = []; let cut = false; const later: (() => void)[] = [], stop = new Error('stop')
        const box = { console: { log: (x: string) => { out.push(x); if (out.length > 3000) throw stop } }, process: { argv: ['', '', '7'], getBuiltinModule: () => null, exit: () => { throw stop } }, setImmediate: (g: () => void) => later.push(g) }
        try { vm.createContext(box); vm.runInContext(fs.readFileSync(f, 'utf8'), box, { timeout: 300 }); (box as any).later = () => later.forEach(g => g()); vm.runInContext('later()', box, { timeout: 300 }) } catch (x: any) { if (x.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT') cut = true; else if (x !== stop) out.push(x.name) }
        return { cut, text: out.join('\n').replace(/f_\d+/g, 'f') }      // a function's own source shows its name
      }
      const x = go(path.join(dir, o.path)), y = go(rel); if (x.cut || y.cut || !x.text) silent = true; else played++
      // What the program means while compiling is what every target has to make of it.
      said = x.cut ? null : x.text.replace('RangeError', 'Error')
      if (both.includes(which) && !x.cut) { b.c.use(); printed.length = 0; try { b.c.run(() => enter(world.value(b.mod + '#main'), [])) } catch (e) { if (!(e instanceof RunProblem) && !(e instanceof RangeError)) throw e; printed.push('Error') } if (printed.join('\n') !== said) { bad.push('the target and the interpreter differ'); if (process.env.SHOW) { const a = printed, b = x.text.split('\n'), i = a.findIndex((l, i) => l !== b[i]); console.log(`line ${i}: ${a[i]}\n  target: ${b[i]}`) } } }
      // How far a game got when its time ran out depends on the machine, so only what both printed is compared then.
      if (x.cut || y.cut ? !x.text.startsWith(y.text) && !y.text.startsWith(x.text) : x.text !== y.text) { bad.push('the patched game plays differently'); if (process.env.SHOW) { console.log('--- patched\n' + x.text.slice(0, 300) + '\n--- fresh\n' + y.text.slice(0, 300)); console.log(o.bytes().toString().replace(/ +/g, ' ').slice(-1500)) } }
    }
  })
  a.c.store.save(); a.c.store.close(); b.c.store.close()
  // A mistake is undone by the next edit, and so is a game that says nothing or never ends, which would show little from then on.
  if ((errs.length || built?.errs.length || silent) && kind !== 'undo') last[f] = was
  if (bad.length) { wrong++; console.log(`edit ${e} (${kind} ${f}): ${bad.length} differ: ${bad.slice(0, 4).join(', ')}`); if (wrong > 4) break }
}
console.log(`${which}, seed ${process.argv[2] ?? 1}: ${total} edits, ${good} built, ${wrong} wrong, ${played} played to the end. Average ${(ms / total).toFixed(0)} ms, ${(redone / total).toFixed(0)} of ${(facts / total).toFixed(0)} facts redone, ${(bytes / Math.max(1, good)).toFixed(0)} of ${(sizes / Math.max(1, good)).toFixed(0)} bytes written`)
process.exitCode = wrong ? 1 : 0
