// Independent loopback shelves. Only the release CLI reads from the local servers.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { execFile } from "node:child_process"
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fromCbz } from "../prototype/cbz.mjs"
import { link, webLink } from "../prototype/link.mjs"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-portable-"))
const check = (label, condition) => { assert.ok(condition, label); console.log("ok  " + label) }
const servers = new Set()
async function serve(dir, key) {
  const asked = []
  const server = createServer((req, res) => {
    asked.push(req.url)
    try {
      if (!/^\/(by\/[\w-]{43}\.json|f\/[a-f0-9]{64})$/.test(req.url)) throw Error()
      const body = readFileSync(join(dir, req.url))
      res.writeHead(200, { "content-length": body.length }).end(body)
    } catch {
      res.writeHead(404, { "content-length": 0 }).end()
    }
  })
  await new Promise((ok, no) => server.once("error", no).listen(0, "127.0.0.1", ok))
  const stop = () => new Promise(ok => {
    server.close(ok)
    server.closeAllConnections()
    servers.delete(stop)
  })
  servers.add(stop)
  const address = "127.0.0.1:" + server.address().port
  return { asked, stop, server, via: `http://${address}/?plain#${key.id}`, hint: "https://" + address }
}
function reader(name) {
  const books = join(root, name), data = books + "-data"
  mkdirSync(books)
  const run = (...args) => new Promise((ok, no) => {
    execFile(ferry, [...args, books, "--data", data, "--json"], { timeout: 15000 }, (error, stdout, stderr) => {
      if (error && error.code !== 2) return no(error)
      ok({ refused: Boolean(error), stdout, stderr })
    })
  })
  const copy = (text, dock) => run("copy", text, ...(dock ? ["--via", dock.via] : []), "--keep-free", "0")
  const comics = () => readdirSync(books, { recursive: true }).filter(p => p.endsWith(".cbz"))
  async function seed(dock, item) {
    const result = await copy(link({ key: item.from, release: item.release }), dock)
    assert.ok(!result.refused, result.stderr)
    assert.equal(JSON.parse(result.stdout).release, item.release)
  }
  const local = async () => JSON.parse((await run("shelf")).stdout).works.map(w => w.release)
  async function received(text, dock, release, author, prints, count = 1) {
    const result = await copy(text, dock)
    assert.ok(!result.refused, result.stderr)
    const report = JSON.parse(result.stdout)
    assert.equal(report.release, release)
    assert.equal(report.page, 2)
    const files = comics()
    assert.equal(files.length, count)
    const copies = await Promise.all(files.map(f => fromCbz(readFileSync(join(books, f)))))
    const cbz = copies.find(c => c.release?.print === release)
    assert.ok(cbz, "the exact signed release is present")
    assert.equal(cbz.release?.by, author)
    assert.equal(cbz.release?.print, release)
    assert.deepEqual(cbz.pages.map(page => page.print), prints)
    assert.equal(cbz.missing, 0)
    return report
  }
  async function refused(text, dock) {
    const result = await copy(text, dock)
    assert.ok(result.refused, "unexpectedly accepted a mismatched release")
    assert.deepEqual(JSON.parse((await run("coming")).stdout).coming, [])
    assert.deepEqual(JSON.parse((await run("shelf")).stdout).works, [])
    assert.deepEqual(comics(), [])
  }
  return { received, refused, seed, local }
}

