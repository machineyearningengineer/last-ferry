// Count every bridge call made by the series screen, including credit lookups. Then what a note and its folder ask for.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

const calls = []
let delay, notes = [], refuse = false
const asked = [], sought = []
const draw = (title, same, state) => ({ title, same, line: same && `l${title}`, out: state === "left", state, release: `r${title}`, pages: 9, why: null })
const review = { title: "Low Tide", lang: [], people: [], name: "Ann Lee", short: "abcd", ready: 1, reworded: false, first: true, why: null, check: "c1", details: "1 page holds details", about: "", links: [], said: [{ field: "lang", what: "Language", said: ["en"] }, { field: "tags", what: "Tags", said: ["sea", "boats"] }], also: [{ title: "Night Boat", chapters: ["1", "2"], releases: [] }], stay: [],
  chapters: [draw("1", "s1", "new"), draw("2", "s2", "left"), draw("2 again", "s2", "left"), draw("3", "s3", "published")] }
const chapter = (maker, lang) => ({ maker, lang, others: [] })
const a = chapter("Ann", "en"), b = chapter("Bo", "fr")
const shelves = { short: [a, a, b], long: [...Array(251).fill(a), ...Array(251).fill(b)], later: [...Array(251).fill(a), ...Array(252).fill(b)], empty: [] }
export function ask({ name, told }) {
  if (name === "notes") {
    sought.push(JSON.parse(told))
    return JSON.stringify({ notes, next: null })
  }
  if (name === "publish") {
    asked.push([name, JSON.parse(told)])
    return JSON.stringify(JSON.parse(told).check ? { title: "Low Tide", added: 1, to: "/web" } : review)
  }
  if (name === "note" || name === "notebook") {
    asked.push([name, JSON.parse(told)])
    if (refuse) throw Error("Not there")
    return JSON.stringify({ id: "9" })
  }
  const { series, words, after, most } = JSON.parse(told)
  calls.push(words ?? after ?? name)
  if (name === "about") return JSON.stringify({ id: series, people: [], makers: [] })
  if (name === "whose") return JSON.stringify({ is: null, maybe: null })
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
export { unexpected as pointed, unexpected as steer, unexpected as bare, unexpected as carried, unexpected as discussion, unexpected as draft, unexpected as fill, unexpected as folder, unexpected as hug, unexpected as letters, unexpected as lingers,
  unexpected as open, unexpected as save, unexpected as streamPage, unexpected as uncarry, unexpected as unveil }

export const publishPlace = () => "/web"
export function notebookPlace({ how }) {
  asked.push([how])
  return "/notes/"
}

async function check() {
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const { about, chapters, chooseNotebook, jot, jottings, publishing, publishNow } = await import("../app.ts").finally(() => hook.deregister())
  const work = (...expected) => assert.deepEqual(calls.splice(0), expected)
  for (const series of ["short", "long", "later"]) {
    const pages = series === "short" ? [""] : ["", "500"]
    const usual = series === "long" ? "" : series === "later" ? "Bo, in French" : "Ann, in English"
    const end = series === "later" ? "" : "Bo, French"
    assert.equal((await about(series, 0)).usual, usual)
    work("about", "whose", ...pages)
    const rows = await chapters(series, "", false, 0)
    work(...pages)
    assert.equal(rows[0].credit, series === "short" ? "" : "Ann, English")
    assert.equal(rows.length, shelves[series].length)
    const reversed = await chapters(series, "", true, 0)
    work(...pages)
    assert.equal(reversed[0].credit, end)
    assert.deepEqual(reversed.map(c => c.credit), rows.map(c => c.credit).reverse())
    for (const words of ["1", "10", "101"]) {
      assert.equal((await chapters(series, words, true, 0))[0].credit, end)
    }
    work("1", "10", "101")
  }

  // The 5,001st chapter can break a tie without growing the displayed list.
  shelves.huge = [...Array(2500).fill(a), ...Array(2501).fill(b)]
  const huge = await chapters("huge", "", false, 0)
  assert.equal(huge.length, 5000)
  assert.equal(huge[0].credit, "Ann, English")
  assert.equal(huge.at(-1).credit, "")
  work("", ...Array.from({ length: 10 }, (_, i) => String(500 * (i + 1))))
  shelves.unknown = [a, a, chapter("", "")]
  assert.equal((await about("unknown", 0)).usual, "")
  work("about", "whose", "")

  // Both resources start together. Neither needs a second walk through the series.
  const [header, rows] = await Promise.all([about("later", 1), chapters("later", "", false, 1)])
  assert.equal(header.usual, "Bo, in French")
  assert.equal(rows[0].credit, "Ann, English")
  work("about", "whose", "", "500")
  const [list, book] = await Promise.all([chapters("later", "", true, 2), about("later", 2)])
  assert.equal(book.usual, "Bo, in French")
  assert.equal(list[0].credit, "")
  work("", "about", "whose", "500")

  // With no header or complete list yet, a search needs every page of the unfiltered series once.
  assert.equal((await chapters("later", "1", false, 3))[0].credit, "")
  assert.equal((await chapters("later", "2", false, 3))[0].credit, "")
  work("1", "", "500", "2")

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
  work("about", "whose", "", "10")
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

  // Your whole notebook says which series each note is from, once. In one series that goes without saying.
  const from = (id, series, title) => ({ id, page: 1, note: "Hm", quote: "", boxes: [], line: [], pen: null, title, series, release: id, print: id })
  notes = [from("1", "Blue Hour", "Chapter 2"), from("2", "Salt", "Salt 3"), from("3", null, "Alone")]
  assert.deepEqual((await jottings(0, "", "at dawn", "")).items.map(n => n.title), ["Blue Hour, Chapter 2", "Salt 3", "Alone"])
  assert.deepEqual((await jottings(0, "", "", "7")).items.map(n => n.title), ["Chapter 2", "Salt 3", "Alone"])
  assert.deepEqual(sought.splice(0), [{ most: 100, words: "at dawn" }, { most: 100, series: "7" }])
  notes = []
  console.log("ok   your notes are found by word and by series")

  // What you left out reaches Ferry by its line and its pages, both when it looks and when it publishes.
  const seen = await publishing("s", [], "", "", "", [], false, 0)
  assert.deepEqual([seen.rows.map(r => r.id), seen.left, seen.details], [["l1 s1", "l2 s2"], ["l2 s2"], "1 page holds details"])
  assert.deepEqual([seen.rows[1].more, seen.said, seen.also], ["Changed, and the one you published stays", [{ what: "Tags", said: "sea, boats" }], [{ title: "Night Boat", says: "1, 2" }]])
  await publishing("s", [], "", "", "", ["l1 s1", "l2 s2"], true, 0)
  await publishing("s", [], "", "", "", [], true, 0)
  await publishNow("s", [], "", "", "", ["l1 s1", "l2 s2"], true, "c1")
  await publishNow("s", [], "", "", "", [], false, "c1")
  const to = "/web"
  assert.deepEqual(asked.splice(0).map(([, told]) => told), [{ series: "s", to }, { series: "s", to, leave: "l1 s1 l2 s2" }, { series: "s", to, leave: "" },
    { series: "s", to, check: "c1", leave: "l1 s1 l2 s2" }, { series: "s", to, check: "c1" }])
  // Nothing can be published that there was no room to show, or to a folder that can't be used.
  const was = review.chapters
  review.chapters = Array.from({ length: 5001 }, (_, n) => draw(`${n}`, `p${n}`, "new"))
  const many = await publishing("s", [], "", "", "", [], false, 0)
  assert.deepEqual([many.check, many.wrong !== ""], ["", true])
  review.chapters = was
  for (const list of ["also", "stay"]) {
    const had = review[list]
    review[list] = Array.from({ length: 5001 }, (_, n) => ({ title: `${n}`, chapters: ["1"] }))
    assert.equal((await publishing("s", [], "", "", "", [], false, 0)).check, "")
    review[list] = had
  }
  review.unfit = "Not there"
  assert.equal((await publishing("s", [], "", "", "", [], false, 0)).check, "")
  delete review.unfit
  asked.splice(0)
  console.log("ok   what you left out stays out of what's published")

  // A page has one note of its own, however often you write before Ferry says what it's called.
  const kept = (id, page, more) => ({ id, page, note: "", quote: "", boxes: [], line: [], ...more })
  const told = (...expected) => assert.deepEqual(asked.splice(0), expected)
  assert.equal(await jot("r", 3, "@1 ", "note", "One", ""), "")
  told(["note", { release: "r", page: 3, note: "One" }])
  await jot("r", 3, "@1 ", "note", "One more", "")
  told(["note", { release: "r", page: 3, id: "9", note: "One more" }])
  await jot("r", 3, "@1 ", "note", "", "")
  told(["note", { release: "r", page: 3, id: "9", off: true }])
  await jot("r", 3, "@1 ", "note", "", "")
  told()
  // The next desk opened on a note, and stays with it. One it never showed isn't touched.
  await jot("r", 3, "@2 4", "note", "Two", "")
  await jot("r", 3, "@2 4", "note", "Two more", "")
  told(["note", { release: "r", page: 3, id: "4", note: "Two" }], ["note", { release: "r", page: 3, id: "4", note: "Two more" }])
  await jot("r", 3, "@3 ", "note", "Mine", "")
  told(["note", { release: "r", page: 3, note: "Mine" }])
  assert.equal(await jot("r", 3, "", "light", "Sea", "1 1 1 1"), "9")
  told(["note", { release: "r", page: 3, boxes: "1 1 1 1", quote: "Sea" }])
  // A folder that can't be used leaves the one before it.
  refuse = true
  await assert.rejects(chooseNotebook())
  told(["choose"], ["notebook", { to: "/notes/", over: true }], ["back"])
  console.log("ok   one note for each page, and a folder that works stays")
}
check()
