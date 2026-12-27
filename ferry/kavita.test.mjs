// Opt-in profile, no real credentials. Plain HTTP is for these two disposable loopback listeners only.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { zip } from "../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const profile = "opds:kavita-atom:0", key = randomBytes(24).toString("hex")
const xml = name => readFileSync(new URL("../spec/integrations/" + name + ".xml", import.meta.url), "utf8").replaceAll("EXAMPLE_KEY", key)
const journey = JSON.parse(readFileSync(new URL("../spec/integrations/journey.json", import.meta.url), "utf8"))
assert.equal(journey.profile, profile)
const observed = new Set()
const catalogue = xml("catalogue"), series = xml("series")
const image = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64")
const comic = zip([1, 2, 3, 4].map(n => [n + ".png", Buffer.concat([image, randomBytes(900)])]))
const root = mkdtempSync(join(tmpdir(), "ferry-kavita-")), books = join(root, "Books"), home = join(root, "Data")
const base = "/books/api/opds/" + key, chapter = base + "/series/4"
const archive = chapter + "/volume/5/chapter/6/download/a.cbz", ids = { libraryId: 3, seriesId: 4, volumeId: 5, chapterId: 6 }
let front = catalogue, inside = series, redirect = "", requests = 0, leaks = 0, reads = 0, archives = 0, page = 0
const writes = [], pictures = []
const listen = async server => {
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve))
  return "http://127.0.0.1:" + server.address().port
}
const other = createServer((_, res) => { leaks++; res.end() })
const server = createServer(async (req, res) => {
  requests++
  const url = new URL(req.url, origin)
  const target = req.url.replaceAll(key, "EXAMPLE_KEY")
  const contract = journey.requests.find(r => r.path === target && r.method === req.method)
  if (contract && url.pathname !== redirect) {
    const includes = Object.entries(contract.headers ?? {}).every(([name, value]) =>
      req.headers[name] === value.replaceAll("EXAMPLE_KEY", key))
    if (includes) observed.add(target)
  }
  const finish = (type, body) => { res.writeHead(200, { "content-type": type }); res.end(body) }
  const path = url.pathname
  if (req.headers.authorization || (path.startsWith(base) && req.headers["x-api-key"])) leaks++
  if (path === redirect) {
    res.writeHead(307, { location: path === base ? foreign + base : base + "/image?pageNumber=99" })
    return res.end()
  }
  if (req.method === "GET") {
    if (path === base && url.search === "?page=2") return finish("application/atom+xml", front.replace(/<link rel="next"[^>]+>/, ""))
    if (path === base) return finish("application/atom+xml", front)
    if (path === chapter) return finish("application/atom+xml", inside)
    if (path === archive) {
      archives++
      if (url.search !== "?markAsRead=false") page = 99
      return finish("application/x-cbz", comic)
    }
    if (path === base + "/image") {
      const flags = [...url.searchParams].filter(([k]) => k.toLowerCase() === "saveprogress")
      if (JSON.stringify(flags) !== '[["saveProgress","false"]]') page = 99
      pictures.push(url.searchParams.get("pageNumber"))
      return finish("image/png", image)
    }
  }
  if (req.headers["x-api-key"] === key) {
    if (req.method === "GET" && req.url === "/books/api/Reader/get-progress?chapterId=6") {
      reads++
      return finish("application/json", JSON.stringify({ ...ids, pageNum: page }))
    }
    if (req.method === "POST" && req.url === "/books/api/Reader/progress") {
      let body = ""
      for await (const chunk of req) body += chunk
      writes.push(JSON.parse(body))
      page = writes.at(-1).pageNum
      return finish("application/json", "true")
    }
  }
  leaks++
  res.writeHead(404)
  res.end()
})
let origin, foreign
async function ask(name, args = [], input = "", ok = true) {
  const child = spawn(ferry, [name, ...args, books, "--data", home, "--json"], { env: { ...process.env, HOME: root } })
  let out = "", err = ""
  child.stdin.on("error", () => {})
  child.stdin.end(input)
  child.stdout.on("data", d => out += d)
  child.stderr.on("data", d => err += d)
  const code = await new Promise(resolve => child.on("close", resolve))
  assert.ok(!(out + err).includes(key), "private link appeared in output")
  assert.equal(code === 0, ok, name + " returned an unexpected status")
  return ok ? JSON.parse(out) : null
}
try {
  mkdirSync(books)
  foreign = await listen(other)
  origin = await listen(server)
  const connect = (ok = true, value = profile, suffix = base) => ask("connect", ["--profile", value], origin + suffix + "\n", ok)
  await connect(false, "opds:kavita-atom:999")
  await connect(false, profile, "/api/opds/")
  await ask("connect", ["--profile", profile, "--user", "extra"], origin + base + "\n", false)
  assert.equal(requests, 0)
  redirect = base
  await connect(false)
  redirect = ""
  front = "<feed><title>Kavita</title></feed>"
  await connect(false)
  assert.deepEqual((await ask("browse")).servers, [])
  front = catalogue
  const serverID = (await connect()).at
  const browse = at => ask("browse", ["--at", at])
  const initial = await browse(serverID)
  const folder = initial.folders[0].at
  assert.equal((await browse(initial.next)).next, null)
  const listing = await browse(folder)
  const book = listing.books[0], ref = [listing.at, book.book]
  assert.equal(book.stream_pages, 4)
  assert.equal(book.progress, true)
  assert.deepEqual([archives, reads, page, pictures.length, writes.length, leaks], [0, 0, 0, 0, 0, 0])
  console.log("ok  Kavita profile is explicit. Connecting and browsing have only catalogue effects")
  for (const to of [foreign + chapter, origin.replace("http:", "https:") + chapter, base + "/image", base + "/../series/4"]) {
    front = catalogue.replaceAll(chapter, to)
    assert.equal((await browse(serverID)).folders.length, 0)
  }
  front = catalogue.replace(base + "?page=2", foreign + base + "?page=2")
  assert.equal((await browse(serverID)).next, null)
  front = catalogue
  inside = series.replace("Chapter 6", key)
  assert.equal((await browse(folder)).books.length, 0)
  inside = series.replace("image/png", "text/plain")
  await ask("browse", ["--at", folder], "", false)
  inside = series.replaceAll(archive, foreign + archive)
  assert.equal((await browse(folder)).books.length, 0)
  inside = series.replaceAll(base + "/image", foreign + base + "/image")
  assert.equal((await browse(folder)).books[0].stream_pages, null)
  inside = series.replaceAll("chapterId=6", "chapterId=6&amp;chapterId=7")
  assert.equal((await browse(folder)).books[0].progress, false)
  inside = series
  const picture = join(root, "sample")
  redirect = base + "/image"
  await ask("server-page", [...ref, picture], "", false)
  assert.equal(existsSync(picture + ".png"), false)
  assert.equal(pictures.length, 0)
  redirect = ""
  inside = series.replace("pageNumber={pageNumber}", "pageNumber={pageNumber}&amp;%73aveProgress=true&amp;SAVEPROGRESS=1")
  await ask("server-page", [...ref, picture, "--page", "3"])
  assert.deepEqual(readFileSync(picture + ".png"), image)
  assert.deepEqual(pictures, ["2"])
  assert.deepEqual([page, reads, archives, writes.length, leaks], [0, 0, 0, 0, 0])
  assert.equal((await ask("shelf")).works.length, 0)
  console.log("ok  Origin, route, ID and redirect checks. Streaming requests one page without a progress update")
  inside = series
  const keep = () => ask("keep", [listing.at, "--book", book.book])
  assert.equal((await keep()).kept, 1)
  assert.equal((await keep()).had, 1)
  assert.equal((await ask("shown")).private.length, 1)
  assert.deepEqual([page, reads, archives, writes.length, leaks], [0, 0, 1, 0, 0])
  const kept = (await ask("shelf")).works[0]
  page = 1
  await ask("read", [kept.release, "--page", "3"])
  assert.equal(reads, 0)
  assert.equal((await ask("server-progress", ref)).send, true)
  assert.equal(writes.length, 0)
  await ask("server-progress", [...ref, "--send"])
  await ask("server-progress", [...ref, "--send"])
  assert.deepEqual(writes, [journey.requests.find(r => r.effect === "progress.write").body])
  assert.deepEqual([...observed], journey.requests.map(r => r.path))
  assert.equal((await connect()).at, serverID)
  assert.equal((await browse(folder)).books[0].here, true)
  assert.equal(readdirSync(books, { recursive: true }).some(n => n.includes(key)), false)
  await ask("disconnect", [serverID])
  const before = requests
  await ask("browse", ["--at", listing.at], "", false)
  assert.equal((await ask("shelf")).works[0].page, 3)
  assert.deepEqual([requests, leaks], [before, 0])
  console.log("ok  Private keep, explicit progress transfer, reconnect and disconnect preserve local reading")
} finally {
  server.close()
  other.close()
  rmSync(root, { force: true, recursive: true })
}
