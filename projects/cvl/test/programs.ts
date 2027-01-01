// programs.cvl, waiting.cvl and the basics example print the same in the interpreter and in every target, and WebAssembly stops where it has to.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { start } from './host.ts'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), out = (f: string) => path.join(dir, 'out', f); let n = 0, bad = 0
const node = (...args: string[]) => { const r = spawnSync(process.execPath, args, { encoding: 'utf8' }); return r.status ? `failed: ${r.stdout}${r.stderr}` : r.stdout }
const cvl = (...args: string[]) => node(path.join(root, 'src/main.mjs'), ...args)
fs.copyFileSync(path.join(root, 'examples/basics.cvl'), path.join(dir, 'example.cvl'))
fs.writeFileSync(path.join(dir, 'basics.cvl'), ['(List, Text) := #import("std")', '(File, Folder) := #import("std/target")', 'example := #import("./example")', 'javascript := #import("std/javascript")', 'wasm := #import("std/wasm")', 'main := () {', '  example.main()', '}', 'build := (_: List(Text)) Folder :: Folder((File("basics.js", javascript.compile(main)), File("basics.wasm", wasm.compile(main))))', ''].join('\n'))
for (const p of ['programs', 'waiting', 'basics']) {
  const file = path.join(dir, p + '.cvl'); if (p !== 'basics') fs.copyFileSync(path.join(root, 'test', p + '.cvl'), file)
  const want = cvl('run', file).split('\n'), built = cvl('build', file)
  for (const [f, got] of [[p + '.js', () => node(out(p + '.js'))], [p + '.wasm', () => node(path.join(root, 'test/host.ts'), out(p + '.wasm'))]] as const) {
    const lines = (fs.existsSync(out(f)) ? got() : built).split('\n'), i = want.findIndex((l, i) => l !== lines[i]); n++
    if (want.length < 5 || i >= 0 || lines.length !== want.length) { bad++; console.log(`${f} differs at line ${i + 1}:\n  wanted ${want[i]}\n  got    ${lines.slice(Math.max(i, 0), i + 20).join('\n')}`) }
  }
}

// What one small program prints, or why it stops.
const cases: [string, string, string][] = [
  ['a number that gets too large', 'n := mut(3000000000)\nprint("\\(n.* * n.*)")\nprint("\\(n.* * n.* * 2)")', '9000000000000000000, stopped: a number is too large'],
  ['one that gets too small', 'n := mut(0 - 9223372036854775807)\nprint("\\(n.* - 1)")\nprint("\\(n.* - 2)")', 'stopped: a number is too large'],
  ['the lowest product', 'n := mut(-1)\nprint("\\(n.* * 9223372036854775807)")', '-9223372036854775807'],
  ['dividing by nothing', 'n := mut(0)\nprint("\\(4 / n.*)")', 'stopped: this divides by 0'],
  ['an item that is not there', 'n := mut(3)\nlist := range(0, n.*)\nprint("\\(list.get(n.*))")', 'stopped: there is no such item in this list'],
  ['a mistake of its own', 'n := mut(3)\nif(n.* == 3) { fail("no \\(n.*)") }', 'stopped: no 3'],
  ['others see what was there before', 'cells := range(0, 3).map((i) wasm.as(i) { mut(i) })\nall := mut(())\nseen := range(0, 3).map((i) wasm.as(i) { mut(0) })\ntogether((2, 1, 0)) { (i) {\n  cells.get(i) = 50 + i\n  pause()\n  seen.get(i) = cells.get((i + 1) % 3).* * 100 + cells.get(i).*\n} }\nprint(seen.map((s) "\\(s.*)").join(" "))\nprint(cells.map((s) "\\(s.*)").join(" "))', '150 251 52, 50 51 52'],
  ['changing what belongs to another', 'cells := range(0, 2).map((i) wasm.as(i) { mut(i) })\ntogether((0, 1)) { (i) { cells.get(0) = 5 } }', "stopped: while several choose at once, this changes something that isn't only theirs"],
  ['changing what belongs to everyone', 'n := mut(0)\ntogether((0, 1)) { (i) {\n  pause()\n  addTo(n)\n} }\nprint("\\(n.*)")', "stopped: while several choose at once, this changes something that isn't only theirs"],
  ['a reference that everything shares', 'print(if(shared.* == .none) { "none" } else { "some" })\nshared = .some(4)\nprint(if(shared.* == .none) { "none" } else { "some" })\nwasm.as(2) { print("\\(shared.*.or(0))") }', 'none, some, 4'],
  ['a function as a value sees what is provided where it is called', 'with(factor, mut(3)) { print("\\(range(1, 3).map(scaled).fold(0, (a, b) a + b))") }', '9'],
  ['a lot of memory', 'n := mut(0)\nlist := mut(range(0, 5))\nuntil({ n.* == 300 }) {\n  list = range(0, 1000)\n  n += 1\n}\nprint("\\(list.*.length())")', '1000'],
]
for (const [what, body, want] of cases) {
  const file = path.join(dir, 'small.cvl')
  fs.writeFileSync(file, `(Integer, List, Mut, Option, Text, context, fail, if, mut, print, range, until, with) := #import("std")\n(File, Folder) := #import("std/target")\n(pause, together) := #import("std/wasm")\nwasm := #import("std/wasm")\nmain := () {\n${body}\n}\nshared: Mut(Option(Integer)) = mut(.none)\nfactor := context(Mut(Integer))\nscaled := (n: Integer) Integer :: n * factor.*.*\naddTo := (n: Mut(Integer)) {\n  n += 1\n}\nbuild := (_: List(Text)) Folder :: Folder((File("small.wasm", wasm.compile(main))))\n`)
  const built = cvl('build', file); let got = built; n++
  if (fs.existsSync(out('small.wasm'))) { const p = start(fs.readFileSync(out('small.wasm'))); try { for (let at = p.it.main(0); at;) at = p.it.main(at) } catch (e: any) { p.lines.push('stopped: ' + e.message) } got = p.lines.join(', ') }
  if (got !== want) { bad++; console.log(`WRONG: ${what}\n  wanted ${want}\n  got    ${got}`) }
}
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
