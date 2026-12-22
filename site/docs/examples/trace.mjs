import { trace, diff } from "./prototype/mine.mjs"

const page = n => ({ print: String(n).repeat(64).slice(0, 64), bytes: 200_000 })
const first = { print: "first", title: "Chapter 3", by: "KEY", pages: [1, 2, 3, 4].map(page) }
const fixed = { ...first, print: "fixed", pages: [1, 2, 9, 4].map(page) }

const mine = [page(1).print, page(2).print] // fingerprints of the pages you have
console.log("Missing pages:", trace(mine, [first]).releases[0].missing.join(", "))
console.log("The fix:", JSON.stringify(diff(first, fixed)))
