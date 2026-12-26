// The layer test (game/page/ladder.js) dresses the whole city in other materials. Every layer must show something, without the graphics
// card complaining, none may look like the one before where it adds to the picture, and afterwards everything must be as it was.
export const draws = [320, 240];
export default async (p, ok) => {
    const r = await p.evaluate(async () => {
        document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; started = true; paused = false; clk = 13 * HOUR; PACE.given = 9;
        const wear = () => { const L = []; scene.traverse((o) => { if (o.material) L.push([o, o.material]); }); return L; }, was = { full: SET.full, q: post.q }, broken = [], tell = console.error; console.error = (...a) => broken.push(String(a[0]).slice(0, 300) + String(a[1] || "").slice(0, 300));
        startLadder(); const l = bench.ladder, gl = bench.gl; l.v = l.views.findIndex((v) => v[0] === "Lantern street"); const step = () => { l.t = 0.4584 /* a shopfront with panes and a sign */; frame(1 / 60); };
        for (let k = 0; k < 6; k++) { step(); await new Promise((f) => setTimeout(f, 10)); } const before = wear(), seen = [];
        const look = () => { const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, a = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, a); return a; }; let last = null;
        for (const s of LADDER) { layerOn(s); step(); const a = look(); let lit = 0, differ = 0, clear = 0; for (let i = 0; i < a.length; i += 4) { if (a[i] + a[i + 1] + a[i + 2] > 24) lit++; if (a[i + 3] < 250) clear++; if (last && Math.abs(a[i] - last[i]) + Math.abs(a[i + 1] - last[i + 1]) + Math.abs(a[i + 2] - last[i + 2]) > 3) differ++; } const n = a.length / 4; seen.push({ name: s.name, lit: lit / n, differ: differ / n, clear: clear / n, error: gl.getError() }); last = a; }
        stopBench(); console.error = tell; const wrong = before.filter(([o, m]) => o.material !== m).length; return { seen, broken, wrong, worn: before.length, plain: !!post.plain, full: SET.full === was.full && post.q === was.q };
    });
    ok("every layer can be drawn", !r.broken.length && r.seen.every((s) => !s.error), [r.broken, r.seen.filter((s) => s.error)]);
    for (const s of r.seen) ok(`something shows, and one cannot look through the page: ${s.name}`, s.lit > 0.2 && !s.clear, s);
    for (const s of r.seen.filter((s) => /shapes|light and sun|textures|windows|signs|surfaces|haze/.test(s.name))) ok(`it makes a difference: ${s.name}`, s.differ > 0.002, s);
    ok("afterwards everything is as it was", !r.wrong && !r.plain && r.full, { ...r, seen: 0 });
};
