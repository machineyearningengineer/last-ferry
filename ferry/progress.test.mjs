// One real CLI, a disposable shelf and two loopback catalogues. Never use a configured server.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { readFileSync, realpathSync, existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(tmpdir() + "/ferry-progress-")
const key = randomBytes(16).toString("hex"), pass = randomBytes(12).toString("hex")
const basic = "Basic " + Buffer.from("reader:" + pass).toString("base64")
async function ask(folder, name, args = [], input = "", ok = true, json = true) {
  const p = spawn(ferry, [name, ...args, root + "/" + folder, "--data", root + "/" + folder + "-data", ...(json ? ["--json"] : [])], { env: { ...process.env, HOME: root } })
  let out = "", err = ""
  p.stdin.on("error", () => {})
  p.stdin.end(input)
  p.stdout.on("data", d => out += d)
  p.stderr.on("data", d => err += d)
  const code = await new Promise(resolve => p.on("close", resolve))
  assert.ok(![pass, key, basic].some(s => (out + err).includes(s)), "A secret appeared in a reply")
  assert.equal(code === 0, ok, name + " failed")
  return ok ? (json ? JSON.parse(out) : out) : null
}

async function check(kavita) {
  const name = kavita ? "Kavita" : "Komga"
  const api = "/books/api", top = kavita ? api + "/opds/" + key : "/books/opds/v1.2/catalog"
  const path = kavita ? top + "/series/4/volume/5/chapter/6/download/a.cbz" : "/books/opds/v1.2/books/AB6/file/a.cbz"
  const options = "MarkAsRead=True&markAsRead=1&markAsRead=true&bookmarkAsRead=true"
  const archive = path + "?" + options
  const image = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64")
  const images = []
  let archives = 0, archiveRequest
  const stream = kavita ? `<link rel="http://vaemendis.net/opds-pse/stream" href="${top}/image?seriesId=4&amp;volumeId=5&amp;chapterId=6&amp;libraryId=3&amp;pageNumber={pageNumber}" xmlns:p="http://vaemendis.net/opds-pse/ns" p:count="4" type="image/png"/>` : `<link rel="http://vaemendis.net/opds-pse/stream" type="image/png" href="/books/pages/{pageNumber}?w={maxWidth}" xmlns:p="http://vaemendis.net/opds-pse/ns" p:count="4"/>`
  const feed = `<feed xmlns="http://www.w3.org/2005/Atom"><title>${name}</title><entry><title>Harbour</title><link rel="http://opds-spec.org/acquisition" type="application/zip" href="${archive.replaceAll("&", "&amp;")}"/>${stream}</entry></feed>`
  let catalogue = feed
  const comic = zip([1, 2, 3, 4].map(n => [n + ".png", Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), randomBytes(800)])]))
  const read = kavita ? api + "/Reader/get-progress?chapterId=6" : api + "/v1/books/AB6"
  const write = kavita ? api + "/Reader/progress" : read + "/read-progress"
  const ids = { libraryId: 3, seriesId: 4, volumeId: 5, chapterId: 6 }
  let page = 2, ignoresOptOut = false, finished = false, redirect = false, wrong = false, requests = 0
  const writes = []
  const server = createServer(async (req, res) => {
    const pathOnly = req.url
    if (!kavita && req.headers.authorization !== basic) { res.writeHead(401); return res.end() }
    if (pathOnly === top) return res.end(catalogue)
    if (pathOnly.startsWith(path + "?")) { archives++; archiveRequest = pathOnly; return res.end(comic) }
    if (pathOnly.startsWith(top + "/image?") || pathOnly.startsWith("/books/pages/")) {
      images.push(pathOnly)
      // Kavita records the requested page by default, even without a separate progress request.
      if (kavita) {
        const fields = new URL(pathOnly, "http://localhost").searchParams
        if (ignoresOptOut || fields.get("saveProgress") !== "false") page = Number(fields.get("pageNumber"))
      }
      if (pathOnly.includes("pages/2?") || pathOnly.includes("pageNumber=2")) return res.end("<html>Sign in</html>")
      return res.end(image)
    }
    if (kavita && req.headers["x-api-key"] !== key) { res.writeHead(401); return res.end() }
    requests++
    if (redirect) { res.writeHead(307, { location: "/elsewhere" }); return res.end() }
    if (pathOnly === read && req.method === "GET") {
      const answer = kavita ? { ...ids, chapterId: wrong ? 7 : 6, pageNum: finished ? 4 : page - 1 }
        : { id: "AB6", media: { pagesCount: wrong ? 6 : 4 }, readProgress: { page, completed: finished } }
      return res.end(JSON.stringify(answer))
    }
    if (pathOnly === write && req.method === (kavita ? "POST" : "PATCH")) {
      let body = ""
      for await (const chunk of req) body += chunk
      writes.push(JSON.parse(body))
      if (!kavita) res.writeHead(204)
      return res.end(kavita ? "true" : "")
    }
    res.writeHead(404); res.end()
  })
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve))
  try {
    const address = "http://127.0.0.1:" + server.address().port + top
    const call = (...args) => ask(name, ...args)
    mkdirSync(root + "/" + name)
    await call("connect", ["--name", name, ...(kavita ? [] : ["--user", "reader", "--password"])], address + "\n" + (kavita ? "" : pass + "\n"))
    const list = await call("browse", ["--at", name])
    const hint = await call("browse", ["--at", name], "", true, false)
    assert.match(hint, /may change your saved place/i)
    const args = [list.at, list.books[0].book]
    // Saved IDs predate the query handling. They hashed a literal replacement, including substrings.
    const old = archive.replaceAll("markAsRead=true", "markAsRead=false")
    const identity = kavita ? old.replace(top, "~") : old
    const id = createHash("sha256").update(list.at.split(".")[0] + " " + identity).digest("hex").slice(0, 12)
    assert.equal(list.books[0].book, id)
    assert.equal(list.books[0].stream_pages, 4)
    const file = root + "/" + name + "-page"
    const one = await call("server-page", [...args, file, "--width", "900"])
    assert.equal(one.page, 1)
    assert.equal(one.pages, 4)
    assert.equal(one.file, realpathSync(file + ".png"))
    assert.deepEqual([one.type, one.wide, one.tall], ["image/png", 1, 1])
    assert.deepEqual(readFileSync(file + ".png"), image)
    await call("server-page", [...args, file + ".png"], "", false)
    await call("server-page", [...args, root + "/" + name + "/on-shelf"], "", false)
    await call("server-page", [...args, root + "/" + name + "-data/private"], "", false)
    for (const width of ["0", "16385"]) await call("server-page", [...args, file + "-bad", "--width", width], "", false)
    for (const n of ["0", "5"]) await call("server-page", [...args, file + "-bad", "--page", n], "", false)
    const last = await call("server-page", [...args, file + "-last.png", "--page", "4"])
    assert.equal(last.page, 4)
    assert.equal(last.file, realpathSync(file + "-last.png"))
    await call("server-page", [...args, file + "-bad", "--page", "3"], "", false)
    assert.equal(existsSync(file + "-bad.png"), false)
    assert.deepEqual(images, kavita
      ? [0, 3, 2].map(n => top + "/image?seriesId=4&volumeId=5&chapterId=6&libraryId=3&pageNumber=" + n + "&saveProgress=false")
      : ["/books/pages/0?w=900", "/books/pages/3?w=1600", "/books/pages/2?w=1600"])
    // Availability must agree with the current catalogue, even after browsing a working stream.
    for (const unavailable of [
      "", stream.replace('count="4"', 'count="0"'), stream.replace("{pageNumber}", "{unknown}"),
      stream.replace("{pageNumber}", "0#{pageNumber}"),
    ]) {
      catalogue = feed.replace(stream, unavailable)
      const changed = await call("browse", ["--at", name])
      assert.equal(changed.books[0].stream_pages, null, "This template cannot send a page number")
      await call("server-page", [...args, file + "-bad"], "", false)
    }
    catalogue = feed.replace('count="4"', 'count="1"')
    await call("server-page", [...args, file + "-bad", "--page", "2"], "", false)
    assert.equal(images.length, 3)
    assert.equal(existsSync(file + "-bad.png"), false)

    // Disable only the progress option. Preserve similarly named settings and the requested width.
    const flags = "&amp;" + options.replaceAll("&", "&amp;") + (kavita ? "&amp;SaveProgress=true&amp;save%50rogress=1" : "")
    catalogue = catalogue.replace(/(href="[^"]*\{pageNumber\}[^"]*)"/, '$1' + flags + '"')
    const single = await call("server-page", [...args, file + "-single", "--width", "16384"])
    assert.deepEqual([single.page, single.pages], [1, 1])
    assert.equal(images.length, 4)
    const query = new URL(images.at(-1), address).searchParams
    assert.equal(query.get("MarkAsRead"), "false")
    assert.deepEqual(query.getAll("markAsRead"), ["false", "false"])
    assert.equal(query.get("bookmarkAsRead"), "true")
    if (!kavita) {
      assert.equal(query.get("w"), "16384")
      assert.equal(query.has("saveProgress"), false)
    } else {
      assert.deepEqual([...query].filter(([k]) => k.toLowerCase() === "saveprogress"), [["saveProgress", "false"]])
      assert.equal(page, 2)
    }
    catalogue = feed
    assert.equal(archives, 0)
    assert.equal(requests, 0)
    assert.equal((await call("shelf")).works.length, 0)
    console.log("ok  " + name + " streams one picture within current page and width limits, without keeping or marking it read")
    if (kavita) {
      // An older or modified deployment can ignore the opt-out without changing the feed.
      ignoresOptOut = true
      await call("server-page", [...args, file + "-older", "--page", "1"])
      assert.equal(new URL(images.at(-1), address).searchParams.get("saveProgress"), "false")
      assert.equal(page, 0)
      assert.equal(writes.length, 0)
      ignoresOptOut = false
      page = 2
      console.log("ok  An image request can move a server bookmark even with the opt-out")
    }
    await call("server-progress", args, "", false)
    await call("keep", [list.at, "--book", list.books[0].book])
    assert.equal(archiveRequest, path + "?MarkAsRead=false&markAsRead=false&markAsRead=false&bookmarkAsRead=true")
    const kept = (await call("browse", ["--at", name])).books[0]
    assert.equal(kept.book, id)
    assert.equal(kept.here, true)
    assert.equal(kept.progress, true)
    assert.equal(requests, 0)
    const progress = (flag, ok) => call("server-progress", flag ? [...args, flag] : args, "", ok)
    assert.equal((await progress()).take, true)
    assert.equal((await progress("--send")).here, "Not started")
    assert.equal(writes.length, 0)
    assert.equal((await progress("--take")).here, "Page 2")
    const book = (await call("shelf")).works[0]
    assert.equal(book.page, 2)
    const beforePreview = { requests, archives }
    await call("server-page", [...args, file + "-preview", "--page", "4"])
    assert.equal((await call("shelf")).works[0].page, 2)
    assert.deepEqual({ requests, archives }, beforePreview)
    assert.equal(writes.length, 0)
    await call("read", [book.release, "--page", "3"])
    assert.equal((await progress("--take")).here, "Page 3")
    assert.equal(writes.length, 0)
    await progress("--send")
    assert.deepEqual(writes, [kavita ? { ...ids, pageNum: 2 } : { page: 3 }])
    wrong = true
    await progress("--send", false)
    wrong = false
    redirect = true
    const before = requests
    await progress("--send", false)
    assert.equal(requests, before + 1)
    redirect = false
    assert.equal(writes.length, 1)
    finished = true
    assert.equal((await progress("--take")).here, "Finished")
    finished = false
    await progress("--send")
    assert.deepEqual(writes[1], kavita ? { ...ids, pageNum: 4 } : { completed: true })
    console.log("ok  " + name + " compares, imports and exports only on request, with no rewind or redirect")
  } finally {
    server.close()
  }
}
try {
  const help = execFileSync(ferry, ["help", "server-page"], { encoding: "utf8", env: { ...process.env, HOME: root } })
  assert.match(help, /may change your saved place/i)
  assert.match(help, /Kavita/i)
  await check(false)
  await check(true)
} finally {
  rmSync(root, { recursive: true, force: true })
}
