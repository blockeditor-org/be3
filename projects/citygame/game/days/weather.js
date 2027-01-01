// Weather is made. Lantern and Mast each have their air under a bubble, and the machines that keep it damp and moving run by a public
// timetable: a short rain twice a day for the gardens, mist left over from it in the early morning, a breeze when the washing is out.
// Warren is inside a rock and stays dry. Everything here is a plain function of the hour, so whoever plans a day can look it up.
const WEATHER = PS.map(p => p === GIANT.p ? null : p ? { rain: [[3.75, 4.5], [10.2, 10.85]], mist: [4.4, 8], breeze: [[8, 9.8], [12.5, 16.5]] } : { rain: [[4.5, 5.25], [14, 14.65]], mist: [5.1, 8.6], breeze: [[9.5, 13], [15.5, 18.5]] });
/** How hard it rains, 0 to 1; it begins and ends gently. */
function rainAt(p, t = clk) { const w = WEATHER[p]; if (!w) return 0; const h = mod(t) / HOUR; let k = 0; for (const [a, b] of w.rain) k = Math.max(k, clamp(Math.min(h - a, b - h) / .12, 0, 1)); return k; }
/** Until when it stays dry from t on, leaving time to go in; t itself if it rains then. */
function dryUntil(p, t) { const w = WEATHER[p]; if (!w) return t + DAYS; let z = t + DAYS; for (const [a, b] of w.rain) { const d = mod(t - a * HOUR + 12); if (d < (b - a) * HOUR + 40) return t; z = Math.min(z, t + mod(a * HOUR - t) - 12); } return z; }
/** What share of a mark on the ground made at t0 has gone by t: rain takes it, and in Warren the sweepers at four in the morning. */
function washedOff(p, t0, t = mod(clk)) { const gone = mod(t - t0); let k = 0; for (const [a, b] of WEATHER[p]?.rain || [[4, 4.3]]) { const d = mod(a * HOUR - t0); if (d < gone) k = Math.max(k, clamp((gone - d) / ((b - a) * HOUR * .8), 0, 1)); } return k; }
/** The air of a platform at an hour: how wet the ground is (it dries from the edges of puddles inwards), how hard it rains, mist and breeze, each 0 to 1. */
function airOf(p, t = clk) {
  const w = WEATHER[p]; if (!w) return { wet: 0, rain: 0, mist: 0, wind: 0 }; const h = mod(t) / HOUR, up = (a, b, k) => clamp(Math.min(h - a, b - h) / k, 0, 1); let wet = 0, wind = .14; for (const [a, b] of w.rain) wet = Math.max(wet, h < a ? 0 : h < b ? clamp((h - a - .04) / .2, 0, 1) : clamp(1 - (h - b) / DRIES, 0, 1)); for (const [a, b] of w.breeze) wind = Math.max(wind, .14 + .86 * up(a, b, .5)); return { wet, rain: rainAt(p, t), mist: up(w.mist[0], w.mist[1], .9), wind };
}
/** How many hours the ground takes to dry. */ const DRIES = 1.7;
