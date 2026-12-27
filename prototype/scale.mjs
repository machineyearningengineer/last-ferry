// Two questions about growth, answered with arithmetic we can run. node scale.mjs
import { createHash } from "node:crypto"
// 1. Two ferries share a million releases and differ by 100. How much do they send to find out which?
// Range-based set reconciliation (Meyer 2023): compare one fingerprint for a whole range, split only where it differs.
const N = +process.argv[2] || 1e6, D = 100, M = (1n << 256n) - 1n, id = n => createHash("sha256").update("release " + n).digest("hex")
const base = Array.from({ length: N }, (_, i) => id(i)), A = [...base, ...Array.from({ length: D / 2 }, (_, i) => id("a" + i))].sort(), B = [...base, ...Array.from({ length: D / 2 }, (_, i) => id("b" + i))].sort()
const sums = L => { const s = [0n]; let t = 0n; for (const x of L) s.push(t = (t + BigInt("0x" + x)) & M); return s }, SA = sums(A), SB = sums(B), where = (L, x) => { let lo = 0, hi = L.length; while (lo < hi) { const m = (lo + hi) >> 1; if (L[m] < x) lo = m + 1; else hi = m } return lo }
const print = (S, a, b) => createHash("sha256").update(((S[b] - S[a]) & M).toString(16) + ":" + (b - a)).digest("hex").slice(0, 32)
let sent = 40, trips = 1, found = new Set, ask = [["", "g"]]
while (ask.length) { const next = []; trips += .5; for (const [lo, hi] of ask) { const a = where(A, lo), b = where(A, hi), c = where(B, lo), d = where(B, hi); if (print(SA, a, b) === print(SB, c, d)) { sent += 1; continue }
  if (b - a <= 16) { sent += 4 + (b - a) * 32; const x = new Set(A.slice(a, b)), y = new Set(B.slice(c, d)); for (const i of x) if (!y.has(i)) found.add(i); for (const i of y) if (!x.has(i)) { found.add(i); sent += 32 } continue }
  for (let k = 0, from = lo; k < 16; k++) { const to = k === 15 ? hi : A[a + Math.floor((b - a) * (k + 1) / 16)]; next.push([from, to]); sent += 8 + 16; from = to } } ask = next }
if (found.size !== D) throw Error("missed some: " + found.size)
console.log(`compare: ${A.length} releases each, ${D} different, found ${found.size}. Sent ${Math.round(sent / 1024)} KB in ${Math.ceil(trips)} round trips. Sending the whole list: ${Math.round(A.length * 32 / 1024)} KB`)
// 2. A popular chapter lands and every ferry wants it. How much does the publisher send?
// Each tick a ferry can send one page and receive one. The publisher sends four. Everyone asks for a page few others have.
function crowd(F, P, share, seed = 7) { const rnd = () => ((seed = seed * 48271 % 2147483647) / 2147483647), has = Array.from({ length: F }, () => new Uint8Array(P)), left = new Int32Array(F).fill(P), many = new Int32Array(P); let src = 0, tick = 0, done = 0
  while (done < F) { tick++; const busy = new Uint8Array(F), got = []; let pub = 4; const order = Array.from({ length: F }, (_, i) => i); for (let i = F - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [order[i], order[j]] = [order[j], order[i]] }
    const said = many.slice()
    for (const f of order) { if (!left[f]) continue; let from = -1, pg = -1
      if (share) for (let t = 0; t < 12 && from < 0; t++) { const o = Math.floor(rnd() * F); if (o === f || busy[o]) continue; let best = 1e9; for (let p = 0; p < P; p++) if (has[o][p] && !has[f][p] && said[p] + rnd() < best) { best = said[p]; pg = p; from = o } }
      if (from >= 0) busy[from] = 1; else if (pub > 0) { let best = 1e9; for (let p = 0; p < P; p++) if (!has[f][p] && said[p] + rnd() < best) { best = said[p]; pg = p } pub--; src++ } else continue
      said[pg]++; got.push([f, pg]) }
    for (const [f, p] of got) { has[f][p] = 1; many[p]++; if (!--left[f]) done++ } }
  return { tick, copies: src / P } }
for (const F of [10, 100, 1000]) { const s = crowd(F, 40, true); console.log(`crowd: ${F} ferries. Publisher sends ${s.copies.toFixed(1)} copies and it takes ${s.tick} turns. Alone: ${F} copies, ${F * 40 / 4} turns`) }
