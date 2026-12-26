// Count every bridge call made by the series screen, including credit lookups.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

const calls = []
let delay
const chapter = (maker, lang) => ({ maker, lang, others: [] })
const a = chapter("Ann", "en"), b = chapter("Bo", "fr")
const shelves = { short: [a, a, b], long: [...Array(251).fill(a), ...Array(251).fill(b)], empty: [] }
export function ask({ name, told }) {
  const { series, words, after, most } = JSON.parse(told)
  calls.push(words ?? after ?? name)
  if (name === "about") return JSON.stringify({ id: series, people: [], makers: [] })
  assert.equal(name, "shelf")
  const all = shelves[series]
  if (words) {
    assert.equal(most, 60)
    return JSON.stringify({ works: all.slice(-1) })
  }
  assert.equal(most, 500)
  const end = Number(after) + most
  const answer = JSON.stringify({ works: all.slice(Number(after), end), next: end < all.length ? String(end) : null })
  return delay ? delay.then(() => answer) : answer
}
function unexpected() { throw Error("Unexpected bridge call") }
export { unexpected as bare, unexpected as carried, unexpected as discussion, unexpected as draft, unexpected as folder,
  unexpected as open, unexpected as save, unexpected as streamPage, unexpected as uncarry }

async function check() {
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const { about, chapters } = await import("../app.ts").finally(() => hook.deregister())
  const work = (...expected) => assert.deepEqual(calls.splice(0), expected)
  for (const series of ["short", "long"]) {
    const pages = series === "short" ? [""] : ["", "500"]
    assert.equal((await about(series, 0)).usual, "Ann, in English")
    const rows = await chapters(series, "", false, 0)
    work("about", "", ...pages)
    assert.equal(rows.length, shelves[series].length)
    const reversed = await chapters(series, "", true, 0)
    work(...pages)
    assert.equal(reversed[0].credit, "Bo, French")
    assert.deepEqual(reversed.map(c => c.credit), rows.map(c => c.credit).reverse())
    for (const words of ["1", "10", "101"]) {
      assert.equal((await chapters(series, words, true, 0))[0].credit, "Bo, French")
    }
    work("1", "10", "101")
  }

  // A search can be the first request after switching series or editing credits.
  shelves.short = [b, b, b]
  assert.equal((await chapters("short", "1", false, 0))[0].credit, "")
  work("1", "")
  shelves.short = [a, a, b]
  assert.equal((await chapters("short", "1", false, 1))[0].credit, "Bo, French")
  work("1", "")
  shelves.short = [b, b, b]
  await about("short", 1)
  assert.equal((await chapters("short", "10", false, 1))[0].credit, "")
  work("about", "", "10")
  // A list that finishes late cannot overwrite a refresh with the same key.
  const pending = Promise.withResolvers()
  delay = pending.promise
  const old = chapters("short", "", false, 1)
  delay = undefined
  shelves.short = [a, a, b]
  await chapters("short", "", false, 1)
  pending.resolve()
  assert.equal((await old)[2].credit, "")
  assert.equal((await chapters("short", "1", false, 1))[0].credit, "Bo, French")
  work("", "", "1")

  assert.deepEqual(await chapters("empty", "", true, 1), [])
  assert.deepEqual(await chapters("empty", "1", false, 1), [])
  work("", "1")
  console.log("ok   series screen reads")
}
check()
