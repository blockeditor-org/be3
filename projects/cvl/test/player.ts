// Plays a compiled game at random, and checks what has to be true of any game: a copy of it goes on alike, and nobody is shown a
// card that they may not see.
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'

type Target = { area?: number; index?: number; words?: string }
type Offer = { label: string; least: number; most: number; targets: Target[] }
type Area = { id: number; owner: number; look: string; name: string; pictures: { id: number; name: string }[] }
export type Screen = { areas: Area[]; values: { owner: number; name: string; text: string }[]; offers: Offer[]; choosing: number[]; seating: { least: number; most: number; best: number } | null; over: boolean; winners: number[] }
export type Game = { log: string[]; seed: number; random(below: number): number; show(player: number): Screen; play(player: number, choice: number[]): boolean; seat(players: number): void; rules(): string; save(): any; load(from: any): void; it: { memory: WebAssembly.Memory } }
export const Host: { Game: new (module: WebAssembly.Module, seed: number) => Game } = createRequire(import.meta.url)(path.join(import.meta.dirname, '../examples/table/host.js'))
export const load = (file: string) => new WebAssembly.Module(new Uint8Array(fs.readFileSync(file)))

/** Numbers that only depend on a seed, apart from those of the game. */
export const chance = (seed: number) => { let s = seed >>> 0; return (below: number) => { s = (Math.imul(s, 1103515245) + 12345) >>> 0; return Math.floor((s >>> 8) / 2 ** 24 * below) } }

function choose(g: Game, player: number, offers: Offer[], any: (below: number) => number): number[] {
  // Lean towards offers with something to choose, such as playing a card.
  const weights = offers.map(o => o.targets.length && o.most ? Math.min(o.targets.length, 4) : 1); let t = any(weights.reduce((a, b) => a + b, 0)), i = 0; while (t >= weights[i]) t -= weights[i++]
  for (const at of [i, ...offers.keys()]) {
    const o = offers[at], n = o.targets.length
    for (let tries = 0; tries < 300; tries++) {
      const left = [...Array(n).keys()], size = o.least + any(Math.min(tries > 100 ? 0 : o.most - o.least, 3) + 1), got: number[] = []
      for (let k = 0; k < size; k++) got.push(...left.splice(any(left.length), 1))
      const choice = [at, ...got.sort((a, b) => a - b)]; if (g.play(player, choice)) return choice
    }
  }
  throw new Error(`player ${player} can do nothing of ${JSON.stringify(offers).slice(0, 500)}`)
}

export type Result = { choices: number; winners: number[]; ended: boolean; log: string[]; screen: Screen; bytes: number }
/** `check` looks at the screens of everyone, and of someone who only watches, before each choice. */
export function playOut(module: WebAssembly.Module, players: number, seed: number, { most = 3000, check = (_: Screen[]) => {} } = {}): Result {
  const g = new Host.Game(module, seed), any = chance(seed * 7 + 1); g.seat(players)
  let n = 0, copy: { from: any; log: number; at: number } | null = null; const done: [number, number[]][] = [], stop = 5 + any(40)
  const screens = () => [...Array(players + 1).keys()].map(i => g.show(i))
  for (; ; n++) {
    const all = screens(); check(all); const last = all[players]
    if (last.over || n >= most) {
      if (copy) {
        const end = JSON.stringify(all), log = g.log.join('\n'); g.load(copy.from)
        for (const [p, choice] of done.slice(copy.at)) if (!g.play(p, choice)) throw new Error('a copy of the game did not allow the same')
        if (JSON.stringify(screens()) !== end || g.log.join('\n') !== log) throw new Error('a copy of the game went on in another way')
      }
      return { choices: n, winners: last.winners, ended: last.over, log: g.log, screen: last, bytes: g.it.memory.buffer.byteLength }
    }
    if (n === stop) copy = { from: g.save(), log: g.log.length, at: done.length }
    if (!last.choosing.length) throw new Error('nobody can do anything')
    for (const p of last.choosing.keys()) if (!all[last.choosing[p]].offers.length) throw new Error('someone has to choose, and has no offers')
    const p = last.choosing[any(last.choosing.length)]; done.push([p, choose(g, p, all[p].offers, any)])
  }
}
