// Lays out the pieces of a compiled text so that a change moves as little as possible, and writes the bytes of a file that
// differ. Text and binary formats differ only in their padding and order.
import fs from 'node:fs'
import path from 'node:path'
import { RunProblem } from './core.ts'
import type { Item } from './reflect.ts'
import { hash } from './store.ts'

export type Piece = { key: string; chunk: Item[] }
type Slot = { key: string | null; off: number; cap: number; len: number; hash: string }
export type Layout = { slots: Slot[]; names: Record<string, number>; next: number; size: number; padding: string; fixed: boolean }
export type Write = { off: number; bytes: Buffer }

const fail = (): never => { throw new RunProblem('only a binary file has sections, padding of its own and numbers that depend on the layout') }
/** A piece as it is written. Names have a fixed width when pieces are padded, so that a new one fits where the old was. */
const spell = (p: Piece, l: { names: Record<string, number>; padding: string; fixed: boolean }, text: (t: string) => string) =>
  Buffer.from(p.chunk.map(x => typeof x === 'string' ? x : 't' in x ? text(x.t) : !('r' in x) || x.r === undefined ? fail() : l.fixed ? String(l.names[x.r]) : 'f_' + String(l.names[x.r]).padStart(l.padding ? 6 : 1, '0')).join(''))

