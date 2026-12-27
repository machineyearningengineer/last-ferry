// The JavaScript publisher writes a dock. A fresh release CLI process reads it on each turn.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { execFile, spawnSync } from "node:child_process"
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { promisify } from "node:util"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-catalogue-"))
const books = join(root, "Books"), home = join(root, "home"), dock = join(root, "dock")
const file = print => join(dock, "f", print)
const owner = newKey()
const check = (label, condition) => { assert.ok(condition, label); console.log("ok  " + label) }
const command = (key, args) => ["catalogue", key, dock, books, "--data", home, "--json", ...args]
function invoke(key, args) {
  const r = spawnSync(ferry, command(key, args),
    { encoding: "utf8", timeout: 15000 })
  if (r.error) throw r.error
  assert.ok(r.status === 0 || r.status === 2, r.stderr)
  return r
}
function read(key, ...args) {
  const r = invoke(key, args)
  assert.equal(r.status, 0, r.stderr)
  return JSON.parse(r.stdout)
}
const browse = (...args) => read(owner.id, ...args)
const refused = (...args) => invoke(owner.id, args).status === 2
const releases = result => result.items.map(row => row.release)
function part(rows) {
  const bytes = JSON.stringify(rows), print = sha(bytes)
  writeFileSync(file(print), bytes)
  return print
}

