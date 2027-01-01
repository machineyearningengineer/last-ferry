// node ferry/catalogue.test.mjs. Only the catalogue folder travels between homes.
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { share } from "../prototype/library.mjs"
import { signed } from "../prototype/ferry.js"
import { zip } from "../prototype/onefile.mjs"
import { newKey, sha } from "../prototype/pack.mjs"
import { keyOf, link as invited } from "./invited.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-catalogue-"))
const books = who => join(root, who), data = who => join(root, who + "-data")
const secret = "Private Orchard", marker = "TEST_PAGE_CONTENT_ONLY"
const other = newKey().id, pin = "a".repeat(64)
const args = who => [books(who), "--data", data(who)]
function run(who, command, status = 0) {
  mkdirSync(books(who), { recursive: true })
  const r = spawnSync(ferry, [...command, ...args(who), "--json"], { cwd: root, encoding: "utf8", timeout: 30000 })
  // Never print the command or invitation on failure.
  assert.equal(r.status, status, who + " " + command[0] + " exit status")
  return status === 0 ? JSON.parse(r.stdout) : r.stderr + r.stdout
}
function put(series, n) {
  const dir = join(books("owner"), series)
  mkdirSync(dir, { recursive: true })
  const page = Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"),
    Buffer.alloc(512), Buffer.from(marker + series + n)])
  writeFileSync(join(dir, "Chapter " + n + ".cbz"), zip([["1.png", page]]))
}
const catalogue = (by, dir, ...extra) => ["catalogue", by, dir, ...extra]
const blob = (dir, hash) => join(dir, "f", hash)
function changes(page, total = 2) {
  assert.deepEqual([page.added, page.removed, page.unchanged, page.total], [2, 1, 256, total])
}
async function capture(dir, count, baseline) {
  const p = spawn(ferry, ["share", "--port", "0", ...args("owner")], { cwd: root })
  const done = once(p, "close")
  let timer
  try {
    const link = await Promise.race([
      invited(ferry, p, books("owner"), data("owner")),
      done.then(() => { throw Error("Publisher stopped early") }),
      new Promise((_, reject) => { timer = setTimeout(() => reject(Error("Publisher did not start")), 20000) }),
    ])
    clearTimeout(timer)
    const by = keyOf(link), token = new URL(link).searchParams.get("invite")
    assert(token && new URL(link).hostname === "127.0.0.1")
    const cmd = catalogue(by, dir, "--from", link)
    assert(run("collector", catalogue(other, dir, "--from", link), 2).includes("link names another shelf"))
    assert(!existsSync(dir))
    assert(run("collector", [...cmd, "--saved"], 2).includes("either --saved or --from"))
    assert(!existsSync(dir))
    const got = run("collector", cmd)
    assert.equal(got.by, by)
    assert.equal(got.total, count)
    const latestPath = join(dir, "by", by + ".json")
    const original = readFileSync(latestPath)
    assert(run("collector", cmd, 2).includes("new folder"))
    assert(readFileSync(latestPath).equals(original))
    assert.deepEqual(readdirSync(dir).sort(), ["by", "f"])
    assert.deepEqual(readdirSync(join(dir, "by")), [by + ".json"])
    const library = await signed(readFileSync(blob(dir, got.list)), by)
    assert.equal(library.number, got.number)
    assert.equal(library.name, got.name)
    assert(library.parts?.length > 0)
    const hashes = [got.list, ...library.parts]
    assert.deepEqual(readdirSync(join(dir, "f")).sort(), hashes.sort())
    const check = bytes => {
      for (const value of [secret, marker, token, "invite=", "ferry://"]) assert(!bytes.includes(value), "unexpected private content")
    }
    check(original)
    check(JSON.stringify(got))
    for (const hash of hashes) {
      const raw = readFileSync(blob(dir, hash))
      assert.equal(sha(raw), hash)
      check(raw)
    }
    assert.deepEqual(readdirSync(books("collector")), [])
    if (baseline) {
      const out = join(root, "changes")
      const fetch = (folder, since, wait) => catalogue(by, folder, "--from", link, "--since", since, "--wait", wait)
      assert.match(run("collector", fetch(out, baseline, "301"), 2), /300/)
      assert(!existsSync(out))
      const delta = run("collector", fetch(out, baseline, "300"))
      changes(delta)
      assert.deepEqual(delta.items.map(it => it.series).sort(), ["Afterword", "Epilogue"])
      assert.deepEqual(run("offline", catalogue(by, out)), got)
      const started = performance.now()
      const same = run("collector", fetch(join(root, "unchanged"), dir, "1"))
      assert(performance.now() - started >= 900, "an unchanged shelf should wait for the requested second")
      assert.deepEqual([same.added, same.removed, same.unchanged, same.total, same.items, same.next], [0, 0, count, 0, [], null])
      assert.deepEqual(run("offline", catalogue(by, join(root, "unchanged"))), got)
      console.log("ok  waiting for shelf changes returns only additions and saves the complete catalogue")
      run("keeper", ["copy", link, "--opened", "--keep-free", "0"])
    }
    return { got, part: library.parts[0] }
  } finally {
    clearTimeout(timer)
    p.kill("SIGKILL")
    await done
  }
}

