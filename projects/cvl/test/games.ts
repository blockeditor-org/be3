// The games: all of them build, can be played to the end with any number of players without losing a card or a token, and have a
// rulebook whose references lead somewhere and which is in the module too.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Host, load, playOut, type Screen } from './player.ts'

const root = path.join(import.meta.dirname, '..'), top = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), dir = path.join(top, 'games'), from = path.join(root, 'examples/games')
fs.cpSync(path.join(root, 'examples'), top, { recursive: true, dereference: true, filter: f => !['out', '.cvl'].includes(path.basename(f)) })
const cvl = (...args: string[]) => { const r = spawnSync(process.execPath, [path.join(root, 'src/main.mjs'), ...args], { encoding: 'utf8' }); return { code: r.status, text: r.stdout + r.stderr } }
const read = (f: string) => fs.readFileSync(path.join(dir, 'out', f), 'utf8')
let bad = 0, n = 0
const ok = (what: string, yes: boolean, got: unknown = '') => { n++; if (!yes) { bad++; console.log(`WRONG: ${what}\n  ${got}`) } }

const built = cvl('build', path.join(dir, 'hoyle.cvl')); ok('the games build', built.code === 0, built.text)
const games = built.code ? [] : fs.readdirSync(path.join(dir, 'out'), { withFileTypes: true }).filter(f => f.isDirectory()).map(f => f.name)
ok('all of them', games.length === fs.readdirSync(from).filter(f => /\w\.cvl$/.test(f) && f !== 'hoyle.cvl').length, games)

