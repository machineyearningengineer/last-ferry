// Any K of N pieces rebuild the file. The first K pieces are the file itself, so normal reading needs no maths.
// Arithmetic is in GF(256), the same field QR codes use.
export const EXP = new Uint8Array(512), LOG = new Uint8Array(256)
for (let i = 0, x = 1; i < 255; i++) { EXP[i] = EXP[i + 255] = x; LOG[x] = i; x = x << 1 ^ (x & 128 ? 0x11d : 0) }
export const mul = (a, b) => a && b ? EXP[LOG[a] + LOG[b]] : 0
const inv = a => EXP[255 - LOG[a]]
const row = (i, k) => i < k ? Array.from({ length: k }, (_, j) => +(i === j)) : Array.from({ length: k }, (_, j) => inv(i ^ j)) // Cauchy: every K rows can be undone
const mix = (rows, parts) => rows.map(r => { const out = new Uint8Array(parts[0].length); r.forEach((c, j) => { if (c) for (let b = 0; b < out.length; b++) out[b] ^= mul(c, parts[j][b]) }); return out })
export function split(bytes, k, n) {
  const size = Math.ceil(bytes.length / k), data = Array.from({ length: k }, (_, i) => { const p = new Uint8Array(size); p.set(bytes.subarray(i * size, (i + 1) * size)); return p })
  return mix(Array.from({ length: n }, (_, i) => row(i, k)), data)
}
export function join(pieces, k, length) { // pieces: Map of number to bytes
  const have = [...pieces.keys()].sort((a, b) => a - b).slice(0, k); if (have.length < k) return null
  const m = have.map((i, r) => [...row(i, k), ...Array.from({ length: k }, (_, j) => +(r === j))])
  for (let c = 0; c < k; c++) {
    const p = m.findIndex((r, i) => i >= c && r[c]); [m[c], m[p]] = [m[p], m[c]]; const s = inv(m[c][c]); m[c] = m[c].map(v => mul(v, s))
    m.forEach((r, i) => { if (i !== c && r[c]) { const f = r[c]; m[i] = r.map((v, j) => v ^ mul(f, m[c][j])) } })
  }
  const out = new Uint8Array(k * pieces.get(have[0]).length); mix(m.map(r => r.slice(k)), have.map(i => pieces.get(i))).forEach((p, i) => out.set(p, i * p.length)); return out.subarray(0, length)
}
