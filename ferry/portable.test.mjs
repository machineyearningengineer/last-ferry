// node ferry/portable.test.mjs. A public chapter identifier and a private invitation travel separately.
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { fromCbz } from "../prototype/cbz.mjs"
import { link, webLink } from "../prototype/link.mjs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, sha } from "../prototype/pack.mjs"
import { keyOf, link as invited } from "./invited.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-portable-"))
const books = who => join(root, who), data = who => join(root, who + "-data")
const args = who => [books(who), "--data", data(who)]
const source = new Map()
let token
function privateCheck(bytes) {
  assert(!bytes.includes(token) && !bytes.includes("invite="), "invitation appeared outside the private home")
}
function run(who, command, status = 0) {
  mkdirSync(books(who), { recursive: true })
  const p = spawnSync(ferry, [...command, ...args(who), "--json"], { cwd: root, encoding: "utf8", timeout: 20000 })
  privateCheck(p.stdout)
  privateCheck(p.stderr)
  assert.equal(p.status, status, who + " " + command[0] + " exit status")
  return status === 0 ? JSON.parse(p.stdout) : p.stderr + p.stdout
}
const copy = (url, ...more) => ["copy", url, "--keep-free", "0", ...more]
const queue = who => run(who, ["coming"]).coming
function archives(who) {
  const files = readdirSync(books(who), { recursive: true, withFileTypes: true })
    .filter(f => f.isFile()).map(f => join(f.parentPath, f.name))
  for (const path of files) privateCheck(readFileSync(path))
  return files.filter(file => file.endsWith(".cbz"))
}
async function saved(who, expected) {
  const files = archives(who)
  assert.equal(files.length, expected.length)
  const remaining = new Set(expected.map(it => it.release))
  for (const path of files) {
    const book = await fromCbz(readFileSync(path))
    const item = expected.find(it => it.release === book.release.print)
    assert(item && remaining.delete(book.release.print))
    assert.equal(book.release.by, item.from)
    assert.equal(book.missing, 0)
    assert.deepEqual(book.pages.map(p => p.bytes), source.get(item.series))
  }
  assert.equal(remaining.size, 0)
}

async function check(via) {
  assert.equal(new URL(via).hostname, "127.0.0.1")
  token = new URL(via).searchParams.get("invite")
  assert(token)
  const key = keyOf(via), route = ["--via", via]
  const list = run("browser", ["catalogue", key, join(root, "list"), "--from", via])
  assert.equal(list.items.length, 3)
  assert(list.items.every(it => it.from === key))
  const [one, two, three] = list.items
  const exact = (item, page) => link({ key, release: item.release, page })
  const second = exact(two, sha(source.get(two.series)[1]))
  const wrong = newKey().id, wrongPage = exact(two, sha(source.get(one.series)[1]))
  for (const [who, url, reason, ...flags] of [
    ["wrong-page", wrongPage, /page isn.t in this release/i, "--later"],
    ["unknown-release", link({ key, release: "0".repeat(64) }), /list that release/i],
    ["wrong-shelf", link({ key: wrong }), /another shelf/i],
    ["wrong-signer", link({ key: wrong, release: two.release }), /list that release/i],
    ["opened", second, /whole shelf/i, "--opened"],
  ]) {
    assert.match(run(who, copy(url, ...route, ...flags), 2), reason)
    assert.deepEqual(queue(who), [])
    assert.deepEqual(archives(who), [])
    assert.deepEqual(run(who, ["shelf"]).works, [])
  }
  console.log("ok  wrong page, release, signer, shelf and exact --opened leave no queued or listed chapters")

  const first = run("reader", copy(second, ...route))
  assert.equal(first.copied, 1)
  assert.equal(first.release, two.release)
  assert.equal(first.page, 2)
  assert.equal(first.bytes_fetched, source.get(two.series).reduce((total, bytes) => total + bytes.length, 0))
  assert.deepEqual(queue("reader"), [])
  await saved("reader", [two])
  console.log("ok  a page fingerprint selects page two of just the named signed chapter")

  assert.match(run("reader", copy(wrongPage), 2), /page isn.t in this release/i)
  assert.deepEqual(queue("reader"), [])
  const next = run("reader", copy(exact(three)))
  assert.equal(next.copied, 1)
  assert.equal(next.release, three.release)
  await saved("reader", [two, three])
  console.log("ok  a fresh process finds the previously invited source without --via")

  const later = run("waiting", copy(exact(one), ...route, "--later"))
  assert.equal(later.queued, 1)
  assert.equal(later.copied, 0)
  const pending = queue("waiting")
  assert.deepEqual(pending.map(n => n.release), [one.release])
  assert.deepEqual(archives("waiting"), [])
  const now = run("waiting", copy(second, ...route))
  assert.equal(now.copied, 1)
  assert.equal(now.page, 2)
  assert.deepEqual(queue("waiting"), pending)
  await saved("waiting", [two])
  assert.equal(run("waiting", ["resume", "--keep-free", "0"]).copied, 1)
  assert.deepEqual(queue("waiting"), [])
  await saved("waiting", [one, two])
  console.log("ok  an exact copy leaves an unrelated queued release intact until explicit resume")

  // A valid list for another chapter by the same author is still the wrong release.
  run("changed", copy(exact(one), ...route, "--later"))
  run("other", copy(exact(two), ...route, "--later"))
  const manifest = (who, item) => join(books(who), ".ferry-coming", item.release, "list.json")
  writeFileSync(manifest("changed", one), readFileSync(manifest("other", two)))
  run("changed", ["resume", "--keep-free", "0"], 2)
  assert.deepEqual(archives("changed"), [])
  assert.equal(run("changed", copy(exact(one), ...route)).copied, 1)
  await saved("changed", [one])
  console.log("ok  a queued release must still match its fingerprint when fetched")

  const whole = run("all", copy(link({ key }), ...route))
  assert.equal(whole.copied, 3)
  await saved("all", list.items)
  console.log("ok  the publisher link alone selects the whole shelf and no output or book carries the invitation")
  return { second, two, wrong, wrongPage }
}

