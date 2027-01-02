'use strict'
// The program around a compiled game (table.cvl), for a page and for tests. It gives the game what it asks for, keeps what
// happened, and turns what a player can see into plain data.
const Host = (() => {
  const base64 = text => Uint8Array.from(atob(text), c => c.charCodeAt(0))

  class Game {
    /** `module` is a WebAssembly.Module, and `seed` decides everything that is left to chance. */
    constructor(module, seed = Math.floor(Math.random() * 2 ** 32)) {
      this.seed = seed >>> 0; this.log = []; this.choice = []; this.screen = null; this.said = ''; this.stopped = null
      const last = list => list[list.length - 1]
      this.it = new WebAssembly.Instance(module, {
        host: {
          fail: at => { throw new Error(this.text(at)) },
          print: at => { console.log(this.text(at)) },
          random: below => this.random(below),
          chosen: i => this.choice[i] ?? -1,
          record: at => { this.log.push(this.text(at)) },
          area: (id, owner, look, name) => { this.screen.areas.push({ id, owner, look: ['stack', 'row', 'column'][look] ?? 'grid', columns: Math.max(look - 2, 0), name: this.text(name), pictures: [] }) },
          picture: (id, name) => { last(this.screen.areas).pictures.push({ id, name: this.text(name) }) },
          value: (owner, name, text) => { this.screen.values.push({ owner, name: this.text(name), text: this.text(text) }) },
          seating: (least, most, best) => { this.screen.seating = { least, most, best } },
          choosing: player => { this.screen.choosing.push(player) },
          offer: (least, most, label) => { this.screen.offers.push({ label: this.text(label), least, most, targets: [] }) },
          target: (area, index) => { last(this.screen.offers).targets.push({ area, index }) },
          words: text => { last(this.screen.offers).targets.push({ words: this.text(text) }) },
          over: () => { this.screen.over = true },
          winner: player => { this.screen.winners.push(player) },
          say: at => { this.said += this.text(at) },
        },
      }).exports
      this.it.start()
    }
    text(at) { const b = this.it.memory.buffer; return new TextDecoder().decode(new Uint8Array(b, at + 4, new DataView(b).getUint32(at, true))) }
    random(below) {
      let t = (this.seed = (this.seed + 0x6D2B79F5) >>> 0)
      t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      return Math.floor(((t ^ (t >>> 14)) >>> 0) / 4294967296 * below)
    }
    /** What a player sees and can do, or what someone sees who only watches. */
    show(player) {
      this.screen = { areas: [], values: [], offers: [], choosing: [], seating: null, over: false, winners: [] }
      this.it.show(player); return this.screen
    }
    /** `choice` is the number of an offer, and then those of the targets, counting up. Gives false if they can't do that. */
    play(player, choice) {
      this.choice = choice; const logged = this.log.length
      if (this.it.play(player)) return true
      this.log.length = logged; return false
    }
    /** Would that be possible? */
    could(player, choice) { const was = this.save(); try { return this.play(player, choice) } catch { return false } finally { this.load(was) } }
    /** Lets players join, and starts. */
    seat(players) { for (let i = 0; i < players; i++) this.play(i, [0]); if (this.show(0).seating) this.play(0, [0]) }
    rules() { this.said = ''; this.it.rules(); return this.said }
    /** Everything there is to a game between two choices. */
    save() { return { memory: this.it.memory.buffer.slice(0), globals: Object.entries(this.it).filter(([, v]) => v instanceof WebAssembly.Global).map(([k, v]) => [k, v.value]), seed: this.seed, log: this.log.slice() } }
    load(from) {
      const more = from.memory.byteLength - this.it.memory.buffer.byteLength; if (more > 0) this.it.memory.grow(more / 65536)
      const all = new Uint8Array(this.it.memory.buffer); all.set(new Uint8Array(from.memory)); all.fill(0, from.memory.byteLength)
      for (const [k, v] of from.globals) this.it[k].value = v
      this.seed = from.seed; this.log = from.log.slice()
    }
  }
  return { Game, base64 }
})()
if (typeof module !== 'undefined') module.exports = Host
