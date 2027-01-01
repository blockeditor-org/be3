// Runs a compiled module: node test/host.ts FILE. A program that pauses goes on at once. Now and then a copy of it goes on too, and
// has to do the same as the original then does.
import fs from 'node:fs'

type Exports = Record<string, WebAssembly.Global> & { memory: WebAssembly.Memory; main: (frame: number) => number }
/** A module that is running. `lines` is what it printed. */
export type Running = { it: Exports; lines: string[]; text: (at: number) => string }
export function start(bytes: Buffer, host: Record<string, (...args: number[]) => number | void> = {}): Running {
  const lines: string[] = [], text = (p: number): string => new TextDecoder().decode(new Uint8Array(it.memory.buffer, p + 4, new DataView(it.memory.buffer).getInt32(p, true)))
  const it = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(bytes)), { host: { fail: (p: number) => { throw new Error(text(p)) }, print: (p: number) => { lines.push(text(p)) }, ...host } }).exports as Exports
  return { it, lines, text }
}
/** Everything there is to a stopped program: its memory and its globals. */
export type Saved = { memory: ArrayBuffer; globals: [string, number][] }
export const save = (p: Running): Saved => ({ memory: p.it.memory.buffer.slice(0) as ArrayBuffer, globals: Object.entries(p.it).flatMap(([k, v]) => v instanceof WebAssembly.Global ? [[k, v.value as number] as [string, number]] : []) })
export function load(p: Running, from: Saved) {
  const short = from.memory.byteLength - p.it.memory.buffer.byteLength; if (short > 0) p.it.memory.grow(short / 65536)
  new Uint8Array(p.it.memory.buffer).set(new Uint8Array(from.memory)); for (const [k, v] of from.globals) p.it[k].value = v
}
if (process.argv[1] === import.meta.filename) {
  const bytes = fs.readFileSync(process.argv[2]), p = start(bytes); let frame = p.it.main(0), pauses = 0; const copies: [Saved, number, number][] = []
  while (frame) { if (++pauses % 7 === 0) copies.push([save(p), frame, p.lines.length]); frame = p.it.main(frame) }
  for (const [from, at, n] of copies) { const q = start(bytes); load(q, from); for (let f = at; f;) f = q.it.main(f); if (q.lines.join() !== p.lines.slice(n).join()) throw new Error(`a copy did something else:\n${q.lines.join('\n')}`) }
  for (const l of p.lines) console.log(l)
}
