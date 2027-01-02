// The publisher leaves, a reader invites a friend, then the reader leaves too.
// node ferry/survival.test.mjs. Each CLI call opens a new process on local test data.
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { createConnection, createServer } from "node:net"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { crc32, deflateSync } from "node:zlib"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { sha } from "../prototype/pack.mjs"
import { invite, keyOf, own } from "./invited.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-survival-"))
const books = who => join(root, who), data = who => join(root, who + "-data")
const args = who => [books(who), "--data", data(who)]
const run = (who, ...command) => {
  const p = spawnSync(ferry, [...command, ...args(who), "--json"], { encoding: "utf8", timeout: 30000, cwd: root })
  assert.equal(p.status, 0, who + " " + command[0] + " failed")
  return JSON.parse(p.stdout)
}

// A 32x48 RGB image, with each page a different colour.
function picture(n) {
  const uint = i => { const b = Buffer.alloc(4); b.writeUInt32BE(i); return b }
  const chunk = (name, bytes) => {
    const payload = Buffer.concat([Buffer.from(name), bytes])
    return Buffer.concat([uint(bytes.length), payload, uint(crc32(payload))])
  }
  const pixels = Buffer.alloc(48 * 97, n * 30)
  for (let i = 0; i < 48; i++) pixels[i * 97] = 0
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([uint(32), uint(48), Buffer.from([8, 2, 0, 0, 0])])),
    chunk("IDAT", deflateSync(pixels)), chunk("IEND", Buffer.alloc(0))])
}

// A temporary second route to the same server. It disappears between
// accepting the list and fetching pages. The publisher stays where it is.
async function loseRoute(link, host) {
  const sockets = new Set()
  const route = createServer(local => {
    const remote = createConnection({ host: "127.0.0.1", port: Number(new URL(link).port) })
    for (const socket of [local, remote]) {
      sockets.add(socket)
      socket.on("error", () => socket.destroy())
      socket.once("close", () => sockets.delete(socket))
    }
    local.pipe(remote).pipe(local)
  })
  route.listen(0, "127.0.0.1")
  await once(route, "listening")
  try {
    const via = link.replace(host, "127.0.0.1:" + route.address().port)
    const child = spawn(ferry, ["copy", via, "--fallback", host, "--later", "--keep-free", "0", ...args("lost"), "--json"],
      { timeout: 30000, cwd: root, stdio: ["ignore", "pipe", "ignore"] })
    let output = ""
    child.stdout.on("data", d => output += d)
    assert.equal((await once(child,"close"))[0], 0)
    const listed = JSON.parse(output)
    assert(listed.queued === 2 && !listed.fallback_used)
  } finally {
    for (const socket of sockets) socket.destroy()
    await new Promise(resolve => route.close(resolve))
  }
  assert.equal(run("lost", "resume", "--keep-free", "0").copied, 2)
  run("lost", "check")
  console.log("ok  a queued copy switches routes when the original address disappears before resume")
}