try {
  const source = join(root, "origin"), mirror = join(root, "mirror")
  const author = newKey(), other = newKey(), owner = newKey(), keeper = newKey()
  const image = readFileSync(new URL("../ferry/page.jpg", import.meta.url))
  const page = n => ({ type: "image/jpeg", bytes: Buffer.concat([image, Buffer.from([n])]) })
  const pages = [page(1), page(2), page(3)], prints = pages.map(p => sha(p.bytes))
  const publish = (key, pages) => pack(source, key, { title: "Crossing", number: 1, pages, docks: [] })
  const release = publish(author, pages), neighbour = publish(other, [page(4)])
  const target = { from: author.id, release, title: "Crossing" }
  const unrelated = { from: other.id, release: neighbour, title: "Crossing" }
  const shelf = (dir, who, item, number = 1) => put(dir, who, {
    kind: "library", by: who.id, name: "Town", number, items: [unrelated, item],
  })
  shelf(source, owner, target)
  // A mirror needs the exact signed release and its pages. It never receives the author's key material or notice.
  cpSync(join(source, "f"), join(mirror, "f"), { recursive: true })
  shelf(mirror, keeper, target)
  // Learn three routes from three different works. Only the first two shelves list the target.
  const intro = (dir, title, n) => {
    const key = newKey()
    return { title, from: key.id, release: pack(dir, key, { title, number: 1, pages: [page(n)], docks: [] }) }
  }
  const start = intro(source, "Start", 5), guide = intro(mirror, "Guide", 6)
  put(source, author, { kind: "library", by: author.id, name: "Publisher", number: 2, items: [start, target] })
  put(mirror, keeper, { kind: "library", by: keeper.id, name: "Mirror", number: 2, items: [unrelated, guide, target] })
  const separate = join(root, "separate"), extra = intro(separate, "Elsewhere", 7), stranger = newKey()
  put(separate, stranger, { kind: "library", by: stranger.id, name: "Separate", number: 1, items: [extra] })
  const first = await serve(source, owner), second = await serve(mirror, keeper), third = await serve(separate, stranger)
  const hint = await serve(source, author)
  let contacts = 0
  hint.server.on("connection", socket => { contacts++; socket.destroy() })
  const object = { key: author.id, release, page: prints[1], at: [hint.hint] }
  const portable = link(object), wrapped = webLink(hint.hint + "/reader", object)
  const noOther = dock => !dock.asked.some(p => p.includes(neighbour) || p.includes(sha(page(4).bytes)))
  const noPages = dock => !prints.some(print => dock.asked.includes("/f/" + print))
  await reader("direct").received(portable, first, release, author.id, prints)
  check("the chosen shelf delivers exactly the signed release and reports page two",
    first.asked.includes("/by/" + owner.id + ".json") && first.asked.includes("/f/" + release) && noOther(first))
  const returning = reader("returning")
  first.asked.length = 0
  await returning.seed({ via: first.via.replace(owner.id, author.id) }, start)
  await returning.seed(second, guide)
  await returning.seed(third, extra)
  assert.deepEqual((await returning.local()).sort(), [start.release, guide.release, extra.release].sort())
  check("three prior copies teach routes without fetching the requested release",
    [first, second, third].every(d => !d.asked.includes("/f/" + release) && noPages(d)))
  second.asked.length = 0
  third.asked.length = 0
  let unrelatedContacts = 0
  third.server.on("connection", () => unrelatedContacts++)
  await first.stop()
  const automatic = await returning.received(portable, null, release, author.id, prints, 4)
  check("without --via a stopped publisher falls back to a previously selected mirror",
    automatic.fallback_used === true && second.asked.includes("/by/" + keeper.id + ".json") &&
    second.asked.includes("/f/" + release) && prints.every(p => second.asked.includes("/f/" + p)))
  check("a known shelf which never listed the release receives no connection or request",
    unrelatedContacts === 0 && third.asked.length === 0)
  second.asked.length = 0
  await reader("mirror-reader").received(portable, second, release, author.id, prints)
  check("the unchanged link works through a different shelf after the original server closes",
    second.asked.includes("/by/" + keeper.id + ".json") && second.asked.includes("/f/" + release) && noOther(second))
  await reader("web-reader").received(wrapped, second, release, author.id, prints)
  check("the web wrapper and at hints are never contacted", contacts === 0 && noOther(second))

  second.asked.length = 0
  await reader("wrong-author").refused(link({ ...object, key: other.id }), second)
  check("a different author in the link stops before any release is requested",
    !second.asked.includes("/f/" + release) && noOther(second) && noPages(second))
  second.asked.length = 0
  shelf(mirror, keeper, { ...target, from: other.id }, 3)
  await reader("wrong-listing").refused(portable, second)
  check("a listing with the wrong author cannot queue a chapter",
    !second.asked.includes("/f/" + release) && noOther(second) && noPages(second))
  second.asked.length = 0
  shelf(mirror, keeper, target, 4)
  const manifest = join(mirror, "f", release)
  writeFileSync(manifest, readFileSync(join(mirror, "f", neighbour)))
  await reader("changed").refused(portable, second)
  check("substituting another signed manifest stops before any pages or queue entries",
    second.asked.includes("/f/" + release) && noOther(second) && noPages(second))
  copyFileSync(join(source, "f", release), manifest)
  second.asked.length = 0
  await reader("wrong-page").refused(link({ ...object, page: sha(page(4).bytes) }), second)
  check("a page outside the chosen release never starts a download", noPages(second) && noOther(second))
  second.asked.length = 0
  shelf(mirror, keeper, { ...unrelated, title: "Another label" }, 5)
  await reader("absent").refused(portable, second)
  check("a release absent from the chosen shelf is never requested, even when its files are present",
    !second.asked.includes("/f/" + release) && noOther(second) && noPages(second))
  second.asked.length = 0
  const misattributed = pack(mirror, other, { title: "Another crossing", number: 2, pages, docks: [] })
  shelf(mirror, keeper, { ...target, release: misattributed }, 6)
  await reader("bad-credit").refused(link({ ...object, release: misattributed }), second)
  check("a shelf credit cannot turn another publisher’s signed release into the requested author’s work",
    second.asked.includes("/f/" + misattributed) && noOther(second) && noPages(second))
  check("no failed copy followed a location hint", contacts === 0)
} finally {
  await Promise.all([...servers].map(stop => stop()))
  rmSync(root, { recursive: true, force: true })
}
