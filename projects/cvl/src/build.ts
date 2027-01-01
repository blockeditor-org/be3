import fs from 'node:fs'
import path from 'node:path'
import { RunProblem } from './core.ts'
import type { Compiler, Report } from './facts.ts'
import { apply, link, plain, type Piece, type State, type Write } from './link.ts'

export type Output = { path: string; pieces: Piece[]; padding: string; fixed: boolean }
/** Every file `build` returns, in pieces. They go in `out`, beside the file being built. */
export function outputs(c: Compiler, mod: string, args: string[]): { outs: Output[]; errs: Report[] } {
  if (!c.store.get('look', mod + '#build')) throw new RunProblem('there is no `build`')
  const folder = c.store.get('folder', mod + '|' + JSON.stringify(args)), outs: Output[] = [], errs: Report[] = [], paths = new Set<string>()
  if (folder.err?.poison) throw new RunProblem('`build` depends on something with a mistake')
  if (folder.err) return { outs, errs: [folder.err] }
  for (const [k, t] of Object.entries(folder.made)) c.made.set(k, t)
  for (const f of folder.files) {
    if (!f.path || path.posix.isAbsolute(f.path) || path.posix.normalize(f.path) !== f.path || /^\.\.?(\/|$)|\/$|\\/.test(f.path)) throw new RunProblem(`"${f.path}" isn't the path of a file in a folder`)
    for (let p = f.path; p !== '.'; p = path.posix.dirname(p)) if (paths.has(p)) throw new RunProblem(p === f.path ? `two files are called ${p}` : `${p} is both a file and a folder`)
    if ([...paths].some(p => p.startsWith(f.path + '/'))) throw new RunProblem(`${f.path} is both a file and a folder`)
    paths.add(f.path); const out = path.posix.join('out', f.path)
    if (f.text !== undefined) { outs.push({ path: out, pieces: [{ key: '^first', chunk: [f.text] }], padding: '', fixed: true }); continue }
    const refs = (chunk: any[]) => chunk.flatMap(x => x.r ? [x.r] : []), seen = new Set<string>(), todo = [f.main, ...refs(f.first), ...refs(f.last)], pieces: Piece[] = [{ key: '^first', chunk: f.first }]
    for (const g of todo) {
      if (seen.has(g)) continue; seen.add(g)
      const u = c.store.get('unit', [f.unit, f.op, g].join('|'))
      if (!u.err) { pieces.push({ key: g, chunk: u.chunk }); todo.push(...refs(u.chunk)) } else if (!u.err.poison) errs.push({ ...u.err, notes: [...u.err.notes, `found while compiling ${f.path}`] })
    }
    pieces.push({ key: '^last', chunk: f.last }); outs.push({ path: out, pieces, padding: f.padding, fixed: f.fixed })
  }
  return { outs, errs }
}
/** Removes what an earlier build wrote and this one doesn't have, unless someone else changed it since. */
export function sweep(c: Compiler, outs: Output[]): { path: string; kept: boolean }[] {
  const now = outs.map(o => o.path), old: string[] = c.store.meta('outputs') ?? [], gone = old.filter(p => !now.includes(p)).map(p => {
    const file = path.resolve(c.root, p), st = fs.statSync(file, { throwIfNoEntry: false }), was = c.store.meta('link ' + p), ours = !!st && !!was && st.size === was.size && st.mtimeMs === was.mtime
    if (ours) { fs.unlinkSync(file); for (let d = path.dirname(file); d !== c.root && !fs.readdirSync(d).length; d = path.dirname(d)) fs.rmdirSync(d) }
    return { path: p, kept: !!st && !ours }
  })
  c.store.save(() => c.store.set('outputs', now))
  return gone
}
export type Written = { path: string; bytes: number; places: number; size: number; moved: number }
/** Patches the outputs. The plan is stored before anything is written, so an interrupted build can be finished later. */
export function write(c: Compiler, outs: Output[], crash = 0): Written[] {
  const plans: { file: string; state: State; writes: Write[]; moved: number; path: string }[] = []
  for (const o of outs) {
    const file = path.resolve(c.root, o.path), old = c.store.meta('link ' + o.path)
    plans.push({ file, path: o.path, ...link(file, old, o.pieces, o.padding, o.fixed) })
  }
  const busy = plans.filter(p => p.writes.length)
  c.store.save(() => {
    c.store.set('outputs', [...new Set([...(c.store.meta('outputs') ?? []), ...outs.map(o => o.path)])])
    if (busy.length) c.store.set('journal', busy.map(p => ({ file: p.file, path: p.path, state: p.state, writes: p.writes.map(w => [w.off, w.bytes.toString('base64')]) })))
  })
  if (crash === 1) process.exit(9)
  for (const p of busy) { apply(p.file, p.state.size, crash === 2 ? p.writes.slice(0, p.writes.length >> 1) : p.writes); if (crash === 2) process.exit(9) }
  finish(c, busy)
  return plans.map(p => ({ path: p.path, bytes: p.writes.reduce((n, w) => n + w.bytes.length, 0), places: p.writes.length, size: p.state.size, moved: p.moved }))
}
function finish(c: Compiler, plans: { file: string; path: string; state: State }[]) {
  c.store.save(() => { for (const p of plans) { const s = fs.statSync(p.file); c.store.set('link ' + p.path, { ...p.state, size: s.size, mtime: s.mtimeMs }) } if (plans.length) c.store.set('journal', []) })
}
/** Finishes a build that was interrupted. */
export function recover(c: Compiler): boolean {
  const j = c.store.meta('journal'); if (!j?.length) return false
  for (const p of j) apply(p.file, p.state.size, p.writes.map(([off, b]: any) => ({ off, bytes: Buffer.from(b, 'base64') })))
  finish(c, j); return true
}
export function release(c: Compiler, outs: Output[]) { for (const o of outs) { const f = path.resolve(c.root, o.path); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, plain(o.pieces, o.fixed)) } }
