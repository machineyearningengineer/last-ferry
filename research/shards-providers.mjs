// node research/shards-providers.mjs > research/shards-providers.results.txt
// Every subset of six providers goes offline. A provider takes all its pieces with it.
import assert from "node:assert/strict"
import { split, join } from "./shards.mjs"

const ids = Array.from({ length: 6 }, (_, i) => i)
const outages = Array.from({ length: 64 }, (_, mask) => ids.filter(i => mask & (1 << i)))
const triples = outages.filter(s => s.length === 3)
function bytes(n) {
  const b = new Uint8Array(n)
  for (let i = 0; i < n; i++) b[i] = (Math.imul(i + 1, 2654435761) >>> 24) ^ (i % 251)
  return b
}
const equal = (a, b) => Buffer.from(a).equals(b)

export function comparison() {
  const original = bytes(40000)
  const rows = ids.concat(6).map(down => ({ down, cases: 0, counts: [] }))
  // Two original pieces per triple gives each provider 20 out of 120 stored pieces.
  const copies = Array.from({ length: 40 }, (_, i) => triples[i % triples.length])
  for (const id of ids) assert.equal(copies.filter(group => group.includes(id)).length, 20)
  const schemes = [
    { name: "3 whole", works: down => [0, 1, 2].some(i => !down.includes(i)) },
    { name: "3 per piece", works: down => copies.every(group => group.some(i => !down.includes(i))) },
  ]
  for (const [name, k, placement] of [
    ["4 of 12", 4, [2, 2, 2, 2, 2, 2]],
    ["40 of 120", 40, [20, 20, 20, 20, 20, 20]],
    ["40 uneven", 40, [70, 10, 10, 10, 10, 10]],
  ]) {
    const pieces = split(original, k, 3 * k)
    const owner = placement.flatMap((n, i) => Array(n).fill(i))
    assert.equal(owner.length, pieces.length)
    assert.equal(pieces.reduce((s, piece) => s + piece.length, 0), 3 * original.length)
    schemes.push({ name, works(down) {
      const left = new Map(pieces.entries())
      for (const [i, provider] of owner.entries()) if (down.includes(provider)) left.delete(i)
      const restored = join(left, k, original.length)
      if (left.size < k) assert.equal(restored, null)
      else assert(equal(restored, original), name + " failed for providers " + down)
      return restored !== null
    } })
  }
  for (const down of outages) {
    const row = rows[down.length]
    row.cases++
    schemes.forEach(({ works }, i) => { row.counts[i] = (row.counts[i] ?? 0) + Number(works(down)) })
  }
  assert.deepEqual(rows.map(r => r.cases), [1, 6, 15, 20, 15, 6, 1])
  assert.deepEqual(rows.map(r => r.counts[0]), [1, 6, 15, 19, 12, 3, 0])
  assert.deepEqual(rows.map(r => r.counts[1]), [1, 6, 15, 0, 0, 0, 0])
  for (const i of [2, 3]) assert.deepEqual(rows.map(r => r.counts[i]), [1, 6, 15, 20, 15, 0, 0])
  assert.deepEqual(rows.map(r => r.counts[4]), [1, 6, 15, 10, 5, 1, 0])
  const lines = [
    "Successful recoveries out of all outage sets of each size, 6 providers and 3x storage",
    ["Down", "Sets", ...schemes.map(s => s.name)].join(" | "),
    ...rows.map(r => [r.down, r.cases, ...r.counts].join(" | ")),
    "",
    "Separate model: independent holders, probability of an unavailable chapter",
    "Offline | 3 whole | 3 per piece | 40 of 120",
  ]
  for (const p of [0.2, 0.5]) {
    // The probability of losing exactly i pieces follows from the previous term.
    let term = (1 - p) ** 120, lost = 0
    for (let i = 1; i <= 120; i++) {
      term *= (121 - i) / i * p / (1 - p)
      if (i > 80) lost += term
    }
    lines.push([p, p ** 3, 1 - (1 - p ** 3) ** 40, lost].map(x => (100 * x).toPrecision(4) + "%").join(" | "))
  }
  return lines.join("\n")
}

if (import.meta.main) {
  console.log(comparison())
  // A chapter with padding. The last two providers hold no original pieces.
  const chapter = bytes(15_000_001), pieces = split(chapter, 40, 120)
  const last = new Map([...pieces.entries()].slice(-40))
  assert(equal(join(last, 40, chapter.length), chapter))
  last.delete(119)
  assert.equal(join(last, 40, chapter.length), null)
  console.log("\n15,000,001 bytes: final 40 pieces rebuilt every byte, 39 were insufficient")
}
