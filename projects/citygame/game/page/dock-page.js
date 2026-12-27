// The board over the way into the Dock: which pods are on their way, the ship, and what stands on the floor.
function dockBoard() {
  const s = DOCK.site, M9 = game.matter; if (!s || !M9 || Math.hypot(camera.position.x - s.mid[0], camera.position.z - s.mid[1]) > 40) return; if (!s.board) { const D = s.board = new Display(1280, 480), m = D.mesh(8, 3), [x, z] = toW(s.F, 0, DOCK.z0 + .13); m.position.set(x, 5.8, z); m.rotation.y = s.F.a; scene.add(m); }
  const P9 = podNumbers(), h = mod(clk) / HOUR, ship = h < SHIP.comes ? 'due at ' + SHIP.comes + ':00' : h < SHIP.goes ? 'alongside, leaves at ' + SHIP.goes + ':00' : 'gone, back tomorrow at ' + SHIP.comes + ':00', put = [['New parts', level(M9.dock)], ['Worn parts', level(M9.worn)], ['Blocks of ice', level(M9.ice)]];
  s.board.draw(P9.map(p => p[0] + ':' + (p[1] / 5 | 0)).join() + ship + put.map(p => p[1]), (x, w, H) => {
    x.fillStyle = '#0d1214'; x.fillRect(0, 0, w, H); x.fillStyle = '#ffb35a'; font(x, 700, 52); x.fillText('Arrivals', 40, 68); x.textAlign = 'right'; font(x, 600, 44); x.fillStyle = PAPER; x.fillText(clockText(), w - 40, 66); x.textAlign = 'left'; x.fillStyle = '#39424c'; x.fillRect(40, 88, w - 80, 3); x.fillRect(720, 108, 3, 340);
    P9.forEach(([n, t], i) => { const y = 142 + i * 60; x.fillStyle = PAPER; font(x, 600, 42); x.fillText('Pod ' + (n % 6 + 1), 40, y); x.fillStyle = '#9fb0b6'; font(x, 500, 36); x.fillText(['bars, ice', 'bars'][n & 1], 200, y); x.textAlign = 'right'; x.fillStyle = t < 10 ? '#5fe08a' : '#ffb35a'; font(x, 700, 42); x.fillText(t < 10 ? 'at the hatch' : Math.ceil(t / 5) * 5 + ' s', 690, y); x.textAlign = 'left'; });
    x.fillStyle = PAPER; font(x, 600, 42); x.fillText('Ship', 40, 410); x.fillStyle = '#9fb0b6'; font(x, 500, 36); x.fillText(ship, 200, 410);
    x.fillStyle = '#ffb35a'; font(x, 700, 38); x.fillText('On the floor', 760, 142); put.forEach(([t, v], i) => { const y = 204 + i * 60; x.fillStyle = PAPER; font(x, 500, 40); x.fillText(t, 760, y); x.textAlign = 'right'; font(x, 700, 42); x.fillText(String(v), w - 40, y); x.textAlign = 'left'; });
  });
}
