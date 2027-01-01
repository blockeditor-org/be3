// Lays out the pieces of a compiled binary file. Like src/link.ts, it moves as little as possible. What a format looks like is
// the target's: this only knows that a file is a row of sections, that each piece has one numbered slot in every section, and
// how to fill in numbers that depend on the layout.
import type { Piece } from './link.ts'
import type { Item } from './reflect.ts'
import { hash } from './store.ts'

/**
 * `before` and `after` are around the slots, `empty` is in a slot that no piece has. In a `padded` section each slot has room to
 * grow, filled with `byte` at the piece's `.padding` or at its end. In others the slots are in a row, and only the section has
 * room, which is where `after` has its padding. A clean layout has no room, and so no `after`.
 */
export type Section = { before: Item[]; after: Item[]; empty: Item[]; byte: number; padded: boolean }
/** `slots` has the piece in each slot, `caps` the size of each slot by section, `rooms` the size of each section. */
export type Binary = { slots: (string | null)[]; caps: number[][]; rooms: number[]; hash: string }
type Text = (t: string) => string
/** Numbers are always five bytes of LEB128, so what changes them moves nothing. */
const WIDTH = 5

/** What a piece puts in each section. */
function split(p: Piece, n: number): Item[][] {
  const out: Item[][] = Array.from({ length: n }, () => []); let at = 0
  for (const x of p.chunk) if (typeof x !== 'string' && 's' in x) at = x.s; else out[at].push(x)
  return out
}
const length = (xs: Item[], text: Text) => xs.reduce((n, x) => n + (typeof x === 'string' ? x.length : 't' in x ? text(x.t).length : 'n' in x ? WIDTH : 0), 0)
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0)
const room = (n: number) => (n + (n >> 2) + 23) & ~7

export function layBinary(old: Binary | null, pieces: Piece[], sections: Section[], clean: boolean, text: Text): Binary {
  const need = new Map(pieces.map(p => [p.key, split(p, sections.length).map(x => length(x, text))])), empty = sections.map(s => length(s.empty, text))
  const cap = (s: number, n: number) => !sections[s].padded ? n : clean ? n : Math.max(room(n), empty[s])
  let slots: (string | null)[] = [], caps: number[][] = [], rooms: number[] = []
  const add = (key: string) => { slots.push(key); need.get(key)!.forEach((n, s) => caps[s].push(cap(s, n))) }
  const fresh = () => { slots = []; caps = sections.map(() => []); rooms = []; for (const p of pieces) add(p.key) }
  if (clean || old?.caps.length !== sections.length) fresh()
  else {
    slots = old.slots.map(k => k !== null && need.has(k) ? k : null); caps = old.caps.map(c => [...c]); rooms = [...old.rooms]
    const fits = (key: string, i: number) => need.get(key)!.every((n, s) => !sections[s].padded || n <= caps[s][i])
    slots.forEach((k, i) => { if (k !== null && !fits(k, i)) slots[i] = null })
    const there = new Set(slots)
    for (const p of pieces) if (!there.has(p.key)) { const i = slots.findIndex((k, i) => k === null && fits(p.key, i)); if (i < 0) add(p.key); else slots[i] = p.key }
    if (slots.length > 64 && slots.length > 2 * pieces.length) fresh()
    slots.forEach((k, i) => sections.forEach((s, j) => { if (!s.padded) caps[j][i] = k === null ? empty[j] : need.get(k)![j] }))
  }
  sections.forEach((s, j) => {
    const n = length(s.before, text) + sum(caps[j]), all = n + length(s.after, text)
    if (clean) rooms[j] = n; else if (!s.after.length) rooms[j] = all; else if (!(rooms[j] >= all)) rooms[j] = room(all)
  })
  const l = { slots, caps, rooms, hash: '' }, b = spellBinary(l, pieces, sections, text); l.hash = hash(b.toString('latin1')); drawn.set(l, b)
  return l
}
const drawn = new WeakMap<Binary, Buffer>()
export const drawBinary = (l: Binary, pieces: Piece[], sections: Section[], text: Text): Buffer => drawn.get(l) ?? spellBinary(l, pieces, sections, text)

function spellBinary(l: Binary, pieces: Piece[], sections: Section[], text: Text): Buffer {
  const by = new Map(pieces.map(p => [p.key, split(p, sections.length)])), index = new Map(l.slots.map((k, i) => [k, i])), out = Buffer.alloc(sum(l.rooms))
  const offsets = l.caps.map(c => { let n = 0; return c.map(x => { const at = n; n += x; return at }) })
  const number = (x: any): number => x.add + (x.n === 'index' ? index.get(x.r)! : x.n === 'address' ? offsets[x.at][index.get(x.r)!] : x.n === 'count' ? l.slots.length : sum(l.caps[x.at]))
  const leb = (v: number, p: number) => { for (let i = 0; i < WIDTH; i++, v = Math.floor(v / 128)) out[p + i] = v % 128 | (i < WIDTH - 1 ? 128 : 0) }
  /** Fills in the length that is written at `p` and goes up to `to`. */
  const close = (p: number, to: number) => leb(to - p - WIDTH, p)
  /** Writes some items between two places, and says where the length of what is being written has to be filled in. */
  const put = (xs: Item[], from: number, to: number, byte: number, open: number[]): number => {
    const spare = to - from - length(xs, text); let at = from, padded = false
    for (const x of xs) {
      if (typeof x === 'string') at += out.write(x, at, 'latin1')
      else if ('t' in x) at += out.write(text(x.t), at, 'latin1')
      else if ('p' in x) { out.fill(byte, at, at + spare); at += spare; padded = true }
      else if ('e' in x) close(open.pop()!, at)
      else if ('n' in x) { if (x.n === 'length') open.push(at); else leb(number(x), at); at += WIDTH }
    }
    if (!padded && spare) { out.fill(byte, at, to); at = to }
    return at
  }
  let start = 0
  sections.forEach((s, j) => {
    const open: number[] = [], first = start + length(s.before, text), end = first + sum(l.caps[j])
    put(s.before, start, first, s.byte, open)
    l.slots.forEach((k, i) => { const inner: number[] = [], a = first + offsets[j][i], b = a + l.caps[j][i]; put(k === null ? s.empty : by.get(k)![j], a, b, s.byte, inner); for (const p of inner) close(p, b) })
    const rest = start + l.rooms[j]
    if (rest > end) { // `after` closes what `before` left open
      const last = put(s.after, end, rest, 0, open); for (const p of open) close(p, last)
    } else for (const p of open) close(p, end)
    start = rest
  })
  return out
}
/** What is wrong with a layout of these pieces. */
export function flawsBinary(l: Binary, pieces: Piece[], sections: Section[], text: Text): string[] {
  const bad: string[] = [], keys = l.slots.filter(k => k !== null)
  if (keys.length !== pieces.length || new Set(keys).size !== keys.length || pieces.some(p => !keys.includes(p.key))) return ['the pieces are not the ones in the slots']
  for (const p of pieces) split(p, sections.length).forEach((x, j) => { const n = length(x, text), c = l.caps[j][l.slots.indexOf(p.key)]; if (sections[j].padded ? n > c : n !== c) bad.push(`${p.key} doesn't fit`) })
  if (hash(spellBinary(l, pieces, sections, text).toString('latin1')) !== l.hash) bad.push('the wrong bytes')
  return bad
}
