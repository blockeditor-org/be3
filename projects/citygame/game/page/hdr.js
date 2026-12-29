// Lamps, the sun and what they glint on, brighter than white, on screens that can. WebGL has no way to say so to the screen, but WebGPU has: the city is
// drawn as ever, with everything up to white in the lower 85 % of each colour and what is beyond it in the rest (beyond), and a second canvas over the first
// spreads that out again for the screen. Up to white the picture stays what it is without. Where any of this is missing, nothing changes.
const HDR = { on: false, why: '', want: false, busy: false }, HDR_UP = .85;
/** v: a colour as a screen without HDR shows it, not bent for how eyes see; c: how bright it really is. Gives what is written into the first canvas. */
const GLSL_HDR = `uniform float uHdr;
vec3 beyond(vec3 v,vec3 c){if(uHdr<.5)return v;float x=max(max(c.r,max(c.g,c.b))-1.5,0.);v*=1.+x/(x+5.);return mix(v*${HDR_UP},${HDR_UP}+${(1 - HDR_UP).toFixed(2)}*(v-1.),step(1.,v));}
`;
const HDR_WGSL = `@group(0) @binding(0) var t: texture_2d<f32>;
@vertex fn v(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1u) * 4. - 1., f32(i >> 1u) * 4. - 1., 0., 1.); }
@fragment fn f(@builtin(position) p: vec4f) -> @location(0) vec4f { let c = textureLoad(t, vec2i(p.xy), 0).rgb; return vec4f(select(c / ${HDR_UP}, 1. + (c - ${HDR_UP}) / ${(1 - HDR_UP).toFixed(2)}, c > vec3f(${HDR_UP})), 1.); }`;
/** A graphics driver that cannot do it can take the first canvas down as well. So it is written down while the first pictures are shown, and whoever finds that note when the
 *  page loads again leaves HDR off, until somebody asks for it in the menu. */
const HDR_KEY = 'lm-hdr', hdrTried = v => { try { if (v === undefined) return localStorage.getItem(HDR_KEY); v ? localStorage.setItem(HDR_KEY, v) : localStorage.removeItem(HDR_KEY); } catch (e) { } };
const hdrFine = () => HDR.on && !!HDR.dev && !renderer.getContext().isContextLost();
addEventListener('pagehide', () => { if (HDR.shown && hdrFine()) hdrTried(''); });
const brightScreen = matchMedia('(dynamic-range: high)');
/** Turns it on or off. What is missing for it stands in HDR.why. */
async function hdrWay(want) {
  const H = HDR; H.want = want; if (!want || !brightScreen.matches) { H.why = want ? 'this screen has none' : ''; hdrOff(); return; } if (H.on || H.busy || H.failed) return; if (hdrTried()) { H.failed = true; H.why = 'the picture failed with it the last time'; hdrNote(); return; } if (H.dev) { H.why = ''; H.on = game.dirty = true; hdrNote(); return; } H.busy = true;
  try {
    if (!navigator.gpu) throw 'this browser has no WebGPU'; const card = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' }); if (!card) throw 'WebGPU has no graphics card'; const dev = H.dev = await card.requestDevice(), cv = $('#h'), x = H.x = cv.getContext('webgpu');
    x.configure({ device: dev, format: 'rgba16float', alphaMode: 'opaque', toneMapping: { mode: 'extended' } }); if (x.getConfiguration?.().toneMapping?.mode !== 'extended') throw 'this browser shows nothing brighter than white';
    const module = dev.createShaderModule({ code: HDR_WGSL }); H.pipe = await dev.createRenderPipelineAsync({ layout: 'auto', vertex: { module, entryPoint: 'v' }, fragment: { module, entryPoint: 'f', targets: [{ format: 'rgba16float' }] }, primitive: { topology: 'triangle-list' } });
    dev.lost.then(() => { H.dev = H.tex = null; hdrOff(); }); H.why = ''; H.on = H.want && brightScreen.matches; game.dirty = true;
  } catch (e) { H.failed = true; H.why = typeof e === 'string' ? e : String(e?.message || e).slice(0, 90); hdrOff(); }
  H.busy = false; hdrNote();
}
function hdrOff() { const H = HDR; if (H.on) game.dirty = true; H.on = false; $('#h').hidden = true; hdrNote(); }
/** Somebody ticked the box: then it is tried again, whatever happened the last time. */
function hdrAgain() { if (!hdrTried()) return; hdrTried(''); HDR.failed = HDR.shown = false; }
/** Before a picture is drawn: how its colours are to be written. */
const hdrReady = () => { U.uHdr.value = HDR.on ? 1 : 0; };
/** After it: over to the screen, within the same turn of the page, as the first canvas may be empty in the next. */
function hdrShow() {
  const H = HDR; if (!H.on || !H.dev) return; const from = renderer.domElement, w = from.width, h = from.height, cv = $('#h');
  try {
    if (!H.tex || H.tex.width !== w || H.tex.height !== h) { H.tex?.destroy(); cv.width = w; cv.height = h; H.tex = H.dev.createTexture({ size: [w, h], format: 'rgba8unorm', usage: 2 | 4 | 16 /* written to, read, drawn into */ }); H.bind = H.dev.createBindGroup({ layout: H.pipe.getBindGroupLayout(0), entries: [{ binding: 0, resource: H.tex.createView() }] }); }
    H.dev.queue.copyExternalImageToTexture({ source: from }, { texture: H.tex }, [w, h]); const e = H.dev.createCommandEncoder(), p = e.beginRenderPass({ colorAttachments: [{ view: H.x.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 1] }] });
    p.setPipeline(H.pipe); p.setBindGroup(0, H.bind); p.draw(3); p.end(); H.dev.queue.submit([e.finish()]); if (cv.hidden) { cv.hidden = false; if (!H.shown) { H.shown = true; hdrTried('trying'); setTimeout(() => { if (hdrFine()) hdrTried(''); }, 6000); } }
  } catch (e) { H.failed = true; H.why = String(e?.message || e).slice(0, 90); hdrOff(); }
}
const hdrText = () => HDR.on ? 'on' : SET.hdr ? 'not possible: ' + (HDR.why || 'still starting') : 'off, ' + (brightScreen.matches ? 'the screen could' : 'the screen has none');
function hdrNote() { const no = !HDR.on && !!HDR.why; $('#phdr').disabled = no && !hdrTried(); $('#hnote').hidden = !no; $('#hnote').textContent = no ? 'No HDR: ' + HDR.why + '.' : ''; }
brightScreen.addEventListener?.('change', () => hdrWay(SET.hdr)); // the window went to another screen
