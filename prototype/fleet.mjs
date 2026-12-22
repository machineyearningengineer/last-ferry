// A turn-by-turn model of sharing one chapter. Each turn a ferry can send one page and receive one. So can the publisher.
//   alone   everyone waits for the publisher
//   whole   a ferry helps only once it has every page
//   parts   a ferry passes on each page as soon as it has checked it, rarest page first
export function fleet(mode, F = 16, P = 12, seed = 5) {
  const rnd = () => (seed = seed * 48271 % 2147483647) / 2147483647, mix = a => { for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [a[i], a[j]] = [a[j], a[i]] } return a }
  const has = Array.from({ length: F }, () => Array(P).fill(false)), s = { has, turn: 0, sent: 0, here: true, on: Array(F).fill(true), full: f => has[f].every(Boolean), done: () => has.every((h, f) => !s.on[f] || h.every(Boolean)) }
  s.step = () => { s.turn++; const n = Array.from({ length: P }, (_, p) => has.reduce((c, h, f) => c + (s.on[f] && h[p]), 0)), moves = [], taken = new Set
    const from = s.here ? [-1] : []; if (mode !== "alone") for (let f = 0; f < F; f++) if (s.on[f] && (mode === "whole" ? s.full(f) : has[f].some(Boolean))) from.push(f)
    const start = has.map(h => h.slice())
    for (const a of mix(from)) { let best, low = 1e9; for (const b of mix(Array.from({ length: F }, (_, i) => i))) { if (a === b || !s.on[b] || taken.has(b)) continue;
        for (let p = 0; p < P; p++) if (!start[b][p] && (a < 0 || start[a][p])) { const v = mode === "parts" ? n[p] * 100 + start[b].filter(Boolean).length + rnd() : P * 100 - start[b].filter(Boolean).length * 100 + p; if (v < low) { low = v; best = [b, p] } } }
      if (best) { const [b, p] = best; taken.add(b); has[b][p] = true; n[p]++; moves.push([a, b, p]); if (a < 0) s.sent++ } }
    return moves }
  return s }
