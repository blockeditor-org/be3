// What can be used in a room: it is something that gets built, it runs and comes to an end, and without current it is dead.
clk = 11 * HOUR; camera = { position: new THREE.Vector3(), aspect: 1.6 }; goodBoxes = goodBalls = { count: 0, cap: 0 };
const names = Object.keys(FIXTURES), unknown = names.filter(k => !NAMED.has(k)); ok("every one of them is something that gets built", !unknown.length, unknown.length ? unknown : names.length);
const g = { index: { array: [] }, attributes: {}, userData: {} }; let name = "", down = 0; globalThis.castRay = (o, d) => d.y < -.9 ? (down++, { t: .3, g, i: 0 }) : { t: 1, g, i: 0 }; globalThis.bodyOf = () => ({ tris: [] }); globalThis.markAt = () => [name, 5];
const pageOf = () => disp.book9 = disp.page9 = { m: { visible: false, position: new THREE.Vector3(), quaternion: { copy() { } } }, draw(t) { said = t; } }; let said = ""; camera.quaternion = 0; pageOf();
const pl = PLACES.find(p => p.b && p.f > 2); live.set(pl.b.id * 64 + pl.f + 16, { pl }); P.in = pl.b; P.y = pl.f * FH; camera.position.set(0, P.y + 1.62, 0); P.x = P.z = 0; P.yaw = 0; const E = [0, P.y + 1.62, 0, 0, 0, -1];
nearRooms = () => [];
const stuck = [], alight = [], mute = []; for (const k of names) { name = "kitchen, " + k; POWER.off.clear(); RUNNING.length = 0; const f = FIXTURES[k], a = fixtureAhead(E); if (a?.do !== "use" || a.name !== k) { stuck.push([k, "cannot be used"]); continue; } said = ""; runFixture(a); { const more = fixtureAhead(E); if (more) { if (!more.on) stuck.push([k, "can be started twice"]); else if (RUNNING.length !== 1) stuck.push([k, "runs twice"]); } else if (RUNNING.length !== 1) stuck.push([k, "did not start"]); } runFixtures(.1); if (f.read && !said && k !== "letterboxes") mute.push(k); for (let t = 0; t < f.len + .2; t += .1) runFixtures(.1); if (RUNNING.length) stuck.push([k, "never ends"]); POWER.off.set(pl, game.time + 75); if (f.power ? fixtureAhead(E)?.do : fixtureAhead(E)?.do !== "use") alight.push(k); }
POWER.off.clear(); ok("a press starts it once and it comes to an end", !stuck.length, stuck.length ? stuck : names.length); ok("what there is to read is shown", !mute.length, mute); ok("without current only what needs none still works", !alight.length, alight); ok("water and kettles stand on what is below them", down > 0, down);
// what opens: it says so, opens, and shuts again; curtains take daylight away from the room they hang in and give it back
{
    const room = 40, o = room * OPENN; openData[o + 3] = 1; openData[o + 7] = 0.8; const things = Object.keys(OPENS).map((k) => ({ x: 0, z: -1.2, y: P.y, yaw: k === "curtains" ? Math.PI : 0, k, room, c: { w: 1.4, h: 1.9, n: 4, p: 0.4, d: 0.4, c: 0, col: 0 } })), wrong = [];
    P.x = P.z = 0; clk = 12 * HOUR; const near = { spots: {}, rooms: [room] }; nearRooms = () => [near];
    for (const m of things) {
        near.spots.movers = [m]; if (m.k === "curtains") m.y = P.y + 1.4; near.drapes = undefined; const aim = OPENS[m.k], y = m.k === "curtains" ? m.y : m.y + aim[1], z = m.z + (m.k === "curtains" ? -1 : 1) * aim[2], d = Math.hypot(z, P.y + 1.62 - y), look = [0, P.y + 1.62, 0, 0, (y - P.y - 1.62) / d, z / d];
        const a = openAhead(look); if (!a || a.opens !== m) { wrong.push([m.k, "cannot be opened"]); continue; }
        const before = isAjar(m); runFixture(a); if (isAjar(m) === before) wrong.push([m.k, "nothing happens"]);
        if (m.k === "curtains") { m.speed = 1; drapes(); if (openData[o + 7] > 0.2) wrong.push([m.k, "keep no light out"]); }
        runFixture(openAhead(look)); if (isAjar(m) !== before) wrong.push([m.k, "does not go back"]); if (m.k === "curtains") { m.speed = 0; drapes(); if (Math.abs(openData[o + 7] - 0.8) > 1e-6) wrong.push([m.k, "the light does not come back"]); }
    }
    ok("wardrobes, fridges and curtains open and shut under the hand", !wrong.length, wrong.length ? wrong : things.length);
}
