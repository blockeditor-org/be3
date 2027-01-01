// What the weather draws: the picture from above knows roofs from open sky, the ground darkens in the rain only where it falls, and dries.
export const draws = [480, 270];
export default async (p, ok, { part = 0 } = {}) => {
  await p.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; started = true; paused = false; PACE.given = 9; stepPlayer = () => {}; for (let i = 0; i < 40; i++) topsHome(); });
  const sky = await p.evaluate(() => { const o = { open: 0, all: 0, dry: 0, wet: [], soaked: [] }; for (const q of PLACES) if (q.out && !q.under && WEATHER[q.p]) for (const s of q.slots) if (s.i % 3 === 0 && s.y > -1) { const free = topOver(s.x, s.z) < s.y + 1.2; o.all++; o.open += free; if ([-0.5, 0, 0.5].every((a) => [-0.5, 0, 0.5].every((b) => !openSky(s.x + a, s.y, s.z + b)))) { o.dry++; if (free) o.wet.push([s.x, s.y, s.z].map((v) => +v.toFixed(1))); } } for (const c of PEOPLE) for (const q of c.segs) if (q.deed === "shelter") { o.waiting = (o.waiting || 0) + 1; if (topOver(q.s.x, q.s.z) < q.s.y + 1.2) o.soaked.push([q.s.x, q.s.y, q.s.z].map((v) => +v.toFixed(1))); } return o; });
  ok("the picture from above tells squares from what lies under a roof", sky.open > sky.all * 0.4 && sky.dry > 100 && sky.wet.length < sky.dry * 0.06, `${sky.open} of ${sky.all} places open, ${sky.wet.length} of ${sky.dry} covered ones wet ${JSON.stringify(sky.wet.slice(0, 5))}`);
  ok("whoever waits for the rain to end stands dry", sky.waiting > 5 && sky.soaked.length <= sky.waiting * 0.1, `${sky.soaked.length} of ${sky.waiting} ${JSON.stringify(sky.soaked.slice(0, 5))}`);
  for (const full of [+part === 1]) { // plain and full drawing apart
    const lum = await p.evaluate((full) => {
      for (const k of PICTURE) SET[k] = full || k === "lamps"; applySettings();
      const spots = [], out = [0, 0, 0], air = airOf, draw = renderer.render, gl = renderer.getContext(), px = new Uint8Array(64 * 64 * 4), none = () => {};
      const stand = (s) => { Object.assign(P, { x: s.x, y: s.y, z: s.z, yaw: 0, pitch: -1.2, vx: 0, vy: 0, vz: 0, in: null }); clk = 13 * HOUR; camera.position.set(P.x, P.y + 1.62, P.z); camera.rotation.set(-1.2, 0, 0); frame(1 / 60); };
      const flat = (s) => { for (let a = -2; a <= 2; a++) for (let b = -2; b <= 2; b++) if (Math.abs(topOver(s.x + a, s.z + b) - s.y) >= 0.3) return false; return true; };
      // how much stone darkens depends on what it mirrors, so three places, with nobody there who would put up an umbrella
      for (const q of PLACES) if (q.out && !q.under && q.p === 0) for (const s of q.slots) {
        if (spots.length > 2 || !flat(s) || spots.some((o) => Math.hypot(o.x - s.x, o.z - s.z) < 15)) continue;
        renderer.render = none; for (let i = 0; i < 3; i++) stand(s); renderer.render = draw;
        const N = crowdNow.seen; let free = true; for (let i = 0; i < N.length; i += 4) if (Math.hypot(N[i + 1] - s.x, N[i + 3] - s.z) < 4 && Math.abs(N[i + 2] - s.y) < 3) free = false;
        if (free) spots.push(s);
      }
      for (const s of spots) [13.6, 14.5, 17.5].forEach((h, k) => { // at the same hour, with the air of another one, so that nothing else is different
        airOf = (p) => air(p, h * HOUR); for (let i = 0; i < 24; i++) { renderer.render = i < 21 ? none : draw; /* the last few are enough */ stand(s); }
        game.time = 100; post.render(1e-9); gl.readPixels((gl.drawingBufferWidth - 64) >> 1, (gl.drawingBufferHeight * 0.45) | 0, 64, 64, gl.RGBA, gl.UNSIGNED_BYTE, px);
        for (let i = 0; i < px.length; i += 4) out[k] += (px[i] + px[i + 1] + px[i + 2]) / (64 * 64 * 3 * spots.length);
      });
      airOf = air; return { found: spots.length === 3, out: out.map((v) => +v.toFixed(1)), err: gl.getError(), drops: AIR9.mesh.geometry.instanceCount ?? 0 };
    }, full);
    ok(`rain darkens open ground, and it dries again, ${full ? "full" : "plain"}`, lum.found && lum.out[1] < lum.out[0] * 0.9 && lum.out[2] > lum.out[1] * 1.05 && !lum.err, lum);
  }
};