function offlinePages(who, { two, wrong, wrongPage }) {
  const { from: key, release, series } = two
  const prints = source.get(series).map(sha)
  run(who, ["read", release, "--page", "1"])
  const pages = (id, ...flags) => run(who, ["pages", id, ...flags])
  const shared = pages(release, "--portable")
  assert.equal(shared.portable, link({ key, release }))
  assert.deepEqual(shared.pages.map(p => p.print), prints)
  assert.deepEqual(shared.pages.map(p => p.portable), prints.map(page => link({ key, release, page })))
  assert.equal(pages(shared.portable).release, release)
  for (const [i, page] of prints.entries()) {
    const target = pages(shared.pages[i].portable)
    assert.equal(target.release, release)
    assert.equal(target.target_page, i + 1)
    assert.equal(target.page, 1)
    assert.equal(target.pages[target.target_page - 1].print, page)
  }
  const wrapped = pages(webLink("https://reader.invalid/", { key, release, page: prints[1] }))
  assert.equal(wrapped.target_page, 2)
  assert.equal(wrapped.page, 1)
  assert.match(run(who, ["pages", link({ key: wrong, release })], 2), /publisher didn.t sign/i)
  assert.match(run(who, ["pages", wrongPage], 2), /page isn.t in this release/i)
  assert.match(run(who, ["pages", link({ key })], 2), /one exact release/i)
  const plain = pages(release)
  assert.equal(plain.page, 1)
  assert.equal(plain.portable, undefined)
  assert(plain.pages.every(p => p.portable === undefined))
  console.log("ok  " + who + " makes and opens chapter and page links offline without moving saved progress")
}

try {
  for (const series of ["Orchard", "Night Garden", "Low Tide"]) {
    const pages = [1, 2, 3].map(n => Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"),
      Buffer.alloc(1024), Buffer.from(series + n)]))
    source.set(series, pages)
    mkdirSync(join(books("publisher"), series), { recursive: true })
    writeFileSync(join(books("publisher"), series, "Chapter 1.cbz"), zip(pages.map((b, i) => [i + 1 + ".png", b])))
  }
  const publisher = spawn(ferry, ["share", "--port", "0", ...args("publisher")], { cwd: root })
  const closed = once(publisher, "close")
  let timer, repeat
  try {
    const via = await Promise.race([
      invited(ferry, publisher, books("publisher"), data("publisher")),
      closed.then(() => { throw Error("Publisher stopped early") }),
      new Promise((_, reject) => { timer = setTimeout(() => reject(Error("Publisher did not start")), 20000) }),
    ])
    clearTimeout(timer)
    repeat = await check(via)
  } finally {
    clearTimeout(timer)
    publisher.kill("SIGKILL")
    await closed
  }
  const local = run("reader", copy(repeat.second))
  assert.equal(local.already_had, 1)
  assert.equal(local.copied, 0)
  assert.equal(local.release, repeat.two.release)
  assert.equal(local.page, 2)
  console.log("ok  after the publisher leaves the exact link resolves locally at the same page")
  for (const who of ["publisher", "reader"]) offlinePages(who, repeat)
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
