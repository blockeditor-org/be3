// The examples do what they say, through the command line: checking, running, building, auditing, and finishing a build
// that was interrupted.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), out = (f: string) => path.join(dir, 'out', f)
for (const f of fs.readdirSync(path.join(root, 'examples'), { withFileTypes: true })) if (f.isFile()) fs.copyFileSync(path.join(root, 'examples', f.name), path.join(dir, f.name))
const node = (...args: string[]) => { const r = spawnSync(process.execPath, args, { encoding: 'utf8' }); return { code: r.status, text: r.stdout + r.stderr } }
const cvl = (cmd: string, file: string, ...flags: string[]) => node(path.join(root, 'src/main.ts'), cmd, path.join(dir, file), ...flags)
const edit = (a: string, b: string) => { const f = path.join(dir, 'pig.cvl'), s = fs.readFileSync(f, 'utf8'); if (!s.includes(a)) throw new Error(`nothing to edit: ${a}`); fs.writeFileSync(f, s.replace(a, b)) }
let bad = 0, n = 0
const expect = (what: string, r: { code: number | null; text: string }, code: number, text: RegExp) => { n++; if (r.code !== code || !text.test(r.text)) { bad++; console.log(`WRONG: ${what}\n  wanted ${code} and ${text}\n  got ${r.code}: ${r.text}\n`) } }

expect('the proofs hold', cvl('check', 'proofs.cvl'), 0, /^No mistakes/)
expect('code runs while compiling', cvl('run', 'basics.cvl'), 0, /eight is 50, jack is 10\n.*\(15, 4\)\n.*total 28, found 12, 7\n.*left -2, 2/)
expect('a game builds', cvl('build', 'pig.cvl'), 0, /out\/pig\.js: (\d+) of \1 bytes[^]*out\/pig\.md: (\d+) of \2 bytes/)
expect('the game can be played', node(out('pig.js'), '7'), 0, /Player [12] wins/)
expect('building again does nothing', cvl('build', 'pig.cvl'), 0, /pig\.js: unchanged\nout\/pig\.md: unchanged\n0 definitions checked, 0 pieces compiled, 0 facts redone/)
edit('main "play Pig"', '// a comment\nmain "play Pig"')
expect('a comment changes no output', cvl('build', 'pig.cvl'), 0, /pig\.js: unchanged\nout\/pig\.md: unchanged\n0 definitions checked/)
edit('>= 100', '>= 700')
expect('one number is one byte', cvl('build', 'pig.cvl'), 0, /pig\.js: 1 of \d+ bytes written in 1 place\nout\/pig\.md: 1 of \d+ bytes/)
for (const [flag, score] of [['--crash-before', '40'], ['--crash-during', '55']]) {
  edit(/score\.\* >= \d+/.exec(fs.readFileSync(path.join(dir, 'pig.cvl'), 'utf8'))![0], `score.* >= ${score}`); edit('  turnTotal = 0', '  turnTotal = 0\n  score += 0')
  expect(`a build stops (${flag})`, cvl('build', 'pig.cvl', flag), 9, /^/)
  expect(`the next one finishes it (${flag})`, cvl('build', 'pig.cvl'), 0, /^Finished a build that was interrupted\nout\/pig\.js: unchanged\nout\/pig\.md: unchanged/)
  expect(`and it is right (${flag})`, cvl('audit', 'pig.cvl'), 0, /^Same as a build from nothing/)
  expect(`and it plays (${flag})`, node(out('pig.js'), '7'), 0, /Player [12] wins/)
}
fs.appendFileSync(out('pig.md'), 'someone else')
expect('an output someone else changed is written again', cvl('build', 'pig.cvl'), 0, /pig\.js: unchanged\nout\/pig\.md: (\d+) of \1 bytes/)
expect('and nothing of theirs is left', { code: 0, text: fs.readFileSync(out('pig.md'), 'utf8') }, 0, /^(?![^]*someone else)/)
edit('"out/pig.md"', '"../pig.md"')
expect('an output stays inside the project', cvl('build', 'pig.cvl'), 1, /has to stay inside the project/)
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
