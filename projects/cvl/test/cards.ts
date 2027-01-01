// The card games: all of them build, can be played to the end with any number of players without losing a card, and have a
// rulebook whose references lead somewhere and which is in the module too.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Host, load, playOut, type Screen } from './player.ts'

const root = path.join(import.meta.dirname, '..'), top = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), dir = path.join(top, 'cards'), from = path.join(root, 'examples/cards')
fs.cpSync(path.join(root, 'examples'), top, { recursive: true, dereference: true, filter: f => !['out', '.cvl'].includes(path.basename(f)) })
const cvl = (...args: string[]) => { const r = spawnSync(process.execPath, [path.join(root, 'src/main.mjs'), ...args], { encoding: 'utf8' }); return { code: r.status, text: r.stdout + r.stderr } }
const read = (f: string) => fs.readFileSync(path.join(dir, 'out', f), 'utf8')
let bad = 0, n = 0
const ok = (what: string, yes: boolean, got: unknown = '') => { n++; if (!yes) { bad++; console.log(`WRONG: ${what}\n  ${got}`) } }

const built = cvl('build', path.join(dir, 'hoyle.cvl')); ok('the games build', built.code === 0, built.text)
const games = built.code ? [] : fs.readdirSync(path.join(dir, 'out'), { withFileTypes: true }).filter(f => f.isDirectory()).map(f => f.name)
ok('all of them', games.length === fs.readdirSync(path.join(from, 'games')).filter(f => /\w\.cvl$/.test(f)).length, games)

// Whether the cards in a place may be seen, as the rules say it.
const HIDDEN = /^- (?:The |An? |\d+ )?(.*?), (?:which is one card, )?(face down|which only they can see)/gm
for (const game of games) {
  const rules = read(`${game}/rules.md`), module = load(path.join(dir, 'out', game, 'game.wasm')), { least, most } = new Host.Game(module, 0).show(0).seating!, counts = Math.min(most, least + 9) - least + 1
  const hidden = new Map([...rules.matchAll(HIDDEN)].map(m => [m[1], m[2]])), turns = /\.reveal\(\)/.test(fs.readFileSync(path.join(from, `games/${game}.cvl`), 'utf8'))
  // Every card is on the table all the time, and is only shown to those who may see it.
  let all = 0
  const check = (screens: Screen[]) => screens.forEach((s, viewer) => {
    const cards = s.areas.flatMap(a => a.pictures), ids = cards.map(c => c.id).filter(id => id)
    all ||= cards.length; if (cards.length !== all || new Set(ids).size !== ids.length) throw new Error(`there are ${cards.length} cards instead of ${all}, or one is there twice`)
    for (const a of s.areas) for (const c of a.pictures) {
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

// The best hand last.
const hands = ['2c 4d 7h 9s Kc', '2c 2d 7h 9s Kc', '2c 2d 7h 7s Kc', '2c 2d 2h 9s Kc', 'Ac 2d 3h 4s 5c', '2c 3d 4h 5s 6c', '2c 4c 7c 9c Kc', '2c 2d 2h 9s 9c', '2c 2d 2h 2s 9c', 'Ac 2c 3c 4c 5c', 'Tc Jc Qc Kc Ac']
const names: Record<string, string> = { T: '10', J: '.jack', Q: '.queen', K: '.king', A: '.ace', c: '.clubs', d: '.diamonds', h: '.hearts', s: '.spades' }, card = (c: string, i: number) => `Card(${i}, ${names[c[0]] ?? c[0]}, ${names[c[1]]})`
fs.writeFileSync(path.join(dir, 'poker.cvl'), `(List, print) := #import("std")\n(Card, acesHigh, poker) := #import("./cards")\nmain := () {\n${hands.map(h => `  print("\\(poker((${h.split(' ').map(card).join(', ')}), acesHigh))")\n`).join('')}}\n`)
const poker = cvl('run', path.join(dir, 'poker.cvl')), worth = poker.text.trim().split('\n').map(Number); ok('poker hands are in order', worth.length === hands.length && worth.every((n, i) => !i || n > worth[i - 1]), poker.text)

fs.writeFileSync(path.join(dir, 'games/war.cvl'), fs.readFileSync(path.join(dir, 'games/war.cvl'), 'utf8').replace('times(26)', 'times(13)'))
const again = cvl('build', path.join(dir, 'hoyle.cvl')); ok('a change to one game writes only that game', [...again.text.matchAll(/^out\/(.*): [\d]+ of/gm)].map(m => m[1]).join() === 'war/index.html,war/game.wasm,war/rules.md', again.text)
const audit = cvl('audit', path.join(dir, 'hoyle.cvl')); ok('and it is the same as a build from nothing', audit.code === 0, audit.text)

// Words that none of the games uses.
fs.writeFileSync(path.join(dir, 'rare.cvl'), `(List, Mut, Integer, Text, context, if, struct, with) := #import("std")
(File, Folder) := #import("std/target")
(CardGame, Pile, Seats, acesHigh, compile, number, pile, seats, shuffle, standardDeck, times) := #import("./cards")
rulebook := #import("./rulebook")

Player := struct(hand: Pile = pile("hand", .private), points: Mut(Integer) = number("points", 3))

players := context(Seats(Player))

play "play the game" := () {
  with(players, seats(2, .none, 2) { Player() }) {
    stock := pile("stock", .faceDown)
    stock.fill(standardDeck)
    shuffle(stock)
    players.*.each((you) { stock.take(3).moveTo(you.state.hand) })
    times(2) {
      players.*.each((you) {
        card "your card" := you.pick(you.state.hand)
        if(acesHigh.compare(card.rank(), stock.card().rank()) == .less) { you.state.points -= 1 } else { card.moveTo(stock) }
        if(acesHigh.compare(card.rank(), 10) != .greater) { card.reveal() }
      })
    }
    players.*.highest((p) p.state.hand.card().rank(), by: acesHigh).win()
  }
}

game := CardGame("Rare", "Use rare words.", play: play)

build := (_: List(Text)) Folder :: Folder((File("rare.md", rulebook.compile(game)), File("rare.wasm", compile(game, ""))))
`)
const rare = cvl('build', path.join(dir, 'rare.cvl')); ok('the other words build', rare.code === 0, rare.text)
if (!rare.code) { const text = read('rare.md'); for (const l of ['2 or more players, best with 2.', 'If your card is lower than the top card of the stock (see 2), take 1 away from your points.']) ok(`the rare words say "${l}"`, text.includes(l), text); for (let seed = 0; seed < 5; seed++) playOut(load(path.join(dir, 'out/rare.wasm')), 2 + seed, seed) }

console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
