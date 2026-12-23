The city game ("Lantern and Mast")

A first-person game about two small, very vertical platforms in orbit, joined by a train, where buildings have full interiors and the residents live planned days. It is a claude.ai artifact: `game/` is exactly what the page serves, plain scripts with no build step.

Layout:
- `game/`: index.html and its scripts, which share one global scope, so every top-level name is unique across files. `boot()` in game/game.js is the order the city is built in; index.html's is the order the scripts load in.
- `checks/`: what `./scripts/verify` runs. projects/citygame/checks.json lists each check, its file and its arguments; a check with parts is one entry a part. `world/` checks run in Node against the planned city and its day (checks/world.mjs); `page/` checks run the game in Chromium with nothing drawn (checks/page.mjs). Each reports with `ok(what, passed, seen)`.
- `tools/tables.js`: writes game/busy.js and game/flow.js, which a simulated day makes and the next one reads. Run it after a change to the layout.

Commands:
- `./scripts/buck build '//projects/citygame:NAME[run]'`: one check on the build server, by its name in projects/citygame/checks.json. `./scripts/verify` runs them all.
- `node projects/citygame/checks/run.mjs [WORD...] [--quick] --three=DIR`: the same checks on this machine, for when no build server is reachable. Playwright comes from NODE_PATH.

The city is the same for everybody: planning uses only its own seeded `rng`, never `Math.random`. A change that should not alter the city must leave every tower, door and post where it was, and a change that does shifts everything planned after it.

Buildings (game/layout.js): a tower is one lift core and a rectangle round it for every floor (`ext`), off-centre if need be. A larger building is a group of towers, its blocks (`cluster`), on one grid of window bays: they stand wall to wall, share a name, and have a door wherever the corridor of one block ends at the corridor of the next (`joinBlocks`). `courtyard`, `across` and `stilts` are the plans so far. Whatever hangs out more than two bays needs pillars.

The width code: a public way is at least 1.5 m wide and 2.3 m high, may pinch to 0.9 m for up to a metre, and has a lift or a level way round any stairs. checks/world/widths.js measures the widths and heights.

Design principles:
- Do not edit this list.
- Interfaces are diegetic where they can be.
- The economy is a sealed loop: nothing is made from nowhere or lost.
- What is built makes sense as a place: it is held up, can be reached, and has a reason to be there. Space is scarce, but not all of it is in use: some homes and shops stand empty, as in a real city.
- Residents are real: whoever is seen has a life in the city that explains why they are there.
