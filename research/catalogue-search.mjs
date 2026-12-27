// Publish with the independent JavaScript implementation. Search only the folders the reader names.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-catalogue-search-"))
const books = join(root, "Books"), home = join(root, "Home"), club = join(root, "Club")
const sources = join(club, "sources.json")
const check = (label, condition) => { assert.ok(condition, label); console.log("ok  " + label) }
function shelf(name) {
  const key = newKey(), dir = join(club, name)
  mkdirSync(join(dir, "f"), { recursive: true })
  const publish = (number, items, extra = []) => {
    const bytes = JSON.stringify(extra), print = sha(bytes)
    if (extra.length) writeFileSync(join(dir, "f", print), bytes)
    return put(dir, key, { kind: "library", by: key.id, name, number, items, ...(extra.length && { parts: [print] }) })
  }
  return { by: key.id, dir, notice: join(dir, "by", key.id + ".json"), publish, source: { by: key.id, path: name } }
}
function run(main, records, ...args) {
  writeFileSync(sources, JSON.stringify(records))
  const r = spawnSync(ferry, ["catalogue", main.by, main.dir, books, "--also", sources, "--data", home, "--json", ...args],
    { encoding: "utf8", timeout: 15000 })
  if (r.error) throw r.error
  assert.ok(r.status === 0 || r.status === 2, r.stderr)
  return r
}
const ids = r => r.items.map(item => item.release)
try {
  mkdirSync(books)
  const main = shelf("Town"), east = shelf("East"), west = shelf("West")
  const page = readFileSync(new URL("../ferry/page.jpg", import.meta.url))
  const [shared, sameName, alias, last] = ["Night Ferry", "Night Ferry", "Crossing", "Night Watch"].map(title => {
    const author = newKey()
    const release = pack(join(root, "Authors"), author, { number: 1, title, pages: [{ bytes: page, type: "image/jpeg" }], docks: [] })
    return { from: author.id, release, title }
  })
  const primary = main.publish(1, [shared, alias])
  const pinned = east.publish(1, [{ ...shared, title: "Night crossing" }, sameName],
    [{ ...alias, title: "Night passage" }, shared])
  const tail = [{ ...alias, title: "Night boat" }, last]
  const westItems = [{ ...shared, title: "Night launch" }]
  west.publish(1, westItems, tail)
  const extras = [{ ...east.source, expect: pinned }, { by: west.by, path: west.dir }]
  function search(records, ...args) {
    const r = run(main, records, ...args)
    assert.equal(r.status, 0, r.stderr)
    return JSON.parse(r.stdout)
  }
  const refused = (records, ...args) => run(main, records, ...args).status === 2
  const words = ["--words", "nIgHt"]
  const all = search(extras, ...words, "--expect", primary)
  assert.deepEqual(ids(all), [shared.release, sameName.release, alias.release, last.release])
  check("three selected catalogues keep source order and retain different releases with identical titles",
    all.total === 4 && all.next === null && all.items[0].title === all.items[1].title)
  assert.deepEqual(all.items[0].shelves, [main.by, east.by, west.by])
  check("duplicate listings add shelf keys once and retain the original publisher",
    all.items[0].from === shared.from && all.items[0].title === shared.title)
  assert.deepEqual(all.items[2].shelves, [east.by, west.by])
  check("the first matching entry supplies the title even when the main shelf has a different label",
    all.items[2].title === "Night passage")
  const reversed = search([...extras].reverse(), ...words)
  assert.deepEqual(ids(reversed), [shared.release, alias.release, last.release, sameName.release])
  check("changing the selected order changes which matching label comes first", reversed.items[1].title === "Night boat")
  const first = search(extras, ...words, "--most", "2")
  const second = search(extras, ...words, "--most", "2", "--skip", String(first.next))
  assert.deepEqual([...first.items, ...second.items], all.items)
  check("pagination follows merging and retains matches from later shelves",
    first.next === 2 && second.next === null && first.total === 4 && second.total === 4)
  const empty = search(extras, "--words", "nowhere")
  check("a search with no matches is complete", empty.total === 0 && empty.items.length === 0 && empty.next === null)
  const selected = search([extras[0]], ...words)
  check("a neighbouring catalogue is not searched unless selected", selected.total === 3 && !ids(selected).includes(last.release))

  check("the main key cannot appear again in the source file", refused([main.source]))
  check("the same additional key cannot appear under two paths", refused([extras[0], { by: east.by, path: east.dir }]))
  check("both main and additional list expectations are checked",
    refused(extras, "--expect", pinned) && refused([{ ...east.source, expect: primary }]))
  const wrong = newKey()
  copyFileSync(east.notice, join(east.dir, "by", wrong.id + ".json"))
  check("a renamed notice cannot substitute for the selected publisher", refused([{ by: wrong.id, path: east.dir }]))
  const part = join(west.dir, "f", sha(JSON.stringify(tail)))
  const primaryNotice = readFileSync(main.notice)
  main.publish(2, [shared, alias])
  writeFileSync(part, "[]")
  check("a changed part on the last shelf stops even a one-row result", refused(extras, ...words, "--most", "1"))
  writeFileSync(part, JSON.stringify(tail))
  writeFileSync(main.notice, primaryNotice)
  check("a failed multi-shelf read does not advance the main version", search(extras, ...words).total === 4)
  const original = readFileSync(west.notice)
  west.publish(2, westItems, tail)
  assert.deepEqual(ids(search(extras, ...words)), ids(all))
  writeFileSync(west.notice, original)
  check("an older notice on an additional shelf is refused across restarts", refused(extras))
  check("an empty selection or unknown source option is refused", refused([]) && refused([{ ...east.source, typo: pinned }]))
  const many = Array.from({ length: 32 }, (_, i) => {
    const entry = shelf("Local-" + i)
    entry.publish(1, [shared])
    return entry.source
  })
  const full = search(many.slice(0, 31), ...words)
  check("the main shelf and 31 more can agree on one release", full.total === 1 && full.items[0].shelves.length === 32)
  check("a 32nd additional shelf is refused", refused(many))
  for (const flags of [["--from", "offline"], ["--saved"], ["--since", main.dir], ["--wait", "1"]]) {
    const r = run(main, [extras[0]], ...flags)
    check("--also refuses " + flags[0], r.status === 2 && (r.stderr + r.stdout).includes("--also"))
  }
  check("browsing has not copied any comics", readdirSync(books).length === 0)
} finally {
  rmSync(root, { recursive: true, force: true })
}
