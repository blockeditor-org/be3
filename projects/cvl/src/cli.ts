import fs from 'node:fs'
import path from 'node:path'
import { enter, RunProblem, world } from './core.ts'
import { Poison } from './elab.ts'
import { outputs, recover, sweep, untouched, write, type Output } from './build.ts'
import { Compiler, deep, tooDeep, type Report } from './facts.ts'
import { printed } from './prims.ts'
import { hash, Store } from './store.ts'
import { format, parse, SyntaxProblem } from './syntax.ts'

const here = import.meta.dirname
/** Different whenever the compiler is. */
export const version = () => hash(fs.readdirSync(here).sort().map(f => { const s = fs.statSync(path.join(here, f)); return [f, s.size, s.mtimeMs] }).join())
export const lib = path.join(here, '../lib')
/** `store` is the name of the file with the facts, or null to keep them in memory. */
export function open(file: string, store: string | null = 'store'): { c: Compiler; mod: string } {
  const root = path.dirname(path.resolve(file)), mod = path.basename(file, '.cvl')
  return { c: new Compiler(new Store(store === null ? ':memory:' : path.join(root, '.cvl', store + '.db'), version()), root, lib), mod }
}
/** Nothing came of it, because the stack is too shallow. */
export class TooDeep extends Error {}
const HELP = `cvl check FILE             look for mistakes
cvl run FILE               run \`main\` while compiling
cvl build FILE [TEXT...]   write the folder \`build\` returns into out, given the texts (--release: every compiled text is clean, with no padding, --why: say what was redone)
cvl audit FILE [TEXT...]   compare what is stored with a build from nothing
cvl fmt FILE...            set the indentation`
function fmt(file: string): boolean {
  const t = fs.readFileSync(file, 'utf8')
  try { parse(t) } catch (e) { if (e instanceof SyntaxProblem) { console.log(`${file}:${e.line}:${e.col}: ${e.message}`); return false } throw e }
  const f = format(t); if (f !== t) fs.writeFileSync(file, f)
  return true
}
export function command(args: string[]): number {
  const t0 = performance.now(), flags = new Set(args.filter(a => a.startsWith('--'))), [cmd, ...files] = args.filter(a => !a.startsWith('--'))
  if (!['check', 'run', 'build', 'audit', 'fmt'].includes(cmd) || !files.length || (['check', 'run'].includes(cmd) && files.length > 1)) { console.log(HELP); return 1 }
  const lost = (cmd === 'fmt' ? files : files.slice(0, 1)).filter(f => !fs.existsSync(f)); if (lost.length) { for (const f of lost) console.log(`there is no file ${f}`); return 1 }
  if (cmd === 'fmt') return files.map(fmt).includes(false) ? 1 : 0
  const [file, ...given] = files
  const { c, mod } = open(file)
  try {
    if (recover(c)) console.log('Finished a build that was interrupted')
    // A build of the same files that left everything in place has nothing to look for.
    const asked = JSON.stringify([c.store.now, mod, given, flags.has('--release')]), same = cmd === 'build' && c.store.meta('built') === asked ? untouched(c) : null
    if (same) { for (const p of same) console.log(`${p}: unchanged`); console.log(summary([], t0)); return 0 }
    const show = (rs: Report[]) => { for (const r of rs) console.log(c.describe(r) + '\n'); return rs.length }
    if (show(c.problems(mod))) { c.store.save(); return 1 }
    if (cmd === 'check') console.log('No mistakes')
    if (cmd === 'run') { if (!c.store.get('look', mod + '#main')) { console.log('there is no `main`'); return 1 } const say = () => { for (const p of printed) console.log(p) }; try { c.run(() => enter(world.value(mod + '#main'), [])) } catch (e) { if (deep || !tooDeep(e)) say(); throw e } say() }
    if (cmd === 'build' || cmd === 'audit') {
      // Facts for a release differ, so they are kept apart. What was written to `out` is known in one place.
      const r = flags.has('--release') ? open(file, 'release').c : c; if (r !== c) { r.clean = true; r.problems(mod) }
      const { outs, errs } = outputs(r, mod, given)
      if (show(errs)) { c.store.save(); return 1 }
      if (cmd === 'audit') { const d = audit(file, c, outs, given); console.log(d.length ? `${d.length} differ:\n  ${d.join('\n  ')}` : 'Same as a build from nothing'); return d.length ? 1 : 0 }
      for (const w of write(c, outs, flags.has('--crash-before') ? 1 : flags.has('--crash-during') ? 2 : 0)) console.log(`${w.path}: ${w.bytes ? `${w.bytes} of ${w.size} bytes written in ${w.places} place${w.places === 1 ? '' : 's'}` : w.cut ? `cut to ${w.size} bytes` : 'unchanged'}`)
      for (const s of sweep(c, outs)) console.log(s.kept ? `${s.path}: not part of the build any more, but kept because someone changed it` : `${s.path}: removed`)
      console.log(summary(r.store.ran, t0))
      if (flags.has('--why')) for (const k of r.store.ran) console.log('  ' + k)
      if (r !== c) { r.store.save(); r.store.close() }
      c.store.set('built', asked)
    }
    c.store.save(); return 0
  } catch (e) {
    if (e instanceof RunProblem) { console.log(e.message); return 1 }
    if (e instanceof Poison) { console.log('this depends on something with a mistake: ' + e.message); return 1 }
    if (!deep && tooDeep(e)) throw new TooDeep()
    if (tooDeep(e)) { console.log('this goes too deep'); return 1 }
    throw e
  } finally { c.store.close() }
}
const summary = (ran: string[], t0: number) => { const redone = (k: string) => ran.filter(r => r.startsWith(k + ' ')).length; return `${redone('body')} definitions checked, ${redone('unit')} pieces compiled, ${ran.length} facts redone, ${(performance.now() - t0).toFixed(0)} ms` }
/** Rebuilds everything in memory, with the interpreter alone, and lists each fact and file that isn't the same. Layouts are taken over, and checked. */
export function audit(file: string, c: Compiler, outs: Output[], given: string[]): string[] {
  const x = open(file, null); x.c.often = Infinity; x.c.adopted = c; x.c.problems(x.mod); const fresh = outputs(x.c, x.mod, given), bad = [...x.c.flaws, ...differences(c, x.c)]
  outs.forEach((o, i) => { if (!o.bytes().equals(fresh.outs[i].bytes())) bad.push(o.path) })
  x.c.store.close(); return bad
}
/** Facts from a build from nothing that the stored build doesn't agree with. */
export function differences(c: Compiler, fresh: Compiler): string[] {
  c.use(); const bad: string[] = []
  for (const [k, v] of fresh.store.all()) if (!k.startsWith('file ')) { const i = k.indexOf(' '); if (JSON.stringify(c.store.get(k.slice(0, i), k.slice(i + 1))) !== JSON.stringify(v)) bad.push(k) }
  return bad
}
