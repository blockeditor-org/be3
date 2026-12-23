The city game ("Lantern and Mast")

A first-person game about three small, very vertical platforms in orbit, joined by a train, where buildings have full interiors and the residents live planned days. It is a claude.ai artifact made of plain scripts. The target `//projects/citygame:game` is what the page serves: the scripts as they are, and two generated tables.

Layout:
- `game/`: the scripts, one directory a layer. A layer uses only itself and those before it, except for the page's names that checks/world.mjs stands in for. They share one global scope, so every top-level name is unique across files; game/page/index.html has the order they load in, and checks/world.mjs the same for Node.
  - `city/`: planning and building. `raise()` in game/city/raise.js is the order it happens in.
  - `days/`: who lives here and what everybody does when, lifts and money included.
  - `life/`: how people move, what they carry, which doors open.
  - `player/`: the player's body, and what goes on around it. Nothing here draws or listens to a key.
  - `page/`: drawing, light, displays, input, sound, menu.
- `checks/`: what `./scripts/verify` runs. projects/citygame/checks.json lists each check, its file and its arguments; a check with parts is one entry a part. A check's directory is the layer it needs: `page/` checks run the game in Chromium with nothing drawn (checks/page.mjs), all others in Node (checks/world.mjs), which is faster and takes a third of the memory. Use Chromium only for what is on the page. Each reports with `ok(what, passed, seen)`; `H` in checks/walking.js moves the player.
- `tools/`: what makes tables/busy.js (how long lifts keep people waiting) and tables/flow.js (how many pass each door) by simulating three days. They are built, never checked in.
  projects/citygame/tools/look.mjs is separate: it takes pictures of any place at any hour, to see what a change looks like. Without `--light` it skips tracing the light, and whatever is outdoors in the shade comes out black; with it, a run takes a few minutes.

A change reruns only what its layer reaches: `page/` two checks, `player/` those of the player, `life/` also those of the residents; only `city/` and `days/` simulate the days again, which takes most of a minute. Put new code in the last layer that can hold it.

Commands (with `BE3_BUILD_SERVER=local` they run on this machine, which is quick enough here):
- `./scripts/buck build //projects/citygame:game --out DIR`: the game as it is served, to update the artifact from or to open in a browser.
- `./scripts/buck build //projects/citygame:checks`: every check that a change reaches; `'//projects/citygame:NAME[run]'` is one, by its name in projects/citygame/checks.json. `./scripts/buck test` runs them again even if nothing changed. When running checks/world.mjs by hand, first build the game again for its tables: they decide where street furniture stands, so a check can pass with old tables and fail with new ones.

People: game/life/looks.js decides what somebody looks like (body, face, hair, clothes, what they put on for work) and writes it into a texture, twelve colours and twelve numbers a look, two looks a person: off duty and on. game/player/bodies.js holds one mesh with every part anybody can wear, in three grades of detail (`CROWD`); the vertex shader (the `NPC` parts of game/page/shaders.js) shapes it and folds away what a look does not have. A new hat or garment is a name in `HEADS` or `WEAR`, its shape in `bodyGeo`, and a use in `outfit`. game/life/gestures.js works out twenty joint angles a person a frame from what they are doing; every person has a `manner` of their own. To see people from near, stop the clock with tools/look.mjs and look at `crowdNow.seen`.

The city is the same for everybody: planning uses only its own seeded `rng`, never `Math.random`. A change that should not alter the city must leave every tower, door and post where it was, and a change that does shifts everything planned after it.

Buildings (game/city/layout.js): a tower is one lift core and a rectangle round it for every floor (`ext`), off-centre if need be. A larger building is a group of towers, its blocks (`cluster`), on one grid of window bays: they stand wall to wall, share a name, and have a door wherever the corridor of one block ends at the corridor of the next (`joinBlocks`). `courtyard`, `row` (bases with alleys between, one body above), `climb` (two houses with a stair street between, `CLIMBS`) and `stilts` are the plans so far. `cluster` looks for room near the place it is given, and says so on the console if there is none. A floor in a building's `shops` is an indoor street: its corridor is public, lined with small shops, and its only outside doors are at the ends of the corridor. Whatever hangs out more than two bays needs pillars.

Above the street no level reaches every building: `staysOut` keeps some off each level, and `NETMAX` keeps the bridges from tying up too many together. A few buildings have no street door at all (`shutStreets`: `sealed`, `entry`), and a board on their wall says where to go up.

Warren (game/city/giant.js) is one building the size of a platform, between the other two on the line. Its blocks are towers on one bay grid and in one group, so everything that works on towers works on them; what is its own is where they stand (`giantRow`), the streets, which are whole floors with holes for the nave and the courts (`giantStreets`), and the hull and lid that close what the blocks leave open. The trains run through its station (`through`), so nothing may stand near the line between 9 m and 16 m up (`onLine`).

The platforms are a list (`PLAT`, `PS`), and the line calls at them in order of `cx` (`LINE`, `CALLS`). What differs from one to the next belongs in `PLAT` or in a table with an entry a platform.

The width code: a public way is at least 1.5 m wide and 2.3 m high, may pinch to 0.9 m for up to a metre, and has a lift or a level way round any stairs. checks/city/widths.js measures the widths and heights.

Public places with a shape of their own (game/city/sites.js): `SITES` has one entry each, and each has a file for itself, such as game/city/market.js. An entry says what ground it takes, which keeps houses, piers, stairs and street furniture off it, where its gates are, how people walk through it and how it is built. An open lane gives `trails` that the street's own network follows; a place with floors above one another or rooms gives `nodes` and `ways` instead, `air` for rooms (carved out of the ground where they lie in it), and `hoists` for lifts, which stop wherever the entry says. Its address, the signposts to it, its place on the maps and what residents say about it follow from that. checks/life/sites.js checks that people come and that every gate leads to every other, checks/player/sites.js walks every way, steps out of every gate and rides the lifts.

Below the deck (game/city/under.js): `UNDER` has one entry a platform that has a service level: its rooms, stairs, lifts, airlocks, handrail and the ways people walk, in coordinates of its own (`underW`, `underL`). game/city/under-build.js carves the rooms out of the deck and dresses them, with its own `rng`, so nothing above moves. game/days/under-days.js gives it crews and keeps the air's accounts (`airDay`), game/player/spacewalk.js has the lifts, airlocks and the walk along the rail outside, where the player's place is a distance along the rail and so can't be lost. game/page/under-page.js draws either the city or what is below it, whichever can be seen.

Design principles:
- Do not edit this list.
- Interfaces are diegetic where they can be.
- The economy is a sealed loop: nothing is made from nowhere or lost.
- What is built makes sense as a place: it is held up, can be reached, and has a reason to be there. Space is scarce, but not all of it is in use: some homes and shops stand empty, as in a real city.
- Residents are real: whoever is seen has a life in the city that explains why they are there.