// Whether the cards in a place may be seen, as the rules say it.
const HIDDEN = /^- (?:The |An? |\d+ )?(.*?), (?:which is one card, )?(face down|which only they can see)/gm
for (const game of games) {
  const rules = read(`${game}/rules.md`), module = load(path.join(dir, 'out', game, 'game.wasm')), { least, most } = new Host.Game(module, 0).show(0).seating!, counts = Math.min(most, least + 9) - least + 1
  const hidden = new Map([...rules.matchAll(HIDDEN)].map(m => [m[1], m[2]])), turns = /\.reveal\(\)/.test(fs.readFileSync(path.join(from, `${game}.cvl`), 'utf8'))
  // Every card and token is on the table all the time, and is only shown to those who may see it.
  let all = 0
  const check = (screens: Screen[]) => screens.forEach((s, viewer) => {
    const cards = s.areas.flatMap(a => a.pictures).filter(c => !c.name.startsWith('square')), ids = cards.map(c => c.id).filter(id => id)
    all ||= cards.length; if (cards.length !== all || new Set(ids).size !== ids.length) throw new Error(`there are ${cards.length} cards and tokens instead of ${all}, or one is there twice`)
    for (const a of s.areas) for (const c of a.pictures) if (!c.name.startsWith('square')) {
      if ((c.id === 0) !== (c.name === 'card/back')) throw new Error(`a card that can't be seen has the id ${c.id}`)
      const how = hidden.get(a.name); if (c.id && !turns && (how === 'face down' || how && a.owner !== viewer)) throw new Error(`player ${viewer} sees ${c.name} in ${a.name} of ${a.owner}`)
    }
  })
  let won = 0, seed = 0
  try {
    for (; seed < Math.max(8, counts); seed++) {
      all = 0; const r = playOut(module, least + seed % counts, seed, { check })
      for (const t of r.log) if (!t || /undefined|null|NaN|\[object/.test(t)) throw new Error(`this is no sentence: ${t}`)
      if (r.winners.length) won++
    }
    ok(`${game} is won`, won > 0 || game === 'golf-solitaire', `${won} of ${seed}`)
  } catch (e: any) { ok(`${game} can be played`, false, `game ${seed}: ${e.stack}`) }

  ok(`the module of ${game} has its rules`, new Host.Game(module, 0).rules() === rules)
  const sections = [...rules.matchAll(/^## (\d+)\. /gm)].map(m => m[1])
  ok(`the sections of ${game} count up`, sections.every((s, i) => Number(s) === i + 1), sections)
  ok(`${game} only refers to what is there`, [...rules.matchAll(/\(see (\d+)\)/g)].every(m => sections.includes(m[1])))
  const odd = rules.split('\n').filter(l => /\S {2}|,:|,,|\.\.|\( | \)|\bthe the\b|'s's|undefined|\[|\]/.test(l)); ok(`${game} reads well`, !odd.length, odd.join('\n  '))
}

const said = (game: string, ...lines: string[]) => { const rules = games.includes(game) ? read(`${game}/rules.md`).replace(/^ *- [\d.]* /gm, '').split('\n') : []; for (const l of lines) ok(`${game} says "${l}"`, rules.includes(l), rules.join('\n')) }
said('crazy-eights', 'If you have no cards in your hand:', '**Play a card**: choose a card in your hand that is playable (see 5), then play the card (see 6).', 'Otherwise, the current suit becomes the card\'s suit.', 'The card has the same rank as the top card of the discard pile.')
said('hearts', 'The leader becomes the player with the highest played card (see 6) among those whose played card matches the led suit.', 'You have no cards in your hand that match the led suit.', 'For each player: put all the cards in the player\'s passing pile into the hand of the player to the left of the player.')
said('oh-hell', 'Each player whose tricks are their bid does this: add your bid plus 10 to your score.')
said('rummy', '**Add a card to a meld**: choose a card in your hand that fits any meld (see 6), then put the card onto a meld that the card fits (see 6).')
said('five-card-draw', 'If there are at least 2 players still in (see 3):', 'Take the cost away from your chips.')

said('tic-tac-toe', 'Put one of your marks onto an empty square on the grid.', 'If 3 of your marks are in a line on the grid, across, down or diagonally, you win the game.')
said('connect-four', 'Put one of your discs onto an empty square on the grid, with no other such square below it.')
said('homeward', '**Move a runner**: choose one of your runners on the road, then move the runner by the card (see 5).', 'If you have exactly 3 runners in your home, you win the game.', '- The road, a row of 30 squares, numbered from 1.')

// What a table refuses, and who wins on a board.
if (games.includes('tic-tac-toe')) {
  const at = (game: string) => load(path.join(dir, 'out', game, 'game.wasm')), module = at('tic-tac-toe'), g = new Host.Game(module, 1)
  ok('it says how many can play', JSON.stringify(g.show(0).seating) === '{"least":2,"most":2,"best":2}')
  ok('nobody starts alone', g.play(0, [0]) && !g.play(0, [0]) && !g.show(0).offers.length); g.seat(2)
  for (const [what, player, choice] of [['who isn\'t asked', 1, [0, 0]], ['who isn\'t there', 2, [0, 0]], ['an offer that isn\'t there', 0, [1]], ['no square', 0, [0]], ['two squares', 0, [0, 1, 2]], ['a square that isn\'t there', 0, [0, 9]]] as [string, number, number[]][]) ok(`refuses ${what}`, !g.play(player, choice))
  const grid = (g: any) => g.show(1).areas.find((a: any) => a.name === 'grid').pictures.map((p: any) => p.name)
  ok('takes a good choice', g.play(0, [0, 4]) && grid(g)[4] === 'x' && g.show(1).choosing.join() === '1')
  ok('a taken square can\'t be chosen', g.show(1).offers[0].targets.length === 8 && g.show(1).offers[0].targets.every(t => t.index !== 4))
  // Squares by their place on the board, in turn, and who has won after the last of them and nobody before.
  const plays = (game: string, squares: number[], winners: string) => {
    const g = new Host.Game(at(game), 1); g.seat(2); let early = false
    squares.forEach((square, i) => { const who = i % 2, k = g.show(who).offers[0]?.targets.findIndex(t => t.index === square) ?? -1; early ||= g.show(0).over; if (k < 0 || !g.play(who, [0, k])) throw new Error(`${game} refuses square ${square}`) })
    const end = g.show(0); ok(`${game}: ${squares} is won by ${winners || 'nobody'}`, !early && end.over && end.winners.join() === winners, JSON.stringify([early, end.over, end.winners]))
  }
  for (const line of [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]]) { const others = [...Array(9).keys()].filter(i => !line.includes(i)); plays('tic-tac-toe', [line[0], others[0], line[1], others[1], line[2]], '0') }
  plays('tic-tac-toe', [0, 1, 2, 4, 3, 5, 7, 6, 8], ''); plays('tic-tac-toe', [0, 1, 2, 4, 3, 7], '1')
  plays('connect-four', [35, 28, 36, 29, 37, 30, 38], '0'); plays('connect-four', [35, 36, 28, 29, 21, 22, 14], '0')
  plays('connect-four', [35, 36, 29, 37, 30, 38, 23, 31, 24, 41, 17], '0') // up to the right
  // A line doesn't go on at the other side.
  const c = new Host.Game(at('connect-four'), 1); c.seat(2)
  for (const [i, square] of [35, 40, 36, 41, 33, 28, 34].entries()) { const k = c.show(i % 2).offers[0].targets.findIndex(t => t.index === square); ok(`connect-four takes ${square}`, k >= 0 && c.play(i % 2, [0, k])) }
  ok('connect-four goes on', !c.show(0).over)
}

// The best hand last.
const hands = ['2c 4d 7h 9s Kc', '2c 2d 7h 9s Kc', '2c 2d 7h 7s Kc', '2c 2d 2h 9s Kc', 'Ac 2d 3h 4s 5c', '2c 3d 4h 5s 6c', '2c 4c 7c 9c Kc', '2c 2d 2h 9s 9c', '2c 2d 2h 2s 9c', 'Ac 2c 3c 4c 5c', 'Tc Jc Qc Kc Ac']
const names: Record<string, string> = { T: '10', J: '.jack', Q: '.queen', K: '.king', A: '.ace', c: '.clubs', d: '.diamonds', h: '.hearts', s: '.spades' }, card = (c: string, i: number) => `Card(${i}, "", "", ${names[c[0]] ?? c[0]}, ${names[c[1]]})`
fs.writeFileSync(path.join(dir, 'poker.cvl'), `(List, print) := #import("std")\n(Card, acesHigh, poker) := #import("../table/cards")\nmain := () {\n${hands.map(h => `  print("\\(poker((${h.split(' ').map(card).join(', ')}), acesHigh))")\n`).join('')}}\n`)
const poker = cvl('run', path.join(dir, 'poker.cvl')), worth = poker.text.trim().split('\n').map(Number); ok('poker hands are in order', worth.length === hands.length && worth.every((n, i) => !i || n > worth[i - 1]), poker.text)

fs.writeFileSync(path.join(dir, 'war.cvl'), fs.readFileSync(path.join(dir, 'war.cvl'), 'utf8').replace('times(26)', 'times(13)'))
const again = cvl('build', path.join(dir, 'hoyle.cvl')); ok('a change to one game writes only that game', [...again.text.matchAll(/^out\/(.*): [\d]+ of/gm)].map(m => m[1]).join() === 'war/index.html,war/game.wasm,war/rules.md', again.text)
const audit = cvl('audit', path.join(dir, 'hoyle.cvl')); ok('and it is the same as a build from nothing', audit.code === 0, audit.text)

// Words that none of the games uses.
fs.writeFileSync(path.join(dir, 'rare.cvl'), `(List, Mut, Integer, Text, context, if, struct, with) := #import("std")
(File, Folder) := #import("std/target")
(Pile, acesHigh, fill, pile, shuffle, standardDeck) := #import("../table/cards")
(Game, Seats, compile, number, seats, times) := #import("../table/game")
rulebook := #import("../table/rulebook")

Player := struct(hand: Pile = pile("hand", .private), points: Mut(Integer) = number("points", 3))

players := context(Seats(Player))

play "play the game" := () {
  with(players, seats(2, .none, 2) { Player() }) {
    stock := pile("stock", .faceDown)
    fill(stock, standardDeck)
    shuffle(stock)
    players.*.each((you) { stock.take(3).moveTo(you.state.hand) })
    times(2) {
      players.*.each((you) {
        card "your card" := you.pick(you.state.hand)
        if(acesHigh.compare(card.rank(), stock.topOne().rank()) == .less) { you.state.points -= 1 } else { card.moveTo(stock) }
        if(acesHigh.compare(card.rank(), 10) != .greater) { card.reveal() }
      })
    }
    players.*.highest((p) p.state.hand.topOne().rank(), by: acesHigh).win()
  }
}

game := Game("Rare", "Use rare words.", play: play)

build := (_: List(Text)) Folder :: Folder((File("rare.md", rulebook.compile(game)), File("rare.wasm", compile(game, ""))))
`)
const rare = cvl('build', path.join(dir, 'rare.cvl')); ok('the other words build', rare.code === 0, rare.text)
if (!rare.code) { const text = read('rare.md'); for (const l of ['2 or more players, best with 2.', 'If your card is lower than the top card of the stock (see 2), take 1 away from your points.']) ok(`the rare words say "${l}"`, text.includes(l), text); for (let seed = 0; seed < 5; seed++) playOut(load(path.join(dir, 'out/rare.wasm')), 2 + seed, seed) }

console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
