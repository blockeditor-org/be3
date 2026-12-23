// The whole city, planned and built in order. It hands over at each step so that the page can show how far it is: a number is
// the share done, a word the part that just ended.
/** `add(geometry, material, loose)` puts a piece where it is drawn and gives back its mesh. Pieces that hide and show again are loose. */
function* raise(add) {
  plan(); planBridges(); planHouses(); for (const p of PS) planNav(p); planUpHouses(); planUpNav(); planPylons(); planPass(); planCover(); planDistricts(); yield 'planning';
  S = signSink(); C = []; SP = [OUT]; WAIT = []; const GM = new Mesher(60000), DM = new Mesher(60000); game.detail = []; const far = (m, x, z) => (game.detail.push([m, x, z]), m), put = (m, o) => { m.position.set(o.x, 0, o.z); m.rotation.y = o.a; m.updateMatrix(); return m; };
  for (let i = 0; i < B.length; i++) { const b = B[i]; G = GM.reset(); GLASS = new Mesher(6000); DETAIL = DM.reset(); shell(b); b.mesh = put(add(GM.geo()), b); far(put(add(DM.geo()), b), b.x, b.z); const gg = GLASS.geo(); b.glassFar = put(add(gg, 'glassFar', true), b); b.glass = put(add(gg, 'glass', true), b); b.glass.visible = false; if (i % 4 === 3) yield i / B.length * .8; }
  for (const p of PS) { G = GM.reset(); DETAIL = DM.reset(); deck(p); far(add(DM.geo()), PLAT[p].cx, 0); at(stopX(p) - 50 * PLAT[p].s, 0, 0, 0, () => station(p)); R = 0; landmarks(p); add(GM.geo()); yield .8; }
  for (const u of UPS) { G = GM.reset(); DETAIL = DM.reset(); upperDeck(u); far(add(DM.geo()), PLAT[u.p].cx, 0); add(GM.geo()); if (u.id % 6 === 5) yield .81; }
  for (let i = 0; i < HOUSES.length; i++) { const h = HOUSES[i]; G = GM.reset(); GLASS = new Mesher(200); buildHouse(h, DM.reset()); far(put(add(GM.geo()), h), h.x, h.z); h.mesh = put(add(DM.geo(), 'main', true), h); h.mesh.visible = false; const gg = GLASS.geo(); far(put(add(gg, 'glassFar', true), h), h.x, h.z); h.glass = put(add(gg, 'glass', true), h); h.live.mesh = h.mesh; if (i % 25 === 24) yield .82; }
  G = GM.reset(); track(); add(GM.geo()); for (const p of PS) { G = GM.reset(); const bg = bridges(p); far(add(GM.geo()), PLAT[p].cx, 0); for (const m of ['glassFar', 'glass']) add(bg, m, true); } yield 'walls';
  for (const p of PS) { G = GM.reset(); GLASS = new Mesher(6000); finishOutside(p, G, (x, z) => far(add(DM.geo()), x, z)); far(add(GM.geo()), PLAT[p].cx, 0); const bg = GLASS.geo(); GLASS = null; for (const m of ['glassFar', 'glass']) add(bg, m, true); yield .83; } WAIT = null; addStatic(C); for (const c of C) STAT.push(c); C = []; yield 'buildings'; yield .84; UNDER.forEach(keepFree);
  for (const p of PS) for (const u of [null, ...UPS.filter(u => u.p === p)]) { DETAIL = DM.reset(); fitOut(p, u); far(add(DM.geo()), PLAT[p].cx, 0); yield .85; }
  for (const p of PS) { crowd(p); DETAIL = DM.reset(); signposts(p, GRIDS.find(g => g.p === p && !g.u)); far(add(DM.geo()), PLAT[p].cx, 0); } addStatic(C); C = []; yield 'streets'; for (const d of UNDER) { buildUnder(d, add); yield .86; } SP = null; game.TR = trainGeo();
}
