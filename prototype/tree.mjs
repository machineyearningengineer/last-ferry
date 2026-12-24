// Are lists wasteful? One new chapter arrives in a big library. How much does each follower download? node tree.mjs
//   flat    one long shelf, fetched again whenever it changes
//   nested  a shelf of shelves, one per series. Each is named by its fingerprint, so only the changed ones are fetched
import { createHash } from "node:crypto"
import { gzipSync } from "node:zlib"
const sha = s => createHash("sha256").update(s).digest("hex"), SERIES = 2000, CHAPTERS = 100, key = "k".repeat(43)
const chapter = (s, c) => ({ from: key, release: sha(`${s}/${c}`), label: String(c + 1), date: "2026-12-22" })
const shelves = Array.from({ length: SERIES }, (_, s) => JSON.stringify({ kind: "library", name: "Series " + s, items: Array.from({ length: CHAPTERS }, (_, c) => chapter(s, c)) }))
const top = list => JSON.stringify({ kind: "library", name: "Big library", items: list.map((x, s) => ({ shelf: sha(x), series: "Series " + s, bytes: x.length })) })
const flat = JSON.stringify({ kind: "library", items: shelves.flatMap(s => JSON.parse(s).items) }), changed = JSON.parse(shelves[7]); changed.items.push(chapter(7, CHAPTERS)); shelves[7] = JSON.stringify(changed)
const kb = s => Math.round(gzipSync(s).length / 1024), release = JSON.stringify({ kind: "release", by: key, title: "A chapter", number: 1, docks: [], files: Array.from({ length: 40 }, (_, p) => ({ print: sha("p" + p), type: "image/avif", bytes: 202000 + p, alt: "" })) })
console.log(`flat: ${kb(flat)} KB compressed for one new chapter among ${SERIES * CHAPTERS}`)
console.log(`nested: ${kb(top(shelves)) + kb(shelves[7])} KB compressed for the same chapter`)
console.log(`release: a signed list of 40 pages is ${(release.length / 1024).toFixed(1)} KB, ${(release.length / (40 * 202000) * 100).toFixed(2)}% of the pages it describes`)
