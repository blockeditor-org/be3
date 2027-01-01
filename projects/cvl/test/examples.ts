// The examples do what they say, through the command line: checking, running, building, auditing, and finishing a build
// that was interrupted.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), out = (f: string) => path.join(dir, 'out', f)
for (const f of fs.readdirSync(path.join(root, 'examples'), { withFileTypes: true })) if (f.isFile()) fs.copyFileSync(path.join(root, 'examples', f.name), path.join(dir, f.name))
const node = (...args: string[]) => { const r = spawnSync(process.execPath, args, { encoding: 'utf8' }); return { code: r.status, text: r.stdout + r.stderr } }
const cvl = (cmd: string, file: string, ...flags: string[]) => node(path.join(root, 'src/main.mjs'), cmd, path.join(dir, file), ...flags)
const edit = (a: string, b: string) => { const f = path.join(dir, 'pig.cvl'), s = fs.readFileSync(f, 'utf8'); if (!s.includes(a)) throw new Error(`nothing to edit: ${a}`); fs.writeFileSync(f, s.replace(a, b)) }
let bad = 0, n = 0
const expect = (what: string, r: { code: number | null; text: string }, code: number, text: RegExp) => { n++; if (r.code !== code || !text.test(r.text)) { bad++; console.log(`WRONG: ${what}\n  wanted ${code} and ${text}\n  got ${r.code}: ${r.text}\n`) } }

