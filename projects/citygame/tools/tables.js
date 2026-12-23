// Writes game/busy.js and game/flow.js from a simulated day: how long each lift keeps people waiting at
// each hour, which they plan with, and how many pass each door, which decides where shops open. A day
// depends on the tables of the last run, so run it two or three times after the layout changed:
//   node projects/citygame/checks/world.mjs --game=projects/citygame/game --three=three.cjs projects/citygame/tools/tables.js
census(); buildNet(0); buildNet(1); seatSlots(); economy = () => {}; populate();
// learn the waits: last pass's rides -> table
{const N=48,M=B.map(()=>Array.from({length:N},()=>[]));for(const c of PEOPLE)for(const q of c.segs)if(q.R)for(const a of q.R)for(const r of a)if(!r.foot)M[r.b.id][Math.floor(mod(r.t)/60)%N].push(r.xt-r.t-runTime(r.f1-r.f0)-5);
const O=typeof BUSY!=='undefined'?BUSY:null;const T=M.map((m,i)=>m.map((_,k)=>{const L=[...m[(k+N-1)%N],...m[k],...m[k],...m[k],...m[(k+1)%N]].sort((a,b)=>a-b);let v=L.length?L[(L.length-1)*.72|0]:12;const old=O?(O[i].charCodeAt(k)-35)*1.5:v;v=O?old*.4+v*.6:Math.min(v,40);return String.fromCharCode(35+Math.max(0,Math.min(56,Math.round(v/1.5))))}).join(''));
save('busy.js', '// Usual time lost at each lift, minute by minute of the day (one letter a minute, from "#" = none).\nconst BUSY = '+JSON.stringify(T)+';\n')}
// count passers-by at doors and houses; write flow.js
{const T=new Map();for(const c of PEOPLE)for(const q of c.segs)if(q.a)for(const [p,a,b] of q.tr?[[q.a.pl.p,q.a.n,q.tr.n0.i],[1-q.a.pl.p,q.tr.n1.i,q.b.n]]:[[q.a.pl.p,q.a.n,q.b.n]]){const w=wayOf(p,a,b);if(w)for(const i of w.o)T.set(p*16384+i,(T.get(p*16384+i)||0)+1)}
const near=(p,x,y,z)=>{let m=0;for(const n of NET[p])if(['lane','port','steps','gate'].includes(n.k)&&Math.abs(n.y-y)<.5&&Math.hypot(n.x-x,n.z-z)<6.5)m=Math.max(m,T.get(p*16384+n.i)||0);return m};
const F={f:{},h:[]};for(const b of B)for(let f=b.lo;f<b.hi;f++)if(isNet(b,f)){let v=0;for(const d of openings(b,f)){const [x,z]=toW(b.F,d.x+Math.sin(d.a)*1.5,d.z+Math.cos(d.a)*1.5);v=Math.max(v,near(b.p,x,f*FH,z))}if(v)F.f[b.id*64+f+16]=v}
F.h=HOUSES.map(h=>near(h.p,h.door[0],h.y,h.door[1]));save('flow.js', '// Counted by simulation: people passing each tower door and each house in a day.\nconst FLOW = '+JSON.stringify(F).replace(/"/g,'')+';\n');
}
