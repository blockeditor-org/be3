// On a phone the other platforms hang there as pictures (game/page/afar.js). They must look as if they were drawn: hardly a point
// may differ beyond what comes of being painted at another size, and nothing of them may be drawn twice.
export const draws = [320, 240];
export default async (p, ok) => {
    const phone = await p.evaluate(() => ({ TOUCH, fine: FINE9, fit: FIT9.on, afar: AFAR.on, least: FIT9.least }));
    ok("what is to spare a phone is on without anybody's help", phone.TOUCH && phone.fit && phone.afar && phone.fine >= phone.least, phone);
    await p.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; paused = false; clk = 13 * HOUR; PACE.given = 9; FINE9 = 1.2; FIT9.on = false; stepPlayer = () => {}; plainEye = () => {}; U.uDay.value = dayT = 1; /* neither may the eye get used to the light between two pictures that are compared, nor the day still be breaking */ });
    for (const [name, yaw] of [["Lantern from above", 5.13], ["Mast from above", 1.27]]) {
        const r = await p.evaluate(async ([name, yaw]) => {
            const v = benchViews().find((q) => q[0] === name), gl = renderer.getContext(), draw = renderer.render, run = async (n, done = () => false) => { renderer.render = function (s, c) { if (s === AFAR.scene) draw.call(this, s, c); }; /* until it is looked at only the platforms are painted */ for (let k = 0; k < n && !done(); k++) { camera.position.set(v[1], v[2] + 1.64, v[3]); camera.rotation.set(v[4], yaw, 0); frame(1 / 60); await new Promise((r) => setTimeout(r, 8)); } renderer.render = draw; }, count = () => { orderBatches(true); orderStep(); orderSend(); return PIECES.tris; };
            Object.assign(P, { x: v[1], y: v[2], z: v[3], yaw, pitch: v[4] });
            // in blocks of four by four points, since the edges of things fall a little differently
            const look = () => { const t = game.time; game.time = 100; camera.position.set(v[1], v[2] + 1.64, v[3]); camera.rotation.set(v[4], yaw, 0); post.render(1e-9); game.time = t; const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, a = new Uint8Array(w * h * 4), W = w >> 2, H = h >> 2, o = new Float32Array(W * H * 3); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a); for (let y = 0; y < H * 4; y++) for (let x = 0; x < W * 4; x++) for (let c = 0; c < 3; c++) o[((y >> 2) * W + (x >> 2)) * 3 + c] += a[(y * w + x) * 4 + c] / 16; return o; };
            AFAR.on = false; await run(12); AFAR.on = true; await run(4000, () => AFAR.want && AFAR.shown === AFAR.want && !AFAR.next); await run(4); const B = look();
            const less = count(); AFAR.on = false; const tris = count(), A = look() /* all of it drawn, at the same moment, so that nobody has walked on */; AFAR.on = true; count(); const shown = AFAR.shown, want = AFAR.want, step = afarStep; afarStep = () => AFAR.quads.forEach((m) => { m.visible = false; }); const C = look(); afarStep = step; // and without them, to know that the comparison would notice
            const differ = (A, B) => { let off = 0, sum = 0; for (let i = 0; i < A.length; i += 3) { const d = Math.abs(A[i] - B[i]) + Math.abs(A[i + 1] - B[i + 1]) + Math.abs(A[i + 2] - B[i + 2]); sum += d; if (d > 90) off++; } return [off / (A.length / 3), sum / A.length]; };
            return { shown, want, off: differ(A, B), gone: differ(A, C), tris, less };
        }, [name, yaw]);
        ok(`${name}: the other platforms hang there as pictures`, r.shown > 0 && r.shown === r.want, r); ok(`${name}: they look as if they were drawn`, r.off[0] < r.gone[0] * 0.33 && r.gone[0] > 0.01, `${(r.off[0] * 100).toFixed(2)} % differs, ${(r.gone[0] * 100).toFixed(2)} % without them; by ${r.off[1].toFixed(2)} and ${r.gone[1].toFixed(2)} on average`); ok(`${name}: and are not drawn as well`, r.less < r.tris * 0.85, `${r.tris} triangles, ${r.less} with pictures`);
    }
};
