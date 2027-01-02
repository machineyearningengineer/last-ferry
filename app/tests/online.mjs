// What the shelf says about series you've started on a server. Everything it needs is on this device.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

const note = (at, book, more) => ({ id: `online/${at}/${book}`, page: 7, count: 20, done: false, title: "Chapter 3 · Moth", series: "Blue Hour", when: 500, at, ...more })
const asked = []
let trouble = null, troubles = []
let notes = [], servers = [{ at: "s1.top", title: "Attic" }], here = [], broken = false, kept = []
export async function ask({ name, told }) {
  const { list, at } = JSON.parse(told)
  asked.push(name)
  if (name === "online-reader" && list) { if (broken) throw Error("Unreadable"); return JSON.stringify(notes) }
  if (name === "state") return JSON.stringify({ troubles })
  if (name === "browse" && trouble) return JSON.stringify(trouble)
  // With no place to go, this is only the list of servers. With one, it would ask the server.
  if (name === "browse") { assert.equal(at, undefined); return JSON.stringify({ servers }) }
  if (name === "reading") return JSON.stringify({ series: here })
  if (name === "notes") return JSON.stringify({ notes: kept, next: null })
  // Whether it's a title on your list. None of these are.
  if (name === "whose") return JSON.stringify({ is: null, maybe: null })
  throw Error(`Unexpected ${name}`)
}
function unexpected() { throw Error("Unexpected bridge call") }
export { unexpected as pointed, unexpected as steer, unexpected as bare, unexpected as carried, unexpected as discussion, unexpected as draft, unexpected as fill, unexpected as folder, unexpected as hug, unexpected as letters, unexpected as lingers, unexpected as notebookPlace, unexpected as publishPlace,
  unexpected as open, unexpected as save, unexpected as streamPage, unexpected as uncarry, unexpected as unveil }

async function check() {
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const { unread, reading, startedOnline, onlineSeries, chapter, browse, jottings } = await import("../app.ts").finally(() => hook.deregister())
  const shelf = async () => (await reading(0)).map(({ s }) => s.id)
  const mine = { id: "1", title: "Blue Hour", here: 3, chapters: 3, missing: 0, read: 1, cover: "aa", first: "r1", now: null, when: 400_000 }

  here = [mine]; notes = [note("s1.a", "b3")]
  assert.deepEqual(await shelf(), ["online/s1.a", "1"], "The same name is still two series, latest first")
  here = [{ ...mine, when: 600_000 }]
  assert.deepEqual(await shelf(), ["1", "online/s1.a"])
  const [one] = await startedOnline(0)
  assert.equal(one.title, "Blue Hour")
  assert.deepEqual([one.now.release, one.now.label, one.now.page, one.now.pages], ["online.b3.s1.a", "Chapter 3", 7, 20])

  here = []
  notes = [note("s2.a", "b1"), note("", "b1"), note("s1.b", "b1", { when: 0 })]
  assert.deepEqual(await shelf(), [], "A server you've left, a loose chapter and one you marked unread")

  notes = [note("s1.a", "b3", { done: true, next: "online.b4.s1.a", nextTitle: "Chapter 4 · Moth" }), note("s1.a", "b2", { when: 400 })]
  assert.deepEqual((await startedOnline(0)).map(s => [s.now.release, s.now.label, s.now.page]), [["online.b4.s1.a", "Chapter 4", null]], "Once each, at what comes next")
  notes = [note("s1.a", "b3", { done: true, next: "" })]
  assert.deepEqual(await shelf(), [], "Nothing is left of it")
  notes = [note("s1.a", "b3", { done: true })]
  assert.deepEqual((await startedOnline(0)).map(s => s.now.release), [null], "Nobody knows what comes next, so it opens its chapters")
  assert.equal((await onlineSeries("s1.a", "s1.a", "Blue Hour", 0)).after, "online/s1.a/b3")

  here = [mine]; broken = true
  assert.deepEqual(await shelf(), ["1"], "Trouble with one never hides the other")
  assert.deepEqual([...new Set(asked)].sort(), ["browse", "online-reader", "reading", "whose"])

  // What kind of trouble a server had goes on to the screen, which has its own words for it. Anything else keeps its words.
  const failed = () => chapter("online.b1.s1", 1, false).then(() => assert.fail("It opened"), e => [e.message, e.code])
  trouble = { error: "It said no", kind: "login" }
  assert.deepEqual(await failed(), ["It said no", "login"])
  assert.equal((await browse("s1")).why, "login")
  trouble = { error: "Something odd" }
  assert.deepEqual(await failed(), ["Something odd", undefined])
  assert.equal((await browse("s1")).why, "Something odd")
  trouble = { books: [{ book: "b2", title: "Chapter 2", stream_pages: 3 }] }
  assert.deepEqual(await failed(), ["This chapter is unavailable.", "gone"])
  trouble = { books: [{ book: "b1", title: "Chapter 1", stream_pages: null }] }
  assert.deepEqual(await failed(), ["This chapter is unavailable.", undefined], "It's there, but can't be read from there")

  // Files that something's wrong with. The screen gets a few, and how many there really are.
  assert.deepEqual(await unread(0), { count: 0, all: [] })
  troubles = Array.from({ length: 300 }, (_, n) => ({ file: `Old/${n}.cbz`, why: "page 3.jpg: damaged\npage 4.jpg: damaged" }))
  const wrong = await unread(0)
  assert.deepEqual([wrong.count, wrong.all.length], [300, 20])
  assert.deepEqual(wrong.all[1], { file: "Old/1.cbz", name: "1.cbz", why: "Page 3.jpg: damaged", more: 1 })
  console.log("ok   what you've started online, and files with something wrong")

  // A note says its series, unless the chapter's name already starts with it.
  const says = async (series, title) => {
    kept = [{ id: "1", page: 1, note: "lamp", quote: "", boxes: [], line: [], pen: null, title, series }]
    return (await jottings(0, "", "", "")).items[0].title
  }
  assert.equal(await says("Salt", "Salty Dogs"), "Salt, Salty Dogs")
  assert.equal(await says("Room 1", "Room 12"), "Room 1, Room 12")
  assert.equal(await says("Salt", "Salt 2"), "Salt 2")
  assert.equal(await says("Salt", "Salt"), "Salt")
  assert.equal(await says("Salt", "salt: The End"), "salt: The End")
  assert.equal(await says("Ebb", "Salt 2"), "Ebb, Salt 2")
  assert.equal(await says(null, "Loose"), "Loose")
  console.log("ok   what a note is from")
}
check()
