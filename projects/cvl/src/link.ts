// Puts pieces into a file and patches them in place. Text and binary formats differ only in their padding and order.
import fs from 'node:fs'
import path from 'node:path'
import { RunProblem } from './core.ts'
import { hash } from './store.ts'

export type Piece = { key: string; chunk: (string | { r: string })[] }
export type Slot = { key: string | null; off: number; cap: number; len: number; hash: string }
export type State = { slots: Slot[]; names: Record<string, number>; next: number; size: number; mtime: number }
export type Write = { off: number; bytes: Buffer }

const roomy = (n: number) => n + (n >> 2) + 16
const width = 6

export function link(file: string, old: State | null, pieces: Piece[], padding: string, fixed: boolean): { state: State; writes: Write[]; moved: number } {
  const pad = Buffer.from(padding), room = pad.length ? roomy : (n: number) => n                // with no padding, a file is written tightly
  if (pad.length > 1) throw new RunProblem('the padding has to be one byte')
  const st = fs.statSync(file, { throwIfNoEntry: false })
  if (old && (!st || st.size !== old.size || st.mtimeMs !== old.mtime)) old = null             // someone else changed the file
  const names: Record<string, number> = {}, want = new Map(pieces.map(p => [p.key, p])); let next = old?.next ?? 1, moved = 0
  if (fixed) { let n = 1; for (const p of pieces) if (p.key[0] !== '^') names[p.key] = n++ } else for (const p of pieces) names[p.key] = old?.names[p.key] ?? next++
  const text = (p: Piece) => Buffer.from(p.chunk.map(x => typeof x === 'string' ? x : fixed ? String(names[x.r]) : 'f_' + String(names[x.r]).padStart(width, '0')).join(''))
  let slots: Slot[] = (old?.slots ?? []).map(s => ({ ...s, key: s.key !== null && want.has(s.key) ? s.key : null }))
  const at = new Map(slots.filter(s => s.key !== null).map(s => [s.key!, s]))
  const put = new Map<Slot, Buffer>()
  const fresh = () => {
    slots = []; put.clear(); let off = 0
    for (const p of pieces) { const b = text(p), s = { key: p.key, off, cap: room(b.length), len: b.length, hash: hash(b.toString()) }; slots.push(s); put.set(s, b); off += s.cap }
  }
  if (!old || !pad.length) fresh()
  else if (!fixed) {
    // A piece that has outgrown its slot gets a new name, so everything that mentions it is written again.
    for (const p of pieces) { const s = at.get(p.key), n = text(p).length; if (s && n > s.cap) { s.key = null; at.delete(p.key); names[p.key] = next++; moved++ } }
    let end = slots.reduce((n, s) => Math.max(n, s.off + s.cap), 0)
    for (const p of pieces) {
      const b = text(p), h = hash(b.toString()); let s = at.get(p.key)
      if (s && s.hash === h) continue
      if (!s) {
        s = slots.filter(x => x.key === null && x.cap >= b.length).sort((x, y) => x.cap - y.cap)[0]
        if (s) s.key = p.key; else { s = { key: p.key, off: end, cap: room(b.length), len: 0, hash: '' }; slots.push(s); end += s.cap }
      }
      s.len = b.length; s.hash = h; put.set(s, b)
    }
    for (const s of slots) if (s.key === null && s.len) { s.len = 0; s.hash = ''; put.set(s, Buffer.alloc(0)) }
    const used = slots.reduce((n, s) => n + s.len, 0); if (end > 4096 && end > 3 * used) fresh()
  } else {
    // Pieces stay in a row. Each keeps its place if it can, and is pushed along only as far as it has to be.
    const keep = longest(pieces.map(p => at.get(p.key)?.off ?? -1)), out: Slot[] = []; let end = 0, pushed = 0
    pieces.forEach((p, i) => {
      const b = text(p), o = at.get(p.key), h = hash(b.toString()), off = keep.has(i) ? Math.max(end, o!.off) : end
      const s = { key: p.key, off, cap: 0, len: b.length, hash: h }; out.push(s); if (o && off !== o.off) pushed++
      if (!o || o.off !== off || o.hash !== h) put.set(s, b)
      end = off + b.length + (o && o.off === off ? 0 : 0)
    })
    const total = Math.max(old.size, end); out.forEach((s, i) => { s.cap = (out[i + 1]?.off ?? total) - s.off })
    const before = new Map(old.slots.map(s => [s.key, s]))
    for (const s of out) { const o = before.get(s.key); if (!put.has(s) && o!.cap !== s.cap) put.set(s, text(want.get(s.key!)!)) }
    slots = out; moved = pushed
    if (pushed > pieces.length / 2 || end > old.size) fresh()                                  // too crowded: give everyone room again
  }
  const size = slots.reduce((n, s) => Math.max(n, s.off + s.cap), 0), writes: Write[] = []
  const fd = old && st ? fs.openSync(file, 'r') : null
  for (const [s, b] of put) {
    const now = Buffer.alloc(s.cap, pad[0]); b.copy(now)
    if (fd === null) { writes.push({ off: s.off, bytes: now }); continue }
    const was = Buffer.alloc(s.cap), n = fs.readSync(fd, was, 0, s.cap, s.off)
    for (let i = 0; i < s.cap;) {                                                              // only the bytes that differ
      if (i < n && was[i] === now[i]) { i++; continue }
      let j = i + 1, same = 0
      while (j < s.cap && same < 8) { same = j < n && was[j] === now[j] ? same + 1 : 0; j++ }
      j -= same; writes.push({ off: s.off + i, bytes: now.subarray(i, j) }); i = j
    }
  }
  if (fd !== null) fs.closeSync(fd)
  return { state: { slots, names, next, size, mtime: 0 }, writes, moved }
}
/** The same pieces with no padding, for a release build. */
export function plain(pieces: Piece[], fixed: boolean): string {
  const n: Record<string, number> = {}; let k = 1; for (const p of pieces) if (p.key[0] !== '^') n[p.key] = k++
  return pieces.map(p => p.chunk.map(x => typeof x === 'string' ? x : (fixed ? '' : 'f_') + n[x.r]).join('')).join('')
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
