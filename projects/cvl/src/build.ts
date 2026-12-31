import fs from 'node:fs'
import path from 'node:path'
import { RunProblem } from './core.ts'
import type { Compiler, Report } from './facts.ts'
import { apply, link, plain, type Piece, type State, type Write } from './link.ts'

export type Output = { path: string; pieces: Piece[]; padding: string; fixed: boolean }
/** Works out every piece of every output that `build` asks for. */
export function outputs(c: Compiler, mod: string): { outs: Output[]; errs: Report[] } {
  const g = mod + '#build'; if (!c.store.get('look', g)) throw new RunProblem('there is no `build`')
  const b = c.want('body', g).tm, outs: Output[] = [], errs: Report[] = []
  for (const t of b.t === 'Tup' ? b.xs : [b]) {
    if (t.t !== 'App' || t.f.g !== 'std/target#output') throw new RunProblem('`build` has to be one or more output(...)')
    const [, , p, target, main] = t.as
    if (p.t !== 'Str' || target.t !== 'Glob' || main.t !== 'Glob') throw new RunProblem('name the file, the target and the start of an output directly')
    const inside = path.relative(c.root, path.resolve(c.root, p.v))
    if (path.isAbsolute(p.v) || !inside || inside.startsWith('..')) throw new RunProblem(`an output has to stay inside the project, but this one goes to ${p.v}`)
    if (outs.some(o => path.resolve(c.root, o.path) === path.resolve(c.root, p.v))) throw new RunProblem(`two outputs go to ${p.v}`)
    const layout = c.run(() => c.layout(target.g)), pieces: Piece[] = [], seen = new Set<string>()
    const add = (key: string, name = key) => { const u = c.store.get('unit', target.g + '|' + key); if (u.err) { if (!u.err.poison) errs.push(u.err) } else pieces.push({ key: name, chunk: u.chunk }); return u.err ? [] : u.chunk.filter((x: any) => x.r).map((x: any) => x.r) }
    add('^first'); const todo = [main.g]
    for (let i = 0; i < todo.length; i++) { if (seen.has(todo[i])) continue; seen.add(todo[i]); todo.push(...add(todo[i])) }
    add('^last ' + main.g, '^last'); outs.push({ path: p.v, pieces, ...layout })
  }
  return { outs, errs }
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
