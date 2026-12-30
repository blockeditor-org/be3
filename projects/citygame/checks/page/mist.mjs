// The mist lies over everything alike. It is made so thick that nothing further off than a few steps can be told from it; whatever still can be
// (the sky, a window that turns from glass into a lit pane, a sign) is drawn without it, and would stand out in the thin mist of the morning too.
export const draws = [320, 200];
export default async (p, ok, { part = 0 } = {}) => {
  const r = await p.evaluate(async (full) => {
    document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; started = true; paused = false; PACE.given = 9; stepPlayer = () => {};
    for (const k of PICTURE) SET[k] = k === "lamps" || (full && k !== "haze"); applySettings();
    const gl = renderer.getContext(), w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, px = new Uint8Array(w * h * 4), draw = renderer.render, V = benchViews(), out = [];
    const rim = PLACES.filter((q) => q.type === "farm" && q.out && q.slots.length)[0].slots[0], sky = PLACES.filter((q) => q.type === "out" && q.p === 0 && q.slots.length)[0].slots, open = sky[(sky.length * 0.6) | 0], at = (n) => { const v = V.find((q) => q[0] === n); return { x: v[1], y: v[2] + 0.02, z: v[3], yaw: 1.44 }; };
    for (const [name, s, yaw, pitch] of [["Lantern street", at("Lantern street"), 1.44, 0], ["glasshouse over the rim", rim, 3.6, 0], ["Mast street, up to the sky", at("Mast street"), -1.7, 0.35], ["open sky", open, open.yaw ?? 0, 0.1]]) {
      const shot = (thick) => { // from one picture to the next only the mist is different
        U.uAny.value.y = thick; U.uAir.value.forEach((a, i) => { a.z = i === GIANT.p ? 0 : thick; }); AIR9.veil.visible = thick > 0; AIR9.mesh.visible = false; post.render(1e-9); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px); return px.slice();
      };
      for (let i = 0; i < 14; i++) { renderer.render = i < 13 ? () => {} : draw; clk = 6.6 * HOUR; Object.assign(P, { x: s.x, y: s.y, z: s.z, yaw, pitch, vx: 0, vy: 0, vz: 0, in: null, house: null }); camera.position.set(P.x, P.y + 1.62, P.z); camera.rotation.set(pitch, yaw, 0); frame(i < 11 ? 0.1 : 1 / 60); }
      game.time = 100; const clear = shot(0), thick = shot(400), seen = (a) => { let n = 0; for (let y = 1; y < h; y++) for (let x = 1; x < w; x++) { const i = (y * w + x) * 4, d = (j) => Math.abs(a[i] - a[j]) + Math.abs(a[i + 1] - a[j + 1]) + Math.abs(a[i + 2] - a[j + 2]); if (Math.max(d(i - 4), d(i - w * 4)) > 40) n++; } return n; };
      const mid = [0, 1, 2].map((c) => { const L = []; for (let i = c; i < thick.length; i += 4) L.push(thick[i]); return L.sort((a, b) => a - b)[L.length >> 1]; }); let dark = 0; for (let i = 0; i < thick.length; i += 4) dark += mid[0] + mid[1] + mid[2] - thick[i] - thick[i + 1] - thick[i + 2] > 150; dark /= w * h;
      out.push({ name, clear: seen(clear), thick: seen(thick), dark: +dark.toFixed(3), mid, err: gl.getError() });
    }
    return out;
  }, +part === 1);
  const long = await p.evaluate(() => { const head = PLAIN_FS.slice(0, PLAIN_FS.indexOf("vec3 paint9(")); return head.lastIndexOf("precision highp float") > head.lastIndexOf("precision mediump float"); });
  ok("colours of 24 bits are unpacked in long numbers: in a phone's short ones they are infinite, and no mist covers that", long);
  for (const v of r) ok(`${v.name}: nothing shows through thick mist, ${+part === 1 ? "full" : "plain"}`, v.clear > 100 && v.thick < v.clear * 0.16 && v.dark < 0.2 && v.mid[2] > 90 && !v.err, v);
};
