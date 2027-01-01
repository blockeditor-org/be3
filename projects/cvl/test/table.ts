// A game written on the words of a table alone (examples/table/tic-tac-toe.cvl): it is played to the end many times, refuses
// what isn't allowed, and has its rulebook. test/player.ts checks that a copy of a game goes on alike.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Host, load, playOut } from './player.ts'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-'))
fs.cpSync(path.join(root, 'examples/table'), dir, { recursive: true, dereference: true, filter: f => !['out', '.cvl'].includes(path.basename(f)) })
let bad = 0, n = 0
const ok = (what: string, yes: boolean, got: unknown = '') => { n++; if (!yes) { bad++; console.log(`WRONG: ${what}\n  ${got}`) } }
const built = spawnSync(process.execPath, [path.join(root, 'src/main.mjs'), 'build', path.join(dir, 'tic-tac-toe.cvl')], { encoding: 'utf8' }); ok('it builds', built.status === 0, built.stdout + built.stderr)

const module = load(path.join(dir, 'out/game.wasm')), results = new Set<string>()
for (let seed = 0; seed < 200; seed++) { const r = playOut(module, 2, seed); results.add(r.winners.join()); if (!r.ended || r.choices < 5 || r.choices > 9) ok('a game ends', false, `game ${seed}: ${JSON.stringify(r)}`) }
ok('either can win, and so can nobody', [...results].sort().join('|') === '|0|1', [...results])

const g = new Host.Game(module, 1); ok('it says how many can play', JSON.stringify(g.show(0).seating) === '{"least":2,"most":2,"best":2}')
ok('nobody starts alone', g.play(0, [0]) && !g.play(0, [0]) && !g.show(0).offers.length); g.seat(2)
for (const [what, player, choice] of [['who isn\'t asked', 1, [0, 0]], ['who isn\'t there', 2, [0, 0]], ['an offer that isn\'t there', 0, [1]], ['no square', 0, [0]], ['two squares', 0, [0, 1, 2]], ['a square that isn\'t there', 0, [0, 9]]] as [string, number, number[]][]) ok(`refuses ${what}`, !g.play(player, choice))
ok('takes a good choice', g.play(0, [0, 4]) && g.show(1).areas[0].pictures[4].name === 'x' && g.show(1).choosing.join() === '1')
ok('a taken square can\'t be chosen', g.show(1).offers[0].targets.length === 8 && g.show(1).offers[0].targets.every(t => t.index !== 4))
ok('it has its rules', g.rules().startsWith('# Tic-Tac-Toe'))
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