expect('the proofs hold', cvl('check', 'proofs.cvl'), 0, /^No mistakes/)
expect('code runs while compiling', cvl('run', 'basics.cvl'), 0, /eight is 50, jack is 10\n.*\(15, 4\)\n.*total 28, found 12, 7\n.*left -2, 2/)
const nested = 1200; fs.writeFileSync(path.join(dir, 'nested.cvl'), `(print) := #import("std")\n\nmain := () {\n  print("\\(${'('.repeat(nested)}1${' + 1)'.repeat(nested)})")\n}\n`)
expect('deeply nested code gets a deeper stack', cvl('run', 'nested.cvl'), 0, new RegExp(`^${nested + 1}\n$`))
expect('a game can be played while compiling', cvl('run', 'play.cvl'), 0, /^Player [12] wins\n$/)
expect('a game builds', cvl('build', 'pig.cvl'), 0, /out\/rules\.md: (\d+) of \1 bytes[^]*out\/play\.js: (\d+) of \2 bytes/)
expect('the game can be played', node(out('play.js'), '7'), 0, /Player [12] wins/)
expect('building again does nothing', cvl('build', 'pig.cvl'), 0, /rules\.md: unchanged\nout\/play\.js: unchanged\nout\/play\.small\.js: unchanged\n0 definitions checked, 0 pieces compiled, 0 facts redone/)
fs.writeFileSync(path.join(dir, 'other.cvl'), `(List, Text) := #import("std")\n(File, Folder) := #import("std/target")\nbuild := (_: List(Text)) Folder :: Folder((File("other.txt", "other")))\n`)
expect('another program in the same folder is built', cvl('build', 'other.cvl'), 0, /out\/other\.txt: 5 of 5 bytes/); expect('and then the first again', cvl('build', 'pig.cvl'), 0, /rules\.md: \d+ of/)
edit('main "play Pig"', '// a comment\nmain "play Pig"')
expect('a comment changes no output', cvl('build', 'pig.cvl'), 0, /rules\.md: unchanged\nout\/play\.js: unchanged\nout\/play\.small\.js: unchanged\n0 definitions checked/)
edit('>= 100', '>= 700')
expect('one number is one byte', cvl('build', 'pig.cvl'), 0, /rules\.md: 1 of \d+ bytes written in 1 place\nout\/play\.js: 1 of \d+ bytes/)
for (const [flag, score] of [['--crash-before', '40'], ['--crash-during', '55']]) {
  edit(/score\.\* >= \d+/.exec(fs.readFileSync(path.join(dir, 'pig.cvl'), 'utf8'))![0], `score.* >= ${score}`); edit('  turnTotal = 0', '  turnTotal = 0\n  score += 0')
  expect(`a build stops (${flag})`, cvl('build', 'pig.cvl', flag), 9, /^/)
  expect(`the next one finishes it (${flag})`, cvl('build', 'pig.cvl'), 0, /^Finished a build that was interrupted\nout\/index\.html: unchanged\nout\/rules\.md: unchanged\nout\/play\.js: unchanged/)
  expect(`and it is right (${flag})`, cvl('audit', 'pig.cvl'), 0, /^Same as a build from nothing/)
  expect(`and it plays (${flag})`, node(out('play.js'), '7'), 0, /Player [12] wins/)
}
fs.appendFileSync(out('rules.md'), 'someone else')
expect('an output someone else changed is written again', cvl('build', 'pig.cvl'), 0, /rules\.md: cut to \d+ bytes[^]*play\.js: unchanged/)
expect('and nothing of theirs is left', { code: 0, text: fs.readFileSync(out('rules.md'), 'utf8') }, 0, /^(?![^]*someone else)/)
expect('an argument changes one title and compiles nothing', cvl('build', 'pig.cvl', 'House rules'), 0, /play\.js: unchanged[^]*\n0 definitions checked, 0 pieces compiled/)
expect('the title is there', { code: 0, text: fs.readFileSync(out('rules.md'), 'utf8') }, 0, /^# House rules\n/)
expect('the page is in another language', { code: 0, text: fs.readFileSync(out('index.html'), 'utf8') }, 0, /<h1>Pig<\/h1>/)
edit('File("rules.md"', 'File("web/rules.md"')
expect('a file that moves leaves nothing behind', cvl('build', 'pig.cvl'), 0, /out\/web\/rules\.md: (\d+) of \1 bytes[^]*out\/rules\.md: removed/)
fs.appendFileSync(out('web/rules.md'), 'mine'); edit('File("web/rules.md"', 'File("rules.md"')
expect('unless someone changed it', cvl('build', 'pig.cvl'), 0, /web\/rules\.md: not part of the build any more, but kept/)
edit('File("rules.md", rulebook.compile(game))', 'File("rules.md", "Nothing \\(game.title)")')
expect('a file can be plain text', cvl('build', 'pig.cvl'), 0, /rules\.md: \d+ of 11 bytes/)
expect('with no padding', { code: 0, text: fs.readFileSync(out('rules.md'), 'utf8') }, 0, /^Nothing Pig$/)
edit('  ))\n}', '  )) + Folder((File("a.txt", "a"))).inside("more")\n}')
expect('folders add up and go in each other', cvl('build', 'pig.cvl'), 0, /out\/more\/a\.txt: 1 of 1 bytes/)
edit('play := javascript.compile(game)', 'play := javascript.compile(CardGame(title: "Page", play: page))')
expect('a target only knows its own instructions', cvl('build', 'pig.cvl'), 1, /this uses an instruction from Op in page, but the target only knows Op in dice[^]*found while building play\.js/)
fs.writeFileSync(path.join(dir, 'lost.cvl'), `(List, Integer, Text, context, print) := #import("std")\n(File, Folder) := #import("std/target")\njavascript := #import("std/javascript")\nn := context(Integer)\nmain := () {\n  print("\\(n.*)")\n}\nbuild := (_: List(Text)) Folder :: Folder((File("a.js", javascript.compile(main))))\n`)
expect('a program needs nothing that is not provided', cvl('build', 'lost.cvl'), 1, /starts with this, so nothing provides `n`/)
for (const p of ['../rules.md', '/rules.md', 'a/../b', '', 'index.html', 'index.html/b']) {
  const was = fs.readFileSync(path.join(dir, 'pig.cvl'), 'utf8'); edit('File("rules.md"', `File("${p}"`)
  expect(`"${p}" is refused`, cvl('build', 'pig.cvl'), 1, /isn't the path of a file|two files are called|both a file and a folder/); fs.writeFileSync(path.join(dir, 'pig.cvl'), was)
}
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
