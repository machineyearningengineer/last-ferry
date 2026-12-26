// node ferry/forget-history.test.mjs. Two local devices and the folder carrying their encrypted notes.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { zip } from "../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-forget-history-"))
const books = who => join(root, who), home = who => join(root, who + "-data")
const notes = join(root, "notes")
function run(who, command, status = 0) {
  const result = spawnSync(ferry, [...command, books(who), "--data", home(who), "--json"],
    { cwd: root, encoding: "utf8", timeout: 15000 })
  assert.equal(result.status, status, who + " " + command[0] + " exit status")
  return status === 0 ? JSON.parse(result.stdout) : result.stderr + result.stdout
}
const desk = (...args) => run("desk", args)
const works = who => run(who, ["shelf"]).works
const tide = who => run(who, ["series"]).series.find(s => s.title === "Low Tide").id
const devices = ["desk", "tablet"]
const files = new Map()
function add(title, chapter) {
  const file = join(title, "Chapter " + chapter + ".cbz")
  const bytes = zip([1, 2, 3, 4].map(n => [n + ".png", Buffer.concat([
    Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"),
    Buffer.alloc(512), Buffer.from(file + n),
  ])]))
  files.set(file, bytes)
  for (const who of devices) {
    mkdirSync(join(books(who), title), { recursive: true })
    writeFileSync(join(books(who), file), bytes)
  }
}
function retained(who, mark) {
  const about = run(who, ["about", tide(who)])
  assert.equal(about.rating, "loved")
  assert(about.tags.includes("Summer"))
  assert.equal(about.way, "rtl")
  assert.deepEqual(run(who, ["remembered"]).remembered.map(r => r.title), ["Silent Night"])
  const marks = run(who, ["marks"]).marks
  assert.equal(marks.length, 1)
  assert.equal(marks[0].print, mark.print)
  assert.equal(marks[0].page, 2)
  for (const [file, bytes] of files) assert(bytes.equals(readFileSync(join(books(who), file))))
}
function cleared(who) {
  const rows = works(who)
  assert.equal(rows.length, files.size)
  assert(rows.every(w => w.page === null && w.done === false))
  assert.deepEqual(run(who, ["reading"]).series, [])
  assert(run(who, ["series"]).series.every(s => s.read === 0))
  assert.equal(run(who, ["forget-history"]).count, 0)
}
try {
  mkdirSync(notes)
  for (const title of ["Low Tide", "Orchard"]) for (const chapter of [1, 2]) add(title, chapter)
  for (const who of devices) run(who, ["look"])
  const id = tide("desk")
  const [one, two] = desk("shelf", "--series", id).works
  const other = works("desk").find(w => w.series === "Orchard")
  desk("read", one.release)
  desk("read", two.release, "--page", "2")
  desk("read", other.release, "--page", "1")
  desk("mark", two.release, "--page", "2")
  desk("rate", id, "loved")
  desk("tag", "Summer", "--series", id)
  desk("turn", id, "rtl")
  desk("remember", "--title", "Silent Night", "--kind", "film")
  const mark = desk("marks").marks[0]
  const before = works("desk")
  assert.equal(before.filter(w => w.done).length, 1)
  assert.equal(before.filter(w => w.page !== null).length, 3)
  const preview = desk("forget-history")
  assert.equal(preview.count, 3)
  assert.equal(preview.forgotten, 0)
  assert(preview.confirm)
  assert.deepEqual(works("desk"), before)
  retained("desk", mark)
  console.log("ok  a preview counts finished and unfinished chapters across series without clearing them")

  // An otherwise identical profile using the very same shelf cannot reuse the confirmation.
  cpSync(home("desk"), home("other"), { recursive: true })
  const otherProfile = (...flags) => spawnSync(ferry, ["forget-history", books("desk"), "--data", home("other"), "--json", ...flags],
    { cwd: root, encoding: "utf8", timeout: 15000 })
  const second = JSON.parse(otherProfile().stdout)
  assert.equal(second.count, preview.count)
  assert.notEqual(second.confirm, preview.confirm)
  assert.equal(otherProfile("--confirm", preview.confirm).status, 2)
  assert.deepEqual(JSON.parse(otherProfile().stdout), second)
  console.log("ok  a second profile on the same books cannot reuse the first profile's confirmation")

  desk("read", two.release, "--page", "3")
  const changed = works("desk")
  assert.equal(changed.find(w => w.release === two.release).page, 3)
  run("desk", ["forget-history", "--confirm", preview.confirm], 2)
  assert.deepEqual(works("desk"), changed)
  console.log("ok  a new page invalidates the old confirmation even when the count stays the same")

  // Give the other temporary profile the same group key, but its own identity and database.
  desk("sync", "--folder", notes)
  copyFileSync(join(home("desk"), "ours"), join(home("tablet"), "ours"))
  run("tablet", ["sync", "--folder", notes])
  assert.equal(works("tablet").filter(w => w.page !== null).length, 3)
  retained("tablet", mark)
  const current = desk("forget-history")
  assert.notEqual(current.confirm, preview.confirm)
  assert.equal(desk("forget-history", "--confirm", current.confirm).forgotten, 3)
  cleared("desk")
  retained("desk", mark)
  console.log("ok  clearing keeps every book, bookmark, rating, tag and reading direction")

  desk("sync")
  assert.equal(works("tablet").filter(w => w.page !== null).length, 3)
  run("tablet", ["sync"])
  desk("sync")
  for (const who of devices) {
    run(who, ["look"])
    cleared(who)
    retained(who, mark)
  }
  console.log("ok  a device holding the old history learns the reset and cannot bring those positions back")

  const fresh = works("tablet").find(w => w.series === "Orchard")
  run("tablet", ["read", fresh.release, "--page", "2"])
  run("tablet", ["sync"])
  desk("sync")
  for (const who of devices) {
    const started = works(who).filter(w => w.page !== null)
    assert.equal(started.length, 1)
    assert.equal(started[0].series, "Orchard")
    assert.equal(started[0].page, 2)
  }
  console.log("ok  fresh reading after a reset still syncs in the other direction")

  // Rescan while one chapter is absent. Only the indexed chapters belong to this confirmation.
  cpSync(books("desk"), books("cabin"), { recursive: true })
  const cabin = (...args) => run("cabin", args)
  cabin("look")
  const [missing, present] = cabin("shelf", "--series", tide("cabin")).works
  cabin("read", missing.release, "--page", "2")
  cabin("read", present.release)
  const path = join(books("cabin"), "Low Tide", "Chapter 1.cbz")
  const away = join(root, "away.cbz")
  renameSync(path, away)
  cabin("look")
  assert.equal(works("cabin").length, 3)
  const visible = cabin("forget-history")
  assert.equal(visible.count, 1)
  assert.equal(cabin("forget-history", "--confirm", visible.confirm).forgotten, 1)
  renameSync(away, path)
  cabin("look")
  const [back, reset] = cabin("shelf", "--series", tide("cabin")).works
  assert.equal(back.page, 2)
  assert.equal(reset.page, null)
  assert.equal(reset.done, false)
  console.log("ok  a missing chapter outside the preview still has its place when it returns")
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
