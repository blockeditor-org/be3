'use strict'
// Draws any compiled game (host.js), for everyone at one screen. It only knows what the game shows to whoever is looking.
const Table = (() => {
  const NAMES = ['Ada', 'Bruno', 'Cleo', 'Dev', 'Esme', 'Finn', 'Gus', 'Hana', 'Ivo', 'Juno', 'Kai', 'Lena', 'Milo', 'Nora', 'Otto', 'Pia', 'Quinn', 'Rosa', 'Sam', 'Tess', 'Uma', 'Viktor', 'Wren', 'Xavi', 'Yara', 'Zeno']
  const SUITS = { clubs: '\u2663', diamonds: '\u2666', hearts: '\u2665', spades: '\u2660' }, RED = ['hearts', 'diamonds'], SHORT = { ace: 'A', jack: 'J', queen: 'Q', king: 'K' }, MARKS = { x: '\u2715', o: '\u25cb' }
  const INK = { red: '#d3202f', yellow: '#f5c518', green: '#1d8a4a', blue: '#1c62c9', orange: '#e0701a', purple: '#7a3fb0', black: '#23252b', white: '#f4f4f0' }, LIGHT = ['yellow', 'white']
  const RANKS = ['ace', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'jack', 'queen', 'king']
  const still = matchMedia('(prefers-reduced-motion:reduce)').matches
  const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`), cap = s => s.charAt(0).toUpperCase() + s.slice(1), named = s => s.replace(/\{(\d+)\}/g, (_, n) => nameOf(+n)), nameOf = i => NAMES[i] ?? `Player ${i + 1}`

  // The rules are Markdown with headings, paragraphs and lists. "see 6" becomes a link to section 6.
  function rulesHtml(text) {
    const inline = s => esc(s).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/see (\d+)\)/g, '<a href="#rules-$1">see $1</a>)')
    let html = '', depth = -1
    const to = d => { while (depth > d) { html += '</li></ul>'; depth-- } if (d < 0) return; if (depth === d) html += '</li>'; while (depth < d) { html += '<ul>'; depth++ } html += '<li>' }
    for (const line of text.split('\n')) {
      const item = /^( *)- (?:([\d.]+) )?(.*)$/.exec(line), head = /^(#+) (?:(\d+)\. )?(.*)$/.exec(line)
      if (item) { to(item[1].length / 2); html += `${item[2] ? `<span>${item[2]}</span> ` : ''}${inline(item[3])}` }
      else if (head) { to(-1); html += head[1] === '#' ? `<h2>${inline(head[3])}</h2>` : `<h3${head[2] ? ` id="rules-${head[2]}" tabindex="-1"` : ''}>${head[2] ? `${head[2]}. ` : ''}${inline(head[3])}</h3>` }
      else if (line.trim()) { to(-1); html += `<p>${inline(line)}</p>` }
    }
    to(-1); return html
  }

  // A picture, by its name: "card/8/hearts", "card/back", or anything else as a tile.
  function picture(name, tag, attributes, classes) {
    const [kind, rank, suit] = name.split('/')
    if (kind === 'square') return `<${tag} class="tile ${classes}" ${attributes} aria-label="${esc(`square ${rank ?? ''}`.trim())}">${rank ? `<small>${esc(rank)}</small>` : ''}</${tag}>`
    if (kind === 'disc') return `<${tag} class="tile ${classes}" ${attributes} aria-label="${esc(`${rank} disc`)}"><span class="disc" style="background:${INK[rank] ?? INK.black}"></span></${tag}>`
    if (kind !== 'card') return `<${tag} class="tile ${classes}" ${attributes} aria-label="${esc(name)}">${MARKS[name] ?? esc(name)}</${tag}>`
    if (rank === 'back') return `<${tag} class="card back ${classes}" ${attributes} aria-label="face-down card"></${tag}>`
    const symbol = SUITS[suit], short = SHORT[rank] ?? rank, court = ['jack', 'queen', 'king'].includes(rank)
    const all = [classes, symbol ? RED.includes(suit) ? 'red' : '' : 'ink', court ? 'picture' : '', LIGHT.includes(suit) ? 'light' : ''].filter(Boolean).join(' ')
    const inner = symbol ? `<b>${short}<u>${symbol}</u></b><em>${court ? short : symbol}</em>` : `<b>${esc(cap(rank))}</b>${/^\d+$/.test(rank) ? `<em>${rank}</em>` : ''}`
    return `<${tag} class="card ${all}" ${attributes} aria-label="${esc(symbol ? `${rank} of ${suit}` : `${suit} ${rank}`.trim())}"${symbol ? '' : ` style="background:${INK[suit] ?? INK.black}"`}>${inner}</${tag}>`
  }
  const words = text => SUITS[text] ? `<span class="${RED.includes(text) ? 'red' : ''}">${SUITS[text]}</span> ${text}` : INK[text] ? `<span style="color:${INK[text]}">\u25cf</span> ${text}` : esc(named(text))

  /** Plays a game in `root`. `text` is its module in base64, and `home` leads to the page with the other games, if there is one. */
  function mount(root, title, text, home) {
    const module = new WebAssembly.Module(Host.base64(text)), seating = new Host.Game(module).show(0).seating
    let players = seating.best, me = 0, game, view, chosen = [], said = '', owners = {}
    const counts = Array.from({ length: Math.min(seating.most, 12) - seating.least + 1 }, (_, i) => seating.least + i)
    root.innerHTML = `<header>${home ? `<a href="${esc(home)}">All games</a>` : ''}<h1>${esc(title)}</h1>${counts.length > 1 ? `<label>Players <select id="players">${counts.map(n => `<option${n === players ? ' selected' : ''}>${n}</option>`).join('')}</select></label>` : ''}<label id="me">Seen by <select></select></label><button class="quiet" id="rules">Rules</button><button class="quiet" id="new">New game</button></header>
      <div class="columns"><div class="felt"><div class="seats"></div><div class="middle"></div><div class="ask" aria-live="polite"></div><div class="mine"></div></div><aside><h2>What happened</h2><ol></ol></aside></div>
      <dialog><button id="close">Close</button>${rulesHtml(new Host.Game(module).rules())}</dialog>`
    const $ = s => root.querySelector(s), dialog = $('dialog'), who = $('#me select')
    if (counts.length > 1) $('#players').onchange = e => { players = +e.target.value; start() }
    $('#new').onclick = start; $('#rules').onclick = () => dialog.showModal(); $('#close').onclick = () => dialog.close()
    who.onchange = () => look(+who.value)

    function start() { api.game = game = new Host.Game(module); game.seat(players); owners = {}; $('#me').hidden = players === 1; who.innerHTML = `${Array.from({ length: players }, (_, i) => `<option value="${i}">${nameOf(i)}</option>`).join('')}<option value="${players}">someone who watches</option>`; look(0) }
    function look(player) { me = player; who.value = me; chosen = []; said = ''; draw(false) }

    // ---- choosing
    // What can be chosen on the table: for each thing, the offers that it is a target of and its place in them.
    const thing = (area, index) => view.offers.flatMap((o, i) => o.targets.flatMap((t, k) => t.area === area && t.index === index ? [[i, k]] : []))
    const single = o => o.least === 1 && o.most === 1
    const choiceOf = i => [i, ...chosen.map(([area, index]) => view.offers[i].targets.findIndex(t => t.area === area && t.index === index)).sort((a, b) => a - b)]
    const fits = i => { const c = choiceOf(i), o = view.offers[i]; return !c.includes(-1) && chosen.length >= o.least && chosen.length <= o.most && game.could(me, c) }
    function send(choice) { const ok = game.play(me, choice); chosen = []; said = ok ? '' : 'That doesn\u2019t go together.'; draw(ok) }

    // ---- drawing
    function cell(area, p, index) {
      const can = thing(area.id, index).length > 0, picked = chosen.some(c => c[0] === area.id && c[1] === index)
      return picture(p.name, can ? 'button' : 'div', `${p.id ? `data-id="${p.id}"` : ''} ${can ? `data-thing="${area.id},${index}"` : ''}`, `${can ? 'can' : ''} ${picked ? 'chosen' : ''}`)
    }
    function area(a, label) {
      const n = a.pictures.length, whole = thing(a.id, -1).length > 0, narrow = root.clientWidth < 520, cells = a.pictures.map((p, i) => ({ p, i })), some = cells.some(c => thing(a.id, c.i).length)
      const caption = `${label ? esc(cap(a.name)) : ''}${n > 1 && a.look !== 'grid' ? ` (${n})` : ''}`.trim(), all = list => list.map(c => `<i>${cell(a, c.p, c.i)}</i>`).join('')
      let html
      if (!n) html = '<div class="slot"></div>'
      else if (a.look === 'grid') html = `<div class="grid${a.columns > 3 ? ' small' : ''}" style="--columns:${a.columns}">${all(cells)}</div>`
      else if (a.look === 'column') html = `<div class="cascade">${all(cells)}</div>`
      else if (a.look === 'row' && a.owner !== me && a.pictures.every(p => !p.id) && !some) html = `<div class="row">${all(cells.slice(0, narrow ? 8 : 13))}</div>`
      else if (a.look === 'row') {
        const key = ({ p }) => { const [, rank, suit] = p.name.split('/'); return Object.keys(SUITS).concat(Object.keys(INK)).indexOf(suit) * 100 + RANKS.indexOf(rank) }
        if (a.owner === me && cells.every(c => c.p.id)) cells.sort((x, y) => key(x) - key(y))
        const rows = Math.ceil(n / (narrow ? 9 : 24)), size = Math.ceil(n / rows); html = Array.from({ length: rows }, (_, i) => `<div class="row">${all(cells.slice(i * size, (i + 1) * size))}</div>`).join('')
      } else html = cell(a, a.pictures[n - 1], n - 1)
      if (whole) html = `<button class="take" data-thing="${a.id},-1" aria-label="${esc(a.name)}">${html.replace(/<(\/?)button/g, '<$1div')}</button>`
      return `<div class="pile" data-place="${a.id}">${html}${caption ? `<small>${caption}</small>` : ''}</div>`
    }
    // Areas with one name beside each other are a family, and if there are many of them the empty ones aren't shown.
    function areas(owner) {
      const families = []; for (const a of view.areas) if (a.owner === owner) { const f = families[families.length - 1]; if (f && f[0].name === a.name) f.push(a); else families.push([a]) }
      return families.map(f => {
        if (f.length === 1) return f[0].pictures.length || owner < 0 || owner === me && f[0].look !== 'stack' ? area(f[0], !(owner === me && f[0].name === 'hand')) : ''
        const some = f.length > 8 ? f.filter(a => a.pictures.length || thing(a.id, -1).length) : f
        return some.length ? `<div class="family${f.length > 8 ? '' : ' tall'}">${some.map(a => area(a, false)).join('')}</div>` : ''
      }).join('')
    }
    const values = owner => view.values.filter(v => v.owner === owner), stats = owner => values(owner).map(v => `<span>${esc(cap(v.name))}${v.text ? ` ${words(v.text)}` : ''}</span>`).join('')
    function draw(moved) {
      const from = {}, places = {}
      root.querySelectorAll('[data-id]').forEach(e => { from[e.dataset.id] = e.getBoundingClientRect() }); root.querySelectorAll('[data-place]').forEach(e => { places[e.dataset.place] = e.getBoundingClientRect() })
      view = game.show(me); const on = i => view.choosing.includes(i) ? ' on' : ''
      $('.seats').innerHTML = Array.from({ length: players }, (_, i) => i).filter(i => i !== me).map(i => `<div class="seat${on(i)}"><div class="who">${esc(nameOf(i))}${stats(i)}</div><div class="piles">${areas(i)}</div></div>`).join('')
      $('.middle').innerHTML = areas(-1) + values(-1).map(v => `<div class="chip"><small>${esc(cap(v.name))}</small>${v.text ? words(v.text) : 'yes'}</div>`).join('')
      const mine = me < players ? areas(me) : ''; $('.mine').hidden = me >= players || !mine && !values(me).length; $('.mine').className = `mine${on(me)}`
      $('.mine').innerHTML = `<div class="who">${esc(nameOf(me))}${stats(me)}</div><div class="piles">${mine}</div>`
      prompt()
      $('aside ol').innerHTML = game.log.slice(-80).reverse().map(l => `<li>${esc(named(l))}</li>`).join('')
      const was = owners; owners = {}; for (const a of view.areas) for (const p of a.pictures) if (p.id) owners[p.id] = a.id
      if (moved && !still) root.querySelectorAll('[data-id]').forEach(e => { // let what moved slide to its new place
        const id = e.dataset.id; if (was[id] === undefined || was[id] === owners[id]) return
        const a = from[id] ?? places[was[id]], b = e.getBoundingClientRect(); if (!a?.width || !b.width) return
        e.animate([{ transform: `translate(${a.left - b.left}px,${a.top - b.top}px)`, zIndex: 9 }, { transform: 'none', zIndex: 9 }], { duration: 300, easing: 'cubic-bezier(.2,.8,.3,1)' })
      })
    }
    function prompt() {
      const el = $('.ask'); el.className = 'ask'
      if (view.over) {
        const w = view.winners.map(i => esc(nameOf(i))), all = w.length > 1 ? `${w.slice(0, -1).join(', ')} and ${w[w.length - 1]} share the win!` : w.length ? `${w[0]} wins!` : players === 1 ? 'No moves left. Try another deal!' : 'Nobody wins.'
        el.classList.add('over'); el.innerHTML = `<p>${all}</p><button class="main" data-again>Play again</button>`; return
      }
      if (!view.offers.length) { el.innerHTML = `<p>${said ? `${said} ` : ''}Waiting for ${view.choosing.map(i => esc(nameOf(i))).join(' and ')}.</p>${view.choosing.map(i => `<button class="main" data-look="${i}">${esc(nameOf(i))} is here</button>`).join('')}`; return }
      const say = [], buttons = []
      view.offers.forEach((o, i) => {
        const label = esc(cap(o.label)); if (!o.most) { buttons.push(`<button data-choice="${i}">${label}</button>`); return }
        say.push(o.label)
        o.targets.forEach((t, k) => { if (t.words !== undefined) buttons.push(`<button data-choice="${i},${k}">${words(t.words)}</button>`) })
        if (o.targets.some(t => t.words !== undefined) || o.targets.every(t => t.index < 0)) return
        if (single(o)) { if (chosen.length && fits(i) && !view.offers.every(single)) buttons.push(`<button class="main" data-chosen="${i}">${label}</button>`); return }
        buttons.push(`<button class="main" data-chosen="${i}"${fits(i) ? '' : ' disabled'}>${!o.least && !chosen.length ? 'Choose none' : view.offers.length === 1 ? `Choose ${chosen.length || ''}` : label}</button>`)
      })
      el.innerHTML = `<p>${said ? `${said} ` : ''}${esc(say.length ? cap([...new Set(say)].join(', or ')) : 'Your move')}</p>${buttons.join('')}`
    }

    root.onclick = e => {
      const see = e.target.closest('dialog a[href^="#"]')
      if (see) { e.preventDefault(); const h = $(see.getAttribute('href')); h.focus({ preventScroll: true }); h.scrollIntoView({ behavior: still ? 'auto' : 'smooth' }); return }
      const d = e.target.closest('[data-thing],[data-choice],[data-chosen],[data-again],[data-look]')?.dataset; if (!d) return
      if ('again' in d) return start()
      if (d.look) return look(+d.look)
      if (d.choice) return send(d.choice.split(',').map(Number))
      if (d.chosen) return send(choiceOf(+d.chosen))
      const [at, index] = d.thing.split(',').map(Number), all = thing(at, index)
      if (index < 0) { const [i, k] = all[0]; return send(view.offers[i].most ? [i, k] : [i]) }
      if (all.length === 1 && single(view.offers[all[0][0]])) return send(all[0])
      const room = Math.max(...all.map(([i]) => view.offers[i].most)), same = c => c[0] === at && c[1] === index
      chosen = chosen.some(same) ? chosen.filter(c => !same(c)) : [...chosen.slice(Math.max(0, chosen.length + 1 - room)), [at, index]]; said = ''; draw(false)
      $(`[data-thing="${at},${index}"]`)?.focus({ preventScroll: true })
    }
    const api = { game: null, look, draw: () => draw(false) }; start(); return api
  }
  return { mount }
})()
