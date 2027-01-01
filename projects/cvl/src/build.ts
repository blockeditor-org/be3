// Collects the files that `build` returns and writes what differs.
import fs from 'node:fs'
import path from 'node:path'
import { RunProblem } from './core.ts'
import { Poison } from './elab.ts'
import type { Compiler, Report } from './facts.ts'
import { apply, patch, type Write } from './link.ts'
import { hash } from './store.ts'

/** `id` is the same only if the text is, and is known without putting the text together. */
export type Output = { path: string; id: string; text: () => string }
/** Every file `build` returns. They go in `out`, beside the file being built. */
export function outputs(c: Compiler, mod: string, args: string[]): { outs: Output[]; errs: Report[] } {
  if (!c.store.get('look', mod + '#build')) throw new RunProblem('there is no `build`')
  const folder = c.store.get('folder', mod + '|' + JSON.stringify(args)), outs: Output[] = [], errs: Report[] = [], paths = new Set<string>()
  if (folder.err?.poison) throw new RunProblem('`build` depends on something with a mistake')
  if (folder.err) return { outs, errs: folder.errs ?? [folder.err] }
  for (const f of folder.files) {
    if (!f.path || path.posix.isAbsolute(f.path) || path.posix.normalize(f.path) !== f.path || /^\.\.?(\/|$)|\/$|\\/.test(f.path)) throw new RunProblem(`"${f.path}" isn't the path of a file in a folder`)
    for (let p = f.path; p !== '.'; p = path.posix.dirname(p)) if (paths.has(p)) throw new RunProblem(p === f.path ? `two files are called ${p}` : `${p} is both a file and a folder`)
    if ([...paths].some(p => p.startsWith(f.path + '/'))) throw new RunProblem(`${f.path} is both a file and a folder`)
    paths.add(f.path)
    try { outs.push({ path: path.posix.join('out', f.path), id: hash(JSON.stringify(c.parts(f.text))), text: () => { c.use(); return c.text(f.text) } }) }
    catch (e) {
      if (e instanceof Poison) throw new RunProblem(`${f.path} depends on something with a mistake`)
      if (!(e instanceof RunProblem) || !e.errs) throw e
      for (const r of e.errs) if (!errs.some(x => x.g === r.g && x.id === r.id && x.message === r.message)) errs.push({ ...r, notes: [...r.notes, `found while building ${f.path}`] })
    }
  }
  return { outs, errs }
}
type Done = { id: string; size: number; mtime: number }
/** Is this file still as the last build left it? */
const ours = (file: string, was: Done | null) => { const st = fs.statSync(file, { throwIfNoEntry: false }); return !!st && !!was && st.size === was.size && st.mtimeMs === was.mtime }
/** Removes what an earlier build wrote and this one doesn't have, unless someone else changed it since. */
/** The files of the last build, if they are all as it left them. */
export function untouched(c: Compiler): string[] | null { const old: string[] = c.store.meta('outputs') ?? []; return old.every(p => ours(path.resolve(c.root, p), c.store.meta('file ' + p))) ? old : null }
export function sweep(c: Compiler, outs: Output[]): { path: string; kept: boolean }[] {
  const now = outs.map(o => o.path), old: string[] = c.store.meta('outputs') ?? [], gone = old.filter(p => !now.includes(p)).map(p => {
    const file = path.resolve(c.root, p), mine = ours(file, c.store.meta('file ' + p)), there = fs.existsSync(file)
    if (mine) { fs.unlinkSync(file); for (let d = path.dirname(file); d !== c.root && !fs.readdirSync(d).length; d = path.dirname(d)) fs.rmdirSync(d) }
    return { path: p, kept: there && !mine }
  })
  c.store.set('outputs', now)
  return gone
}
export type Written = { path: string; bytes: number; places: number; size: number; cut: boolean }
type Plan = { file: string; path: string; id: string; size: number; writes: Write[] }
/** Patches the files. The plan is stored before anything is written, so an interrupted build can be finished later. Saving the store says that this one was. */
export function write(c: Compiler, outs: Output[], crash = 0): Written[] {
  const plans = outs.map((o): Plan => {
    const file = path.resolve(c.root, o.path), was: Done | null = c.store.meta('file ' + o.path)
    if (was?.id === o.id && ours(file, was)) return { file, path: o.path, id: o.id, size: was.size, writes: [] }
    const now = Buffer.from(o.text()), st = fs.statSync(file, { throwIfNoEntry: false })
    return { file, path: o.path, id: o.id, size: now.length, writes: patch(st?.isFile() ? fs.readFileSync(file) : null, now) }
  })
  // A file that only got shorter has nothing to write and still has to be cut.
  const long = (p: Plan) => (fs.statSync(p.file, { throwIfNoEntry: false })?.size ?? 0) > p.size, done = plans.map(p => ({ path: p.path, bytes: p.writes.reduce((n, w) => n + w.bytes.length, 0), places: p.writes.length, size: p.size, cut: long(p) })), busy = plans.filter(p => p.writes.length || long(p))
  if (busy.length) {
    c.store.set('outputs', [...new Set([...(c.store.meta('outputs') ?? []), ...outs.map(o => o.path)])])
    c.store.set('journal', busy.map(p => ({ ...p, writes: p.writes.map(w => [w.off, w.bytes.toString('base64')]) })))
    c.store.save()
  }
  if (crash === 1) process.exit(9)
  for (const p of busy) { apply(p.file, p.size, crash === 2 ? p.writes.slice(0, p.writes.length >> 1) : p.writes); if (crash === 2) process.exit(9) }
  finish(c, plans)
  return done
}
function finish(c: Compiler, plans: { file: string; path: string; id: string }[]) {
  for (const p of plans) {
    const s = fs.statSync(p.file), was: Done | null = c.store.meta('file ' + p.path)
    if (was?.id !== p.id || was.size !== s.size || was.mtime !== s.mtimeMs) c.store.set('file ' + p.path, { id: p.id, size: s.size, mtime: s.mtimeMs })
  }
  if (c.store.meta('journal')?.length) c.store.set('journal', [])
}
/** Finishes a build that was interrupted. */
export function recover(c: Compiler): boolean {
  const j = c.store.meta('journal'); if (!j?.length) return false
  for (const p of j) apply(p.file, p.size, p.writes.map(([off, b]: any) => ({ off, bytes: Buffer.from(b, 'base64') })))
  finish(c, j); return true
}