async function handOn(who, friend) {
  const p = spawn(ferry, ["share", "--port", "0", ...args(who)], { cwd: root })
  const closed = once(p, "close")
  let timer
  try {
    const host = await new Promise((resolve, reject) => {
      let said = ""
      timer = setTimeout(() => reject(Error("Ferry did not start")), 15000)
      closed.then(() => reject(Error("Ferry stopped before sharing")), reject)
      for (const out of [p.stdout, p.stderr]) out.on("data", bytes => {
        said += bytes
        const url = own(said)
        if (url) resolve(new URL(url).host)
      })
    })
    clearTimeout(timer)
    const link = await invite(ferry, books(who), data(who), host, friend)
    assert.equal(new URL(link).hostname, "127.0.0.1")
    if (who === "publisher") {
      await loseRoute(link, host)
      const down = createServer()
      down.listen(0, "127.0.0.1")
      await once(down, "listening")
      const unavailable = "127.0.0.1:" + down.address().port
      await new Promise(resolve => down.close(resolve))
      const old = link.replace(host, unavailable)
      assert.equal(run(friend, "copy", old, "--fallback", host, "--keep-free", "0").fallback_used, true)
      console.log("ok  an unreachable address falls back to the same invited shelf")
      const opened = run("listed", "copy", old, "--fallback", host, "--opened")
      assert(opened.fallback_used && opened.queued === 2)
      assert.equal(run("listed", "find", "Tide").series.length > 0, true)
      console.log("ok  listing only can reach the second address")
      const later = run("queued", "copy", old, "--fallback", host, "--later", "--keep-free", "0")
      assert(later.fallback_used && later.queued === 2)
      assert.equal(run("queued", "resume", "--keep-free", "0").copied, 2)
      console.log("ok  resuming uses the verified working address after restart")
      assert.equal(run("direct", "copy", link, "--fallback", unavailable, "--keep-free", "0").fallback_used, false)
      console.log("ok  a reachable primary address wins")
      for (const at of [host, "127.0.0.1:0", "http://" + host, "127.0.0.1"]) {
        const refused = spawnSync(ferry, ["copy", link, "--fallback", at, ...args("invalid")], { encoding: "utf8", timeout: 10000 })
        assert.equal(refused.status, 2)
        assert.match(refused.stderr, /different address and port/)
      }
      console.log("ok  malformed and repeated fallback addresses are refused")
    } else run(friend, "copy", link, "--keep-free", "0")
    return keyOf(link)
  } finally {
    clearTimeout(timer)
    p.kill("SIGKILL")
    await closed
  }
}

const source = new Map(), seals = new Map()
async function offline(who, publisher, position) {
  run(who, "check")
  const chapters = readdirSync(books(who), { recursive: true }).filter(f => f.endsWith(".cbz"))
  assert.equal(chapters.length, source.size)
  const remaining = new Map(source)
  for (const name of chapters) {
    const book = await fromCbz(readFileSync(join(books(who), name)))
    assert.equal(book.missing, 0)
    assert.equal(book.release.by, publisher)
    const release = book.release.print, original = remaining.get(book.pages[0].print)
    assert(original, "unexpected or duplicated chapter")
    remaining.delete(book.pages[0].print)
    assert.deepEqual(book.pages.map(p => p.bytes), original)
    if (who === "reader") seals.set(release, book.sealed)
    else assert(book.sealed.equals(seals.get(release)))
    const pages = () => run(who, "pages", release)
    const before = pages()
    assert.deepEqual(before.missing, [])
    assert.deepEqual(before.pages.map(p => p.print), original.map(sha))
    assert(before.pages.every(p => p.opens))
    assert.equal(before.page, null)
    run(who, "read", release, "--page", String(position))
    assert.equal(pages().page, position)
  }
  assert.equal(remaining.size, 0)
  assert.equal(seals.size, source.size)
  run(who, "check")
  console.log("ok  " + who + " reopened both signed chapters and all six pages offline, and kept its own position")
}

try {
  for (const who of ["publisher", "reader", "friend"]) mkdirSync(books(who))
  for (let i = 0; i < 2; i++) {
    const pages = [1, 2, 3].map(n => picture(i * 3 + n))
    source.set(sha(pages[0]), pages)
    writeFileSync(join(books("publisher"), "Tide " + (i + 1) + ".cbz"), zip(pages.map((b, j) => [j + 1 + ".png", b])))
  }
  const publisher = await handOn("publisher", "reader")
  renameSync(books("publisher"), books("publisher-off"))
  renameSync(data("publisher"), data("publisher-off"))
  await offline("reader", publisher, 2)
  // Only the reader can see a copy, until they choose to share it.
  const { private: kept } = run("reader", "shown")
  assert.equal(kept.length, source.size)
  for (const { id } of kept) run("reader", "private", id, "--off")
  const relay = await handOn("reader", "friend")
  assert.notEqual(relay, publisher)
  renameSync(books("reader"), books("reader-off"))
  renameSync(data("reader"), data("reader-off"))
  await offline("friend", publisher, 1)
  console.log("ok  the second invitation came from a different home and preserved the original publisher's signed bytes")
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
