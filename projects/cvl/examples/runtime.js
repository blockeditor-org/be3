let player = 0; const fs = process.getBuiltinModule('fs'), automatic = process.argv[2]; let seed = Number(automatic) || Date.now() % 1e6;
function random(n) { seed = (seed * 48271) % 2147483647; return seed % n; }
function roll() { const n = random(6) + 1; console.log('  Player ' + (player + 1) + ' rolls ' + n); return n; }
function state(value) { return { get: () => value, set: x => { value = x; } }; }
function perPlayer(value) { const all = [value, value]; return { get: () => all[player], set: x => { all[player] = x; console.log('  Player ' + (player + 1) + ' has ' + x); } }; }
function passTurn() { player = 1 - player; }
function win() { console.log('Player ' + (player + 1) + ' wins'); process.exit(0); }
function choose(a, b) {
  if (automatic) return random(5) > 0;
  process.stdout.write('Player ' + (player + 1) + ': 1 to ' + a + ', 2 to ' + b + ': ');
  const buffer = Buffer.alloc(100); return buffer.toString('utf8', 0, fs.readSync(0, buffer)).trim() !== '2';
}
