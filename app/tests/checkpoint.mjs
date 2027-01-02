// Run the real reader adapter in isolation. Only local loads and a chapter lookup are
// allowed when reopening. Count everything else, including attempted native effects.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

const release = "a".repeat(64)
const handoff = "ferry:key/release?page=print"
const primary = { release, place: "2" }
const record = { version: 2, intent: "read", primary }
const empty = { caption: "", release: "", page: 0, available: false, revision: 0, alternative: null }
const calls = []
let saved, rejected, outbound = 0, writes = 0
function unexpected() { outbound++; throw Error("Unexpected bridge call") }
export { unexpected as pointed, unexpected as steer, unexpected as bare, unexpected as carried, unexpected as discussion, unexpected as draft, unexpected as fill, unexpected as folder, unexpected as hug, unexpected as letters, unexpected as lingers, unexpected as notebookPlace, unexpected as publishPlace,
  unexpected as open, unexpected as save, unexpected as streamPage, unexpected as uncarry, unexpected as unveil }
export function ask({ name, told }) {
  const request = JSON.parse(told)
  calls.push(name === "checkpoint" ? request.op : name)
  if (name === "checkpoint") {
    assert.equal(request.window, 1)
    if (request.op === "load") return JSON.stringify(saved)
    writes++
    assert.equal(request.op, "save")
    if (rejected === "save") return JSON.stringify({ error: "Stale revision" })
    assert.equal(request.revision, saved.revision)
    saved = { revision: saved.revision + 1, record: request.record, available: true }
    return JSON.stringify(saved)
  }
  if (name === "pages") {
    if (request.release === handoff) {
      assert.deepEqual(request, { release: handoff })
      return JSON.stringify({ release, target_page: 2 })
    }
    assert.deepEqual(request, { release })
    return JSON.stringify({ release, lang: "en", rows: [1, 1], pages: [{}, {}], others: [], elsewhere: [], page: 1,
      after: { release: "b".repeat(64), away: "asleep", lang: "en" } })
  }
  if (name === "read") {
    writes++
    return JSON.stringify(rejected === "read" ? { error: "Save failed" } : { place: String(request.page), done: false })
  }
  if (name === "resume") { outbound++; return "{}" }
  return unexpected()
}

async function check() {
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const { chapter, localPage, openComic, readTo } = await import("../app.ts").finally(() => hook.deregister())
  const expect = (...names) => assert.deepEqual(calls.splice(0), names)
  saved = { revision: 7, record, available: false, caption: "River · Chapter 1" }
  const missing = await localPage("bookmarks")
  assert.deepEqual(missing, { release, page: 2, caption: "River · Chapter 1", available: false, revision: 7, alternative: null })
  expect("load")
  const newer = "c".repeat(64)
  saved.alternative = { release: newer, place: "4" }
  assert.deepEqual(await localPage("bookmarks"), { ...missing, alternative: { release: newer, page: 4 } })
  expect("load")
  saved.alternative = { release: newer, place: "5" }
  assert.deepEqual(await localPage("bookmarks"), { ...missing, alternative: { release: newer, page: 5 } })
  expect("load")
  saved.available = true
  for (let i = 0; i < 3; i++) {
    const current = await localPage("bookmarks")
    assert.deepEqual(current, { ...missing, available: true })
    assert.equal((await chapter(current.release, i, true)).release, release)
    expect("load", "pages")
  }
  // A preview delivered again while this window owns a draft must leave
  // both the draft and durable reading position alone.
  saved = { revision: 8, record: { ...record, intent: "draft", draft: "private" }, available: true }
  const before = structuredClone(saved)
  for (let i = 0; i < 3; i++) {
    const preview = await openComic(handoff, "", false)
    assert.deepEqual(preview, { release, page: 2 })
    assert.equal((await chapter(preview.release, i, true)).release, release)
    expect("pages", "pages")
    assert.deepEqual(saved, before)
  }
  assert.equal(outbound, 0)
  assert.equal(writes, 0)
  // Positive control. An ordinary chapter open queues the next chapter.
  await chapter(release, 4, false)
  expect("pages", "resume")
  assert.equal(outbound, 1)

  for (const other of [{ ...record, version: 3 }, { ...record, intent: "draft", draft: "private" },
      { ...record, intent: "compare", secondary: primary }, { ...record, intent: "preview" },
      { ...record, primary: { ...primary, selection: [0, 0, 1, 1] } }]) {
    saved = { revision: 1, record: other, available: true }
    assert.deepEqual(await localPage("bookmarks"), empty)
    assert.equal(await readTo(release, 1, false), false)
    expect("load", "load", "read")
    assert.equal(saved.record, other)
  }
  saved = { error: "No such action" }
  assert.deepEqual(await localPage("bookmarks"), empty)
  assert.equal(await readTo(release, 2, false), false)
  expect("load", "load", "read")
  saved = { revision: 0, record: null, available: false }
  rejected = "read"
  await assert.rejects(readTo(release, 2, false), /Save failed/)
  expect("load", "read")
  rejected = "save"
  assert.equal(await readTo(release, 2, false), false)
  expect("load", "read", "save")
  assert.equal(saved.record, null)
  rejected = ""
  await readTo(release, 2, false)
  expect("load", "read", "save")
  assert.deepEqual(saved, { revision: 1, record, available: true })
  await readTo(release, 2, false)
  expect("load", "read")
  assert.equal(outbound, 1)
  console.log("Three local reopens and three handoff previews made no outbound calls or writes. A normal open queued one download.")
}
check()
