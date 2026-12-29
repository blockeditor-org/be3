// HDR: where the screen and the browser can, lights leave the page brighter than white, all else stays as it is without, and it can be switched off.
export const draws = [320, 180];
export const flags = ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--enable-features=Vulkan", "--disable-gpu-watchdog"];
export default async (p, ok, { part = 0 } = {}) => {
  const none = await p.evaluate(() => { window.requestAnimationFrame = () => 0; return { on: HDR.on, why: HDR.why, box: document.querySelector("#phdr").disabled, shown: !document.querySelector("#h").hidden }; });
  ok("a screen without it gets none, and the menu says why", !none.on && !!none.why && none.box && !none.shown, none);
  await p.evaluate(() => { document.querySelector("#go").click(); started = true; paused = false; PACE.given = 9; stepPlayer = () => {}; Object.defineProperty(brightScreen, "matches", { value: true, configurable: true }); });
  const on = await p.evaluate(async () => { SET.hdr = true; await hdrWay(true); return { on: HDR.on, why: HDR.why }; });
  if (!on.on && /WebGPU/.test(on.why)) return ok("this browser has no WebGPU to try the rest with", true, on.why);
  ok("a screen with it gets it", on.on, on);
  for (const full of [+part === 1]) { // plain and full drawing apart
    const o = await p.evaluate(async (full) => {
      for (const k of PICTURE) SET[k] = full || k === "lamps" || k === "hdr"; applySettings();
      const s = PLACES.find((q) => q.type === "cafe").slots[0], draw = renderer.render, d = HDR.dev;
      // a WebGPU canvas that is really shown ends Chromium's software graphics, so what would go to the screen goes to a texture beside it
      const shown = d.createTexture({ size: [renderer.domElement.width, renderer.domElement.height], format: "rgba16float", usage: 16 | 1 }); HDR.x = { getCurrentTexture: () => shown }; Object.defineProperty(document.querySelector("#h"), "hidden", { value: false, writable: true, configurable: true });
      const stand = (n) => { for (let i = 0; i < n; i++) { renderer.render = i < n - 2 ? () => {} : draw; clk = 21 * HOUR; Object.assign(P, { x: s.x, y: s.y, z: s.z, yaw: 0, pitch: 0.5, vx: 0, vy: 0, vz: 0, in: null }); camera.position.set(P.x, P.y + 1.6, P.z); camera.rotation.set(0.5, 0, 0); frame(1 / 60); } };
      stand(14); const eye = plainEye; const w = renderer.domElement.width, h = renderer.domElement.height;
      // the same picture twice, with the eye standing still in between
      const still = () => { game.time = 100; }; plainEye = () => {}; const gl = renderer.getContext();
      const low = () => { still(); HDR.on = false; post.render(1e-9); const a = new Uint8Array(w * h * 4); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a); HDR.on = true; return a; };
      const A = low(); still(); post.render(1e-9);
      const row = Math.ceil(w * 8 / 256) * 256, b = d.createBuffer({ size: row * h, usage: 1 | 8 }), e = d.createCommandEncoder(); e.copyTextureToBuffer({ texture: shown }, { buffer: b, bytesPerRow: row }, [w, h]); d.queue.submit([e.finish()]); await b.mapAsync(1); plainEye = eye;
      const H = new Uint16Array(b.getMappedRange()), half = (v) => { const e = (v >> 10) & 31, m = v & 1023; return (v >> 15 ? -1 : 1) * (e ? 2 ** (e - 15) * (1 + m / 1024) : m * 2 ** -24); };
      let most = 0, over = 0, same = 0, n = 0, worst = 0; for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { let bright = 0, off = 0; for (let k = 0; k < 3; k++) { const v = half(H[(y * row) / 2 + x * 4 + k]), a = A[((h - 1 - y) * w + x) * 4 + k] / 255; bright = Math.max(bright, v); off = Math.max(off, Math.abs(v - a)); } most = Math.max(most, bright); if (bright > 1.02) over++; else if (bright < 0.8) { n++; if (off < 0.03) same++; else worst = Math.max(worst, off); } }
      return { most: +most.toFixed(2), over: +(over / w / h).toFixed(4), same: +(same / n).toFixed(4), worst: +worst.toFixed(2), shown: !document.querySelector("#h").hidden, on: HDR.on, why: HDR.why, err: gl.getError() };
    }, full);
    ok(`lights are brighter than white, ${full ? "full" : "plain"}`, o.on && o.shown && o.most > 1.2 && o.most <= 2.01 && o.over > 0 && !o.err, o);
    ok(`and all else is as bright as without, ${full ? "full" : "plain"}`, o.same > 0.97, o);
  }
  const again = await p.evaluate(async () => { const box = document.querySelector("#phdr"), out = []; hdrTried("trying"); HDR.on = false; await hdrWay(true); out.push(HDR.on, HDR.why, box.disabled); hdrAgain(); await hdrWay(true); out.push(HDR.on); return out; });
  ok("if it took the picture down it stays off, until it is asked for", !again[0] && !!again[1] && !again[2] && again[3], again);
  const off = await p.evaluate(() => { const e = document.querySelector("#phdr"); e.checked = false; e.onchange({ target: e }); return { on: HDR.on, shown: !document.querySelector("#h").hidden, set: SET.hdr }; });
  ok("it can be switched off", !off.on && !off.shown && !off.set, off);
};
