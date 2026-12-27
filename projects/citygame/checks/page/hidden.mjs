// What stands behind something else is not sent to the graphics card (game/page/hidden.js), going by depths that a worker finds and that are a picture or two
// old. So pictures drawn with and without it have to be the same, also while walking and turning.
export const draws = [320, 240];
export default async (p, ok, { part = 0 } = {}) => {
    await p.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; paused = false; PACE.given = 9; post.q = 0.6; game.eager = 1; resize(); });
    const sum = { off: 0, left: 0, skipped: 0, saved: 0, none: 0 }, worst = [];
    for (const [i, yaw, move, turn] of [[0, 4.6, 0.03, 0], [6, 0.6, 0.012, 0.02], [7, 0.6, 0, 0], [14, 4.6, 0.03, 0]].filter((v, k) => k % 2 === +part)) {
        const r = await p.evaluate(async ([i, yaw, move, turn]) => {
            const gl = renderer.getContext(), v = benchViews()[i], c = camera, at = (k) => { Object.assign(P, { x: v[1] + Math.cos(yaw) * move * k, y: v[2] + 0.02, z: v[3] - Math.sin(yaw) * move * k, yaw: yaw + turn * k, pitch: v[4], vx: 0, vy: 0, vz: 0 }); c.position.set(P.x, P.y + 1.62, P.z); c.rotation.set(P.pitch, P.yaw, 0); c.updateMatrixWorld(); };
            const H = HIDDEN, ask = hiddenAsk, shot = () => { game.time = 100; post.render(1e-9); const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, a = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a); return a; };
            hiddenAsk = () => {}; H.use = false; for (let k = 0; k < 3; k++) { clk = 13 * HOUR; at(0); frame(1 / 60); } at(0); post.render(9); while (H.busy) await new Promise((r) => setTimeout(r, 10)); H.use = true; H.got = null;
            const t9 = performance.now(); let asked = -1e9; const here = () => H.got && Math.hypot(H.got.x - c.position.x, H.got.z - c.position.z) < 0.1; while (!here() && performance.now() - t9 < 60000) { /* an answer may still be on its way about where the eye was before */ H.got = null; if (performance.now() - asked > 5000) { asked = performance.now(); raised(() => { cull(c); ask(3 * move + 0.02); }); } await new Promise((r) => setTimeout(r, 10)); } const map = H.got; H.got = null; at(3); // the depths as they were seen here, back when the eye has already moved on
            H.at = null; H.use = false; const A = shot(), t0 = game.info.triangles; H.use = true; H.got = map; if (map) map.t = performance.now() + 5000; /* old depths are left alone after a while, and this machine may be slow */ H.left = 0; const B9 = shot(), used = !!map && H.at === map; hiddenAsk = ask;
            let off = 0; for (let k = 0; k < A.length; k += 4) if (Math.max(Math.abs(A[k] - B9[k]), Math.abs(A[k + 1] - B9[k + 1]), Math.abs(A[k + 2] - B9[k + 2])) > 24) off++;
            // a tuft of leaves is drawn in one of two kinds, so a place that has one has to have the other
            let none = 0; for (const m of inView) { const R = m.lies?.runs, G = m.lies?.groups; if (!R) continue; for (let g = 0, q = 0; g < G.length; g += 6) { const kinds = new Set(); for (; q < G[g + 5]; q += 7) kinds.add(R[q + 1]); for (const t of [1, 2]) if (kinds.has(t) !== kinds.has(-t)) none++; } }
            return { name: v[0], off: (off / A.length) * 400, blank: A.every((v, k) => k % 4 === 3 || v === A[k % 4]), left: H.left, used, saved: t0 - game.info.triangles, none };
        }, [i, yaw, move, turn]);
        sum.left += r.left; sum.none += r.none; if (r.blank) sum.blank = true; if (!r.used) sum.skipped++; if (r.off > 0.02) worst.push(`${r.name}: ${r.off.toFixed(3)} % of the picture`); sum.off = Math.max(sum.off, r.off); sum.saved += r.saved;
    }
    ok("there is something in the pictures", !sum.blank);
    ok("the depths were used in every view", !sum.skipped);
    ok("pictures are the same without what is hidden", !worst.length, worst.length ? worst : `at most ${sum.off.toFixed(4)} % differs`);
    ok("a good deal is left out", sum.saved > 1.5e5 /* so 3e5 in both parts together */, `${sum.saved} triangles in two views`);
    ok("every tuft of leaves has a plain kind in the same place", !sum.none, sum.none);
};