try {
  const firstKey = newKey(), otherKey = newKey(), firstDir = join(root, "first"), extra = join(root, "also.json")
  const item = (title, series, label) => ({ title, series, label, from: firstKey.id, release: sha(title) })
  const night = item("Night Garden"), kana = item("Moon", "さくら"), copy = item("Second", "さくら")
  share(firstDir, firstKey, { name: "First", number: 1, items: [night, kana, item("Morning", "Sea", "Blue Hour")] })
  share(join(root, "other"), otherKey, { name: "Other", number: 1, items: [kana, copy, item("Night Gardne")] })
  writeFileSync(extra, JSON.stringify([{ by: otherKey.id, path: "other" }]))
  const search = (words, ...opts) => run("search", catalogue(firstKey.id, firstDir, "--words", words, ...opts))
  // One key in 4,096 begins like an option. It's still a key.
  let dashed = newKey()
  while (!dashed.id.startsWith("--")) dashed = newKey()
  share(join(root, "dashed"), dashed, { name: "Dashed", number: 1, items: [{ title: "Dashes", series: "Dashes", from: dashed.id, release: sha("Dashes") }] })
  assert.equal(run("search", catalogue(dashed.id, join(root, "dashed"), "--words", "dashes")).items[0].title, "Dashes")
  console.log("ok  a shelf whose key begins with two dashes is read like any other")
  const both = (words, ...opts) => search(words, "--also", extra, ...opts)
  const titles = found => found.items.map(i => i.title)
  assert.deepEqual(titles(search("garden night")), ["Night Garden"])
  assert.deepEqual(titles(search("nigth garden")), ["Night Garden"])
  assert.deepEqual(titles(search("Hour Blue")), ["Morning"])
  assert.deepEqual(titles(search("sakrua")), ["Moon"])
  assert.deepEqual(titles(both("night gardne")), ["Night Gardne"])
  assert.deepEqual(titles(both("sakura")), ["Moon", "Second"])
  const guess = both("sakkura", "--most", "1")
  assert.equal(guess.guess, true)
  assert.equal(both("night gardne").guess, undefined)
  assert.equal(guess.total, 2)
  assert.equal(guess.next, 1)
  assert.deepEqual(guess.items[0].shelves, [firstKey.id, otherKey.id])
  assert.deepEqual(titles(both("sakkura", "--skip", "1")), ["Second"])
  // Compare every adjacent swap with the real library index, using the same original series name.
  const library = join(books("search"), "さくら")
  mkdirSync(library, { recursive: true })
  writeFileSync(join(library, "1.cbz"), zip([["1.png", Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex")]]))
  run("search", ["look"])
  for (let i = 0; i < 5; i++) {
    const letters = [..."sakura"]
    letters.splice(i, 2, letters[i + 1], letters[i])
    const words = letters.join(""), found = run("search", ["find", words]), page = search(words)
    assert.deepEqual(found.series.map(s => s.title), ["さくら"], words)
    assert.deepEqual(page.items.map(it => it.series), ["さくら"], words)
    assert.equal(page.guess, found.guess, words)
  }
  console.log("ok  words, labels, readings and typos across signed catalogues retain exact matches and page boundaries")

  // Over 256 public entries forces the publisher to send separate list parts.
  for (let i = 1; i <= 255; i++) put("Crossing", i)
  put("Northbound", 1)
  put("Northbound", 2)
  put(secret, 1)
  run("owner", ["look"])
  const hidden = run("owner", ["series"]).series.find(s => s.title === secret)
  assert(hidden)
  run("owner", ["private", hidden.id])
  const old = join(root, "old"), latest = join(root, "latest-copy"), handoff = join(root, "handoff")
  const { got: first } = await capture(old, 257)
  rmSync(join(books("owner"), "Crossing", "Chapter 255.cbz"))
  put("Afterword", 1)
  put("Epilogue", 1)
  const { got, part } = await capture(latest, 258, old)
  assert(got.number > first.number && got.by === first.by && got.list !== first.list)
  console.log("ok  only signed catalogue metadata travels, with no private titles, pages or invitation")
  console.log("ok  a mismatched source key and reuse of an existing folder are refused")

  cpSync(latest, handoff, { recursive: true })
  for (const dir of [latest, books("owner"), data("owner"), books("collector"), data("collector")]) renameSync(dir, dir + "-off")
  const read = (...opts) => run("reader", catalogue(got.by, handoff, ...opts))
  assert.deepEqual(read("--expect", got.list), got)
  const saved = join(root, "saved")
  assert.match(run("keeper", catalogue(got.by, saved, "--saved", "--since", old, "--wait", "1"), 2), /wait|from/i)
  assert(!existsSync(saved))
  assert.deepEqual(run("keeper", catalogue(got.by, saved, "--saved")), got)
  assert.deepEqual(run("recipient", catalogue(got.by, saved, "--expect", got.list)), got)
  for (const path of readdirSync(handoff, { recursive: true }).filter(name => !["by", "f"].includes(name))) {
    assert(readFileSync(join(saved, path)).equals(readFileSync(join(handoff, path))))
  }
  assert.deepEqual(readdirSync(saved, { recursive: true }).sort(), readdirSync(handoff, { recursive: true }).sort())
  console.log("ok  an independent reader exports identical metadata from its cache offline, and --saved excludes --from")
  const filtered = read("--words", "orthbou")
  assert.equal(filtered.total, 2)
  assert.equal(filtered.items.length, 2)
  assert(filtered.items.every(it => it.series === "Northbound"))
  assert.equal(filtered.next, null)
  console.log("ok  after the publisher disappears a fresh reader can check the pinned catalogue and search it")

  const all = []
  let skip = 0
  do {
    const page = read("--most", "37", "--skip", String(skip))
    assert.equal(page.items.length, Math.min(37, got.total - skip))
    all.push(...page.items)
    assert.equal(page.next, all.length < got.total ? all.length : null)
    skip = page.next
  } while (skip !== null)
  assert.equal(new Set(all.map(it => it.release)).size, got.total)
  assert(all.every(it => it.from === got.by))
  assert.deepEqual(all.slice(0, got.items.length), got.items)
  assert.deepEqual(readdirSync(books("reader")), [])
  console.log("ok  all 258 releases are listed once across page boundaries, without downloading chapters")

  const before = run("baseline", catalogue(got.by, old, "--most", "500"))
  const prior = new Set(before.items.map(it => it.release))
  assert.equal(prior.size, 257)
  const added = all.filter(it => !prior.has(it.release))
  assert.equal(added.length, 2)
  const delta = read("--since", old)
  changes(delta)
  assert.deepEqual(delta.items, added)
  const page = read("--since", old, "--most", "1")
  changes(page)
  assert.equal(page.next, 1)
  const tail = read("--since", old, "--most", "1", "--skip", "1")
  assert.equal(tail.next, null)
  assert.deepEqual([...page.items, ...tail.items], added)
  const one = read("--since", old, "--words", "pilogu")
  changes(one, 1)
  assert.deepEqual(one.items, added.filter(it => it.series === "Epilogue"))
  const none = read("--since", old, "--words", "Northbound")
  changes(none, 0)
  assert.deepEqual(none.items, [])
  const bad = join(root, "bad-baseline")
  cpSync(old, bad, { recursive: true })
  const firstList = await signed(readFileSync(blob(old, first.list)), got.by)
  writeFileSync(blob(bad, firstList.parts[0]), "changed")
  assert.match(run("baseline-reader", catalogue(got.by, handoff, "--since", bad), 2), /changed on the way/i)
  console.log("ok  offline changes verify the baseline and count additions before search and pagination")

  // A wrong key must fail verification even when the file has the expected name.
  const relabelled = join(root, "relabelled")
  cpSync(handoff, relabelled, { recursive: true })
  renameSync(join(relabelled, "by", got.by + ".json"), join(relabelled, "by", other + ".json"))
  assert.match(run("wrong-key", catalogue(other, relabelled), 2), /not signed by this publisher/i)
  assert.match(run("wrong-pin", catalogue(got.by, handoff, "--expect", pin), 2), /expected list/i)
  for (const [label, path] of [["latest", join("by", got.by + ".json")], ["list", join("f", got.list)], ["part", join("f", part)]]) {
    const dir = join(root, "changed-" + label)
    cpSync(handoff, dir, { recursive: true })
    const file = join(dir, path), bytes = readFileSync(file)
    bytes[Math.floor(bytes.length / 2)] ^= 1
    writeFileSync(file, bytes)
    assert.match(run("reader-" + label, catalogue(got.by, dir), 2), label === "latest" ? /not signed by this publisher/i : /changed on the way/i)
  }
  console.log("ok  a wrong publisher, wrong pin and changed latest, list or part are refused")

  assert.deepEqual(run("newcomer", catalogue(got.by, old)), first)
  assert.match(run("reader", catalogue(got.by, old), 2), /already seen a newer/i)
  assert.deepEqual(read(), got)
  console.log("ok  an older valid catalogue cannot replace one the reader has seen")
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
