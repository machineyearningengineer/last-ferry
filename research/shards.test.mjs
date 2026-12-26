import { comparison } from "./shards-providers.mjs"
import { randomBytes, createHash } from "node:crypto"; import { split, join } from "./shards.mjs"
const h = b => createHash("sha256").update(b).digest("hex"), combos = (n, k, s = 0) => k ? Array.from({ length: n - s }, (_, i) => combos(n, k - 1, s + i + 1).map(c => [s + i, ...c])).flat() : [[]]
let ok = 0, all = 0
for (const len of [1, 4099, 20001]) { const f = new Uint8Array(randomBytes(len)), p = split(f, 4, 12); for (const c of combos(12, 4)) { all++; ok += h(join(new Map(c.map(i => [i, p[i]])), 4, len)) === h(f) } if (join(new Map([0, 5, 9].map(i => [i, p[i]])), 4, len) !== null) throw Error("three pieces must not be enough") }
console.log(`any 4 of 12 pieces: ${ok} of ${all} rebuilds match the original fingerprint`); if (ok !== all) process.exit(1)
const C = (n, k) => k ? C(n - 1, k - 1) * n / k : 1, lost = (n, k, p) => { let s = 0; for (let g = n - k + 1; g <= n; g++) s += C(n, g) * p ** g * (1 - p) ** (n - g); return s }
console.log("chance a chapter is lost if each holder is independently gone with chance p, same 3x storage"); for (const p of [.05, .1, .2, .3, .4, .5]) console.log(`p=${p}  3 copies ${(lost(3, 1, p) * 100).toPrecision(3)}%  4 of 12 pieces ${(lost(12, 4, p) * 100).toPrecision(3)}%  ratio ${(lost(3, 1, p) / lost(12, 4, p)).toFixed(1)}`)
const f = new Uint8Array(randomBytes(500000)), p = split(f, 4, 12), t = performance.now(); for (let i = 0; i < 10; i++) join(new Map([4, 6, 9, 11].map(i => [i, p[i]])), 4, f.length); console.log(`worst-case rebuild of a 500 KB page in plain JavaScript: ${((performance.now() - t) / 10).toFixed(1)} ms`)

// Whole providers can disappear together. Exercise all 64 combinations.
comparison()
