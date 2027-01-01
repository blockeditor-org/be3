// The card games: all of them build, can be played to the end with any number of players without losing a card, and have a
// rulebook whose references lead somewhere.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import vm from 'node:vm'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), from = path.join(root, 'examples/cards')
fs.cpSync(from, dir, { recursive: true, dereference: true, filter: f => !['out', '.cvl'].includes(path.basename(f)) })
const cvl = (...args: string[]) => { const r = spawnSync(process.execPath, [path.join(root, 'src/main.mjs'), ...args], { encoding: 'utf8' }); return { code: r.status, text: r.stdout + r.stderr } }
const read = (f: string) => fs.readFileSync(path.join(dir, 'out', f), 'utf8')
let bad = 0, n = 0
const ok = (what: string, yes: boolean, got: unknown = '') => { n++; if (!yes) { bad++; console.log(`WRONG: ${what}\n  ${got}`) } }

const built = cvl('build', path.join(dir, 'hoyle.cvl')); ok('the games build', built.code === 0, built.text)
const games = built.code ? [] : fs.readdirSync(path.join(dir, 'out'), { withFileTypes: true }).filter(f => f.isDirectory()).map(f => f.name)
ok('all of them', games.length === fs.readdirSync(path.join(from, 'games')).filter(f => /\w\.cvl$/.test(f)).length, games)

for (const game of games) {
  const Cards = vm.runInNewContext(`${read('runtime.js')}${read(`${game}/play.js`)}; Cards`, { Math, Date }), [least, most] = Cards.rules.table.players, counts = (most ?? least + 9) - least + 1
  let won = 0, seed = 0
  try {
    for (; seed < Math.max(12, 2 * counts); seed++) {
      const g = new Cards.Game(Cards.rules, { players: least + seed % counts, seed, viewer: 0, strict: true }), steps = g.play(); let r = steps.next(), thought = false
      while (!r.done && r.value.type !== 'over') {
        const e = r.value, think: boolean = seed === 0 && e.type === 'ask' && !thought && e.choices.length > 0; thought ||= think
        r = steps.next(e.type !== 'ask' ? undefined : think ? Cards.think(g, e, 5) : Cards.randomMove(e.choices, () => g.chance()))
      }
      const cards = g.state.piles.flat()
      if (cards.length !== g.cards_.length || new Set(cards).size !== cards.length) throw new Error('cards were lost or copied')
      if (g.state.stuck && !g.state.long) throw new Error('nobody could move')
      for (const e of g.log) { const t = g.text(e); if (!t || /undefined|null|NaN|\[object/.test(t)) throw new Error(`this is no sentence: ${t}`) }
      if (g.state.winners.length) won++
    }
    ok(`${game} is won`, won > 0 || game === 'golf-solitaire', `${won} of ${seed}`)
  } catch (e: any) { ok(`${game} can be played`, false, `game ${seed}: ${e.stack}`) }

  const rules = read(`${game}/rules.md`), sections = [...rules.matchAll(/^## (\d+)\. /gm)].map(m => m[1])
  ok(`the sections of ${game} count up`, sections.every((s, i) => Number(s) === i + 1), sections)
  ok(`${game} only refers to what is there`, [...rules.matchAll(/\(see (\d+)\)/g)].every(m => sections.includes(m[1])))
  const odd = rules.split('\n').filter(l => /\S {2}|,:|,,|\.\.|\( | \)|\bthe the\b|'s's|undefined|\[|\]/.test(l)); ok(`${game} reads well`, !odd.length, odd.join('\n  '))
}

const said = (game: string, ...lines: string[]) => { const rules = games.includes(game) ? read(`${game}/rules.md`).replace(/^ *- [\d.]* /gm, '').split('\n') : []; for (const l of lines) ok(`${game} says "${l}"`, rules.includes(l), rules.join('\n')) }
said('crazy-eights', 'If you have no cards in your hand:', '**Play a card**: choose a card in your hand that is playable (see 5), then play the card (see 6).', 'Otherwise, the current suit becomes the card\'s suit.', 'The card has the same rank as the top card of the discard pile.')
said('hearts', 'The leader becomes the player with the highest played card among those whose played card matches the led suit.', 'You have no cards in your hand that match the led suit.', 'For each player: put all the cards in the player\'s passing pile into the hand of the player to the left of the player.')
said('oh-hell', 'Each player whose tricks are their bid does this: add your bid plus 10 to your score.')
said('rummy', '**Add a card to a meld**: choose a card in your hand that fits any meld (see 6), then put the card onto a meld that the card fits (see 6).')
said('five-card-draw', 'If there are at least 2 players still in (see 3):', 'Take the cost away from your chips.')

const poker = vm.runInNewContext(`${fs.readFileSync(path.join(from, 'runtime.js'), 'utf8')}; Cards.poker`), hand = (s: string) => poker(s.split(' ').map(c => [({ T: 10, J: 11, Q: 12, K: 13, A: 14 } as Record<string, number>)[c[0]] ?? Number(c[0]), c[1]]))
const hands = ['2c 4d 7h 9s Kc', '2c 2d 7h 9s Kc', '2c 2d 7h 7s Kc', '2c 2d 2h 9s Kc', 'Ac 2d 3h 4s 5c', '2c 3d 4h 5s 6c', '2c 4c 7c 9c Kc', '2c 2d 2h 9s 9c', '2c 2d 2h 2s 9c', 'Ac 2c 3c 4c 5c', 'Tc Jc Qc Kc Ac']
ok('poker hands are in order', hands.every((h, i) => !i || hand(h) > hand(hands[i - 1])), hands.map(hand))

fs.writeFileSync(path.join(dir, 'games/war.cvl'), fs.readFileSync(path.join(dir, 'games/war.cvl'), 'utf8').replace('times(26)', 'times(13)'))
const again = cvl('build', path.join(dir, 'hoyle.cvl')); ok('a change to one game writes only that game', [...again.text.matchAll(/^out\/(.*): [\d]+ of/gm)].map(m => m[1]).join() === 'war/index.html,war/play.js,war/rules.md', again.text)
const audit = cvl('audit', path.join(dir, 'hoyle.cvl')); ok('and it is the same as a build from nothing', audit.code === 0, audit.text)
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