try {
  mkdirSync(books)
  const page = readFileSync(new URL("../ferry/page.jpg", import.meta.url))
  const entries = ["Zinc Bay", "Lantern", "Amber Bay", "Night garden", "Bayou"].map((title, n) => {
    const author = newKey()
    const release = pack(dock, author, { title, number: 1, pages: [{ bytes: page, type: "image/jpeg" }], docks: [] })
    return { from: author.id, release, title, series: n === 1 || n === 3 ? "Harbour" : "Voyages" }
  })
  const expected = entries.map(row => row.release)
  const [single] = entries
  const one = read(single.from, "--expect", single.release)
  check("a release notice gives one item with its own publisher, print and title",
    one.by === single.from && one.list === single.release && one.number === 1 && one.total === 1 &&
    one.next === null && one.items.length === 1 && one.items[0].from === single.from &&
    one.items[0].release === single.release && one.items[0].title === single.title)
  const middle = part(entries.slice(1, 3)), last = part(entries.slice(3))
  const publish = (number, name, tail = last) => put(dock, owner, {
    kind: "library", by: owner.id, name, number, items: entries.slice(0, 1), parts: [middle, tail],
  })
  const list = publish(1, "First crossing")
  const first = browse("--most", "2")
  check("the first page crosses from the signed root into a part",
    first.by === owner.id && first.number === 1 && first.name === "First crossing" && first.list === list &&
    first.total === 5 && first.next === 2 && first.items.length === 2)
  const next = skip => browse("--most", "2", "--skip", String(skip), "--expect", list)
  const second = next(first.next), third = next(second.next)
  assert.deepEqual([first, second, third].flatMap(r => r.items.map(({ from, release, title, series }) =>
    ({ from, release, title, series }))), entries)
  check("all five entries keep their signed order and their own publishers across page boundaries",
    second.next === 4 && third.next === null && third.items.length === 1 && third.total === 5)
  const search = browse("--words", "bAy", "--skip", "1", "--most", "1")
  check("title search folds case and filters before counting and skipping",
    search.total === 3 && search.items.length === 1 && search.items[0].release === expected[2] && search.next === 2)
  assert.deepEqual(releases(browse("--words", "ARBO")), [expected[1], expected[3]])
  const empty = browse("--words", "nowhere")
  check("a series substring crosses parts and no matches give a finished empty result",
    empty.total === 0 && empty.next === null && empty.items.length === 0)

  // Even a request for just the first row must check the last part before remembering a newer list.
  for (const [number, failure] of [[2, "missing"], [3, "changed"]]) {
    const tail = part([{ ...entries[3], title: "Late edition " + number }, entries[4]])
    publish(number, "Incomplete " + number, tail)
    if (failure === "missing") rmSync(file(tail))
    else writeFileSync(file(tail), JSON.stringify(entries.slice(3).reverse()))
    check("a " + failure + " final part prevents returning even the first row", refused("--most", "1"))
    const replacement = publish(number, "Complete " + number)
    check("the " + failure + " part did not pin the failed read", browse().list === replacement)
  }
  publish(4, "Wrong shape", part({ items: entries.slice(3) }))
  check("a correctly named part must still contain a bare list", refused())
  const fourth = publish(4, "Fourth crossing")
  check("a malformed part leaves its sequence available", browse().list === fourth)
  publish(5, "New during pagination")
  check("a page cannot silently switch to another list", refused("--expect", fourth, "--skip", "2"))
  const fifth = publish(5, "Fifth crossing")
  check("an expectation mismatch did not pin the changed list", browse("--expect", fifth).list === fifth)
  const notice = join(dock, "by", owner.id + ".json"), pinned = readFileSync(notice)
  publish(5, "Another fifth crossing")
  check("a different signed list at an accepted number is refused after restart", refused())
  publish(4, "Older crossing")
  check("an older signed list is refused after restart", refused())
  writeFileSync(notice, pinned)
  assert.deepEqual(releases(browse()), expected)
  check("the accepted list still works without adding comics to Books", readdirSync(books).length === 0)

  // A baseline repeats one release across two parts. The next list keeps two IDs, drops one and adds two.
  const [zinc, lantern, amber, night, bayou] = entries
  const oldTail = part([amber])
  const baseline = put(dock, owner, {
    kind: "library", by: owner.id, name: "Before", number: 6,
    items: [zinc], parts: [part([lantern, amber]), oldTail],
  })
  const previous = join(root, "previous"), future = join(root, "future")
  const since = ["--since", previous]
  const tail = part([amber, night, bayou])
  cpSync(dock, previous, { recursive: true })
  cpSync(dock, future, { recursive: true })
  const changed = [{ ...zinc, title: "Corrected title", series: "Corrected series" }, night]
  const latest = put(future, owner, {
    kind: "library", by: owner.id, name: "After", number: 7, items: changed, parts: [tail],
  })
  check("a target older than the comparison folder is refused before accepting either version",
    refused("--since", future))
  check("waiting needs a baseline and cannot exceed five minutes",
    refused("--wait", "1") && refused(...since, "--wait", "301"))
  const started = performance.now()
  const quiet = browse(...since, "--wait", "1")
  check("an unchanged notice waits for the timeout and returns an empty difference",
    performance.now() - started >= 900 && quiet.list === baseline && quiet.added === 0 &&
    quiet.removed === 0 && quiet.unchanged === 3 && quiet.total === 0 && quiet.items.length === 0 && quiet.next === null)

  // Everything referenced by the new notice must be there before it becomes visible.
  copyFileSync(join(future, "f", latest), file(latest))
  const staging = notice + ".next"
  copyFileSync(join(future, "by", owner.id + ".json"), staging)
  const waiting = performance.now()
  const switchNotice = setTimeout(() => renameSync(staging, notice), 300)
  let difference
  try {
    const { stdout } = await promisify(execFile)(ferry, command(owner.id, [...since, "--wait", "8"]), { timeout: 12000 })
    difference = JSON.parse(stdout)
  } finally {
    clearTimeout(switchNotice)
  }
  check("an atomic notice replacement wakes the reader before the timeout",
    difference.list === latest && difference.number === 7 && performance.now() - waiting < 8000)
  assert.deepEqual(releases(difference), [night.release, bayou.release])
  check("repeated IDs and edited titles count once, with additions in first-seen order",
    difference.added === 2 && difference.removed === 1 && difference.unchanged === 2 &&
    difference.total === 2 && difference.next === null)
  const filtered = browse(...since, "--words", "bAy")
  assert.deepEqual(releases(filtered), [bayou.release])
  check("search filters only the additions and preserves the complete difference counts",
    filtered.total === 1 && filtered.added === 2 && filtered.removed === 1 && filtered.unchanged === 2)
  const deltaPage = browse(...since, "--most", "1")
  assert.deepEqual(releases(deltaPage), [night.release])
  const deltaNext = browse(...since, "--most", "1", "--skip", String(deltaPage.next), "--expect", latest)
  assert.deepEqual(releases(deltaNext), [bayou.release])
  check("pagination skips repeated additions across the part boundary",
    deltaPage.next === 1 && deltaPage.total === 2 && deltaNext.next === null && deltaNext.total === 2)

  const foreign = join(root, "foreign"), other = newKey()
  put(foreign, other, { kind: "library", by: other.id, number: 6, name: "Another owner", items: [zinc] })
  renameSync(join(foreign, "by", other.id + ".json"), join(foreign, "by", owner.id + ".json"))
  check("a previous catalogue must be signed by the same owner", refused("--since", foreign))
  writeFileSync(join(previous, "f", oldTail), "[]")
  check("a changed part of the previous catalogue prevents comparison", refused(...since))

  put(dock, owner, { kind: "library", by: owner.id, name: "New labels", number: 8,
    items: [bayou, amber, zinc, { ...night, title: "New title" }] })
  const renamed = browse("--since", future)
  check("a new edition of the catalogue with only metadata, ordering and duplicate edits adds no releases",
    renamed.total === 0 && renamed.items.length === 0 && renamed.added === 0 && renamed.removed === 0 &&
    renamed.unchanged === 4 && renamed.next === null)
} finally {
  rmSync(root, { recursive: true, force: true })
}