/** With no padding the pieces are simply put in a row, in order, and nothing depends on the old layout. */
export function lay(old: Layout | null, pieces: Piece[], padding: string, fixed: boolean, text: (t: string) => string): Layout {
  if (Buffer.from(padding).length > 1) throw new RunProblem('the padding has to be one byte')
  if (!padding || old?.padding !== padding || old.fixed !== fixed) old = null
  const room = (n: number) => padding ? n + (n >> 2) + 16 : n
  const names: Record<string, number> = {}, want = new Set(pieces.map(p => p.key)), now = { names, padding, fixed }; let next = old?.next ?? 1
  if (fixed) { let n = 1; for (const p of pieces) if (p.key[0] !== '^') names[p.key] = n++ } else for (const p of pieces) names[p.key] = old?.names[p.key] ?? next++
  const spelled = new Map<string, Buffer>(), bytes = (p: Piece) => { let b = spelled.get(p.key); if (!b) spelled.set(p.key, b = spell(p, now, text)); return b }
  const size = (p: Piece) => { const b = bytes(p); return { len: b.length, hash: hash(b.toString()) } }
  let slots: Slot[] = (old?.slots ?? []).map(s => ({ ...s, key: s.key !== null && want.has(s.key) ? s.key : null }))
  const at = new Map(slots.filter(s => s.key !== null).map(s => [s.key!, s]))
  const fresh = () => { let off = 0; slots = pieces.map(p => { const z = size(p), s = { key: p.key, off, cap: room(z.len), ...z }; off += s.cap; return s }) }
  if (!old) fresh()
  else if (!fixed) {
    // A piece that has outgrown its slot gets a new name, so everything that mentions it is written again.
    const moved = new Set<string>()
    for (const p of pieces) { const s = at.get(p.key); if (s && bytes(p).length > s.cap) { s.key = null; at.delete(p.key); names[p.key] = next++; moved.add(p.key) } }
    if (moved.size) for (const p of pieces) if (p.chunk.some(x => typeof x !== 'string' && 'r' in x && moved.has(x.r!))) spelled.delete(p.key)
    let end = old.size
    for (const p of pieces) {
      const z = size(p); let s = at.get(p.key)
      if (!s) {
        s = slots.filter(x => x.key === null && x.cap >= z.len).sort((x, y) => x.cap - y.cap)[0]
        if (s) s.key = p.key; else { s = { key: p.key, off: end, cap: room(z.len), ...z }; slots.push(s); end += s.cap }
      }
      Object.assign(s, z)
    }
    for (const s of slots) if (s.key === null) { s.len = 0; s.hash = '' }
    const used = slots.reduce((n, s) => n + s.len, 0); if (end > 4096 && end > 3 * used) fresh()
  } else {
    // Pieces stay in a row. Each keeps its place if it can, and is pushed along only as far as it has to be.
    const keep = longest(pieces.map(p => at.get(p.key)?.off ?? -1)); let end = 0, pushed = 0
    slots = pieces.map((p, i) => {
      const o = at.get(p.key), z = size(p), off = keep.has(i) ? Math.max(end, o!.off) : end
      if (o && off !== o.off) pushed++
      end = off + z.len; return { key: p.key, off, cap: 0, ...z }
    })
    slots.forEach((s, i) => { s.cap = (slots[i + 1]?.off ?? old.size) - s.off })
    if (pushed > pieces.length / 2 || end > old.size) fresh()                                  // too crowded: give everyone room again
  }
  const l = { slots, ...now, next, size: slots.reduce((n, s) => Math.max(n, s.off + s.cap), 0) }
  drawn.set(l, spelled); return l
}
/** What the pieces of a layout look like, kept from when it was made. */
const drawn = new WeakMap<Layout, Map<string, Buffer>>()
/** The text of a layout. */
export function draw(l: Layout, pieces: Piece[], text: (t: string) => string): string {
  const out = Buffer.alloc(l.size, l.padding || ' '), known = drawn.get(l), by = new Map(pieces.map(p => [p.key, p]))
  for (const s of l.slots) if (s.key !== null) (known?.get(s.key) ?? spell(by.get(s.key)!, l, text)).copy(out, s.off)
  return out.toString()
}
/** What is wrong with a layout of these pieces. */
export function flaws(l: Layout, pieces: Piece[], text: (t: string) => string): string[] {
  const bad: string[] = [], by = new Map(pieces.map(p => [p.key, p])), names = pieces.map(p => l.names[p.key]).filter(n => n !== undefined); let off = 0
  for (const s of [...l.slots].sort((a, b) => a.off - b.off || a.cap - b.cap)) {
    if (s.off !== off) bad.push(`a gap at ${off}`); off = s.off + s.cap
    if (s.key === null) continue
    const p = by.get(s.key), b = p && spell(p, l, text); by.delete(s.key)
    if (!b || b.length !== s.len || s.len > s.cap || hash(b.toString()) !== s.hash) bad.push(`${s.key} doesn't fit`)
  }
  if (off !== l.size) bad.push('the wrong size'); for (const k of by.keys()) bad.push(`${k} is missing`)
  if (new Set(names).size !== names.length) bad.push('two pieces have one name')
  return bad
}
/** What to write to turn one file into another. */
export function patch(was: Buffer | null, now: Buffer): Write[] {
  if (!was) return [{ off: 0, bytes: now }]
  const out: Write[] = []; if (was.equals(now)) return out
  for (let i = 0; i < now.length;) {
    if (i % 1024 === 0 && i + 1024 <= was.length && i + 1024 <= now.length && !was.compare(now, i, i + 1024, i, i + 1024)) { i += 1024; continue }
    if (i < was.length && was[i] === now[i]) { i++; continue }
    let j = i + 1, same = 0
    while (j < now.length && same < 8) { same = j < was.length && was[j] === now[j] ? same + 1 : 0; j++ }
    j -= same; out.push({ off: i, bytes: now.subarray(i, j) }); i = j
  }
  return out
}
export function apply(file: string, size: number, writes: Write[]) {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  const fd = fs.openSync(file, fs.existsSync(file) ? 'r+' : 'w+')
  for (const w of writes) fs.writeSync(fd, w.bytes, 0, w.bytes.length, w.off)
  fs.ftruncateSync(fd, size); fs.closeSync(fd)
}
/** Which items can stay put: the longest run of old positions that is still in order. */
function longest(xs: number[]): Set<number> {
  const tails: number[] = [], prev: number[] = []
  xs.forEach((x, i) => { if (x < 0) return; let lo = 0, hi = tails.length; while (lo < hi) { const m = (lo + hi) >> 1; if (xs[tails[m]] < x) lo = m + 1; else hi = m } prev[i] = lo ? tails[lo - 1] : -1; tails[lo] = i })
  const out = new Set<number>(); for (let i = tails.length ? tails[tails.length - 1] : -1; i >= 0; i = prev[i]) out.add(i)
  return out
}
