// How long does one edit take as a project grows?   node test/scale.ts FUNCTIONS
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
const n = Number(process.argv[2] ?? 200), per = 50, dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), ex = path.join(import.meta.dirname, '../examples')
for (const f of ['dice.cvl', 'dice-js.cvl', 'dice-rules.cvl', 'runtime.js']) fs.copyFileSync(path.join(ex, f), path.join(dir, f))
const files = Math.ceil(n / per)
for (let k = 0; k < files; k++) fs.writeFileSync(path.join(dir, `part${k}.cvl`), `(if, perPlayer, roll, Number) := #import("./dice")\n${k + 1 < files ? `(step${(k + 1) * per}) := #import("./part${k + 1}")\n` : ''}\ntotal${k} := perPlayer(Number :: 0)\n` + Array.from({ length: per }, (_, i) => { const id = k * per + i; return `\nstep${id} := () {\n  die := roll()\n  if(die >= ${id % 6 + 1}) {\n    total${k} += die + ${id}\n  } else {\n    total${k} = 0\n  }\n${i + 1 < per || k + 1 < files ? `  step${id + 1}()\n` : ''}}\n` }).join(''))
fs.writeFileSync(path.join(dir, 'main.cvl'), `(File, Folder) := #import("std/target")\n(CardGame) := #import("./dice")\njavascript := #import("./dice-js")\nrulebook := #import("./dice-rules")\n(step0) := #import("./part0")\n\n(List, Text) := #import("std")\n\nsteps := CardGame(title: "Steps", play: step0)\n\nbuild := (arguments: List(Text)) Folder :: Folder((\n  File("play.js", javascript.compile(steps))\n  File("rules.md", rulebook.compile(steps))\n))\n`)
const run = (what: string) => { const t = performance.now(), o = execFileSync(process.execPath, [path.join(import.meta.dirname, '../src/main.mjs'), 'build', path.join(dir, 'main.cvl')]).toString().trim().split('\n'); console.log(`${what}: ${(performance.now() - t).toFixed(0)} ms in all\n  ${o.join('\n  ')}`) }
const edit = (f: string, a: string, b: string) => { const p = path.join(dir, f), s = fs.readFileSync(p, 'utf8'); if (!s.includes(a)) throw new Error('nothing to edit'); fs.writeFileSync(p, s.replace(a, b)) }
console.log(`${files * per} functions in ${files} files`)
run('from nothing'); run('no change'); edit(`part${files >> 1}.cvl`, 'die + ', 'die + 1 + '); run('one function'); edit(`part${files >> 1}.cvl`, 'step', '// note\nstep'); run('a comment')
edit('dice-rules.cvl', 'is at least', 'is at the very least'); run('one phrase in the rulebook compiler')
console.log(`store: ${(fs.statSync(path.join(dir, '.cvl/store.db')).size / 1e6).toFixed(1)} MB`)
