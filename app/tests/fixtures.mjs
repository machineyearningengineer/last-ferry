// Run the same TypeScript as the screens. Only the native bridge changes, from
// Swift to the local CLI. --sharing adds a loopback guest to this temporary library.
import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { registerHooks } from "node:module"
import { tmpdir } from "node:os"
import { gzipSync } from "node:zlib"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { newKey, seal, sha } from "../../prototype/pack.mjs"
import { validateFeedback } from "../../prototype/diagnostics/schema.mjs"
import { zip } from "../../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../../target/release/ferry", import.meta.url))
const test = new URL("../app.test.contract", import.meta.url)
const dir = mkdtempSync(join(tmpdir(), "ferry-screens-"))
const root = join(dir, "Shelf")
function call(name, args = {}) {
  // Required arguments are positional on the command line. Forward everything
  // else so a new input cannot silently disappear from the contract test.
  const positional = { find: "words", about: "series", pages: "release", read: "release" }[name]
  const options = positional ? [args[positional]] : []
  for (const [key, value] of Object.entries(args)) {
    if (key === positional || value === false) continue
    options.push("--" + key)
    if (value !== true) options.push(String(value))
  }
  return execFileSync(ferry, [name, ...options, root, "--data", join(dir, "Index"), "--json"], {
    encoding: "utf8", timeout: 30000, env: { ...process.env, HOME: dir },
  })
}
// OPDS fixtures use a synthetic server. Other fixtures use the real shelf.
const counts = [undefined, null, 0, -1, 1.5, "3", 4294967296, 1, 6000, 4294967295]
const places = []
const shapes = []
const paired = []
let place, shape, come = [[2, 1600, 1200]]
const serverCalls = []
const searches = []
const keptSeries = Array.from({ length: 5001 }, (_, i) => ({ id: String(i), title: "Tide " + i, private: i % 2 === 0 }))
export function ask({ name, told }) {
  // One page's shape is asked of the server. The ones it has sent before are kept on this device.
  if (name === "online-shape") {
    shapes.push(told)
    if (!shape) throw Error("The server didn’t answer")
    return JSON.stringify(shape)
  }
  if (name === "online-shapes") return JSON.stringify(come)
  const args = JSON.parse(told)
  // Stands in for the small file the device keeps. The Swift one has its own check in online.sh.
  if (name === "online-reader") {
    places.push(args)
    if (args.off !== undefined) return JSON.stringify(args.off ? [] : [args.page])
    return args.count ? JSON.stringify(place) : "true"
  }
  // The core has its own tests for which pages sit side by side. Here, only the cut matters.
  if (name === "pairs") {
    paired.push(args)
    return JSON.stringify({ rows: args.pages.map((_, i, all) => i % 2 ? 0 : Math.min(2, all.length - i)).filter(Boolean), shift: args.shift, shifted: false })
  }
  if (name === "feedback") {
    assert.deepEqual(Object.keys(args).sort(), ["category", "expected", "observed", "reproduction", "workaround"])
    return execFileSync(ferry, [name, root, "--category", args.category, "--expected", "--reproduction", "--workaround", "--json"], {
      encoding: "utf8", timeout: 30000, env: { ...process.env, HOME: dir, DO_NOT_TRACK: "1" },
      input: [args.observed, args.expected, args.reproduction, args.workaround].join("\n") + "\n",
    })
  }
  if (name === "connect") {
    assert.deepEqual(args, { address: "https://shelf.example/api/opds/synthetic", profile: "opds:kavita-atom:0" })
    return JSON.stringify({ at: "opds-fixture", server: "Shelf" })
  }
  if (name === "server-sharing") {
    serverCalls.push(args)
    const reply = { server: "Tide", series: keptSeries, public: true }
    if (args.confirm === "old") return JSON.stringify({ error: "The series changed. Check again." })
    if (args.confirm) return JSON.stringify({ ...reply, applied: true, confirm: null })
    if (args.share || args.hide) return JSON.stringify({ ...reply, confirm: args.share ? "show-token" : "hide-token" })
    return JSON.stringify(reply)
  }
  if (name === "browse" && !args.at) return JSON.stringify({ servers: [{ at: "opds-fixture", title: "Attic" }] })
  if (name === "browse" && args.words) {
    searches.push(args)
    const book = { book: "bay", title: "Bay", details: { creator: "Ann Lee", summary: "A ferry rides.", genres: "Travel" } }
    const more = Array.from({ length: 9 }, (_, i) => ({ book: "vol" + i, title: "Volume " + i }))
    return JSON.stringify({ at: "results", folders: args.words === "Bay" ? [] : [{ at: "series", title: "Bay" }],
      books: args.words === "Bay" ? [book] : [book, book, ...more] })
  }
  if (name === "browse" && args.at === "s1.next") {
    return JSON.stringify({ at: "s1.next", title: "Harbour", folders: [], series: true, next: null, books: [{ book: "c4", title: "Chapter 4", stream_pages: 2 }] })
  }
  if (name === "browse" && args.at === "s1.a.b") {
    return JSON.stringify({
      at: "s1.a.b", title: "Harbour", folders: [], series: true, next: "s1.next",
      books: [{ book: "c1", title: "Chapter 1", stream_pages: 5 }, { book: "c2", title: "Chapter 2", stream_pages: 3, local_release: "kept" }, { book: "c3", title: "Chapter 3", stream_pages: 1 }],
    })
  }
  if (name === "browse" && args.at === "opds-fixture") {
    assert.deepEqual(args, { at: "opds-fixture" })
    return JSON.stringify({
      at: "page-handle", folders: [{ at: "folder", title: "Archive" }], series: false, keep: "", next: null,
      books: counts.map((stream_pages, i) => ({
        book: "book-" + i, title: "Volume " + i, here: false, why: null, progress: i === 1, keep: "save-" + i, stream_pages,
      })),
    })
  }
  return call(name, args)
}
function unexpected() { throw Error("Unexpected native call in this fixture") }
export { unexpected as pointed, unexpected as steer, unexpected as bare, unexpected as carried, unexpected as discussion, unexpected as draft, unexpected as fill, unexpected as folder, unexpected as hug, unexpected as letters, unexpected as lingers, unexpected as notebookPlace,
  unexpected as open, unexpected as save }
export async function uncarry() { return false }
export async function round() { return false }
export async function unveil() { return false }

async function generate() {
  execFileSync(process.execPath, [fileURLToPath(new URL("./checkpoint.mjs", import.meta.url))], { stdio: "inherit" })
  // A build in a checkout with URL-sensitive characters must reach the real directory.
  const checkout = join(dir, "Ferry 100% #海")
  mkdirSync(join(checkout, "app"), { recursive: true })
  const builder = join(checkout, "app", "build.mjs")
  writeFileSync(builder, readFileSync(new URL("../build.mjs", import.meta.url)))
  writeFileSync(join(checkout, "cargo"), "#!/bin/sh\nexit 47\n", { mode: 0o700 })
  const probe = spawnSync(process.execPath, [builder, "mac"], { env: { EXACT: checkout, PATH: checkout } })
  assert.equal(probe.status, 47, probe.stderr.toString())
  const title = "Sea Glass"
  const page = readFileSync(new URL("../../ferry/page.jpg", import.meta.url))
  mkdirSync(join(root, title), { recursive: true })
  for (const n of [1, 2, 3]) {
    const info = `<ComicInfo><Number>${n}</Number><Writer>Ann Lee</Writer><LanguageISO>en</LanguageISO><Tags>Quiet</Tags></ComicInfo>`
    const pages = Array.from({ length: n }, (_, i) => [`${i + 1}.jpg`, page])
    writeFileSync(join(root, title, `Chapter ${n}.cbz`), zip([...pages, ["ComicInfo.xml", Buffer.from(info)]]))
  }
  call("look")
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const app = await import("../app.ts").finally(() => hook.deregister())
  const feedbackText = await app.feedbackDraft("accessibility", "Lost focus", "On the heading", "Close", "Tab")
  const report = validateFeedback(JSON.parse(feedbackText))
  assert.deepEqual(report, {
    id: report.id, build: report.build, category: "accessibility", observed: "Lost focus",
    expected: "On the heading", reproduction: "Close", workaround: "Tab",
  })
  assert.equal(feedbackText, JSON.stringify(report, null, 2))
  await assert.rejects(app.stopCarrying(), /stop using the folder/)
  await assert.rejects(app.lookup("Private", "server:removed"), /connected server/)
  await assert.rejects(app.lookup(" ", "server:opds-fixture"), /Enter a title/)
  assert.deepEqual(searches, [])
  const one = await app.lookup("Bay", "server:opds-fixture")
  assert.deepEqual(one.matches, [{ id: "bay", title: "Bay", year: "", creator: "Ann Lee", summary: "A ferry rides.", genres: "Travel" }])
  const mixed = await app.lookup("Low tide", "server:opds-fixture")
  assert.deepEqual(mixed.matches.map(m => m.id), ["bay", "series", "vol0", "vol1", "vol2"])
  assert.equal(mixed.matches[1].creator, "")
  assert.deepEqual(searches, [{ at: "opds-fixture", words: "Bay" }, { at: "opds-fixture", words: "Low tide" }])
  assert.deepEqual([places, shapes], [[], []])
  const listing = await app.browse("opds-fixture")
  assert.deepEqual(listing.things.map(t => t.stream), [0, 0, 0, 0, 0, 0, 0, 0, 1, 6000, 4294967295])
  assert.equal(listing.things[2].progress, true)
  const target = listing.things.find(t => t.stream === 6000)
  assert.equal(target.progress, false)
  assert.deepEqual([places, shapes], [[], []], "browsing must not request any pictures")
  assert.deepEqual(listing.things.map(t => t.local), listing.things.map(() => ""))
  const first_open = { page: 1, marks: [], way: "auto", looks: "", pairs: "", series: "Harbour" }
  const read = { id: "online/s1.a.b/c1" }
  place = first_open
  shape = { wide: 800, tall: 1200 }
  const online = await app.chapter("online.c1.s1.a.b", 4, false)
  assert.deepEqual([online.release, online.opening, online.series, online.label, online.way, online.chosen, online.start], ["online.c1.s1.a.b", 4, "Harbour", "Chapter 1", "ltr", false, 1])
  assert.deepEqual(online.all.map(p => p.print), [1, 2, 3, 4, 5].map(n => read.id + "/" + n))
  assert.deepEqual(JSON.parse(online.book).map(r => r.map(p => p.at)), [[1, 2], [3, 4], [5]])
  assert.deepEqual(paired.splice(0), [{ pages: [[2, 3], [1600, 1200], [2, 3], [2, 3], [2, 3]], shift: "", flip: null }], "a page that has been here keeps its own shape")
  assert.equal(online.before, null)
  assert.equal(online.after.release, "kept", "one you kept opens from the shelf")
  assert.deepEqual(shapes, [read.id + "/1"])
  assert.deepEqual(places.splice(0), [{ ...read, count: 5, title: "Chapter 1", series: "Harbour", next: "kept", nextTitle: "Chapter 2" }, { ...read, looks: "ltr" }])
  // Once that's known, or you've chosen, no picture is asked for before the chapter opens.
  for (const known of [{ looks: "down" }, { way: "rtl" }]) {
    place = { ...first_open, page: 3, marks: [2], ...known }
    const again = await app.chapter("online.c1.s1.a.b", 5, false)
    assert.deepEqual([again.start, again.marks, again.way, again.chosen], [3, [2], known.way ?? "down", Boolean(known.way)])
  }
  assert.equal(shapes.length, 1)
  // Strips turned sideways would each be a sliver, so once two have come it scrolls. One tall page isn't enough to say.
  place = { ...first_open, way: "rtl" }
  for (const [pages, way] of [[[[1, 800, 9000], [2, 800, 9000]], "down"], [[[1, 800, 9000]], "rtl"], [[[1, 800, 9000], [2, 800, 1200], [3, 800, 1200]], "rtl"]]) {
    come = pages
    assert.equal((await app.chapter("online.c1.s1.a.b", 5, false)).way, way)
  }
  come = [[2, 1600, 1200]]
  place = { ...first_open, page: 3, marks: [2], way: "rtl" }
  // The next chapter can be on the server's next page.
  const last = await app.chapter("online.c3.s1.a.b", 6, false)
  assert.deepEqual([last.before.release, last.after.release], ["kept", "online.c4.s1.next"])
  place = first_open
  shape = { wide: 800, tall: 1600 }
  assert.equal((await app.chapter("online.c1.s1.a.b", 7, false)).way, "down")
  shape = null
  await assert.rejects(app.chapter("online.c1.s1.a.b", 8, false), /didn’t answer/)
  await assert.rejects(app.chapter("online.gone.s1.a.b", 9, false), /unavailable/)
  // Your place, stars and direction never reach the engine's own, or the server.
  places.length = 0
  await app.readTo("online.c1.s1.a.b", 2, false)
  assert.deepEqual(await app.mark("online.c1.s1.a.b", 2, false), [2])
  await app.turn(read.id, "rtl")
  assert.deepEqual(places, [{ ...read, page: 2 }, { ...read, page: 2, off: false }, { ...read, way: "rtl" }])
  console.log("ok   a chapter on a server opens at your place, asks for no picture it doesn't need, and finds the next one")
  const link = "https://shelf.example/api/opds/synthetic"
  const origin = "https://shelf.example"
  for (const bad of ["https://name:password@shelf.example/", "https://shelf.example:65536", "https://shelf.example\\@wrong", "http://192.168.1.2/key", "https://shelf.example/#key"]) {
    await assert.rejects(app.destination(bad, "Kavita"))
  }
  assert.deepEqual(await app.destination(link, "Kavita"), { origin, plain: false })
  await assert.rejects(app.connect(link, "", "", "Kavita", "https://other.example"))
  await assert.rejects(app.connect(link, "me", "secret", "Kavita", origin))
  assert.deepEqual(await app.connect(link, "", "", "Kavita", origin), { at: "opds-fixture", title: "Shelf" })
  const server = "server-handle"
  const inspected = await app.serverSharing(server, "", "")
  assert.deepEqual(inspected, { server: "Tide", series: keptSeries, public: true, confirm: "", applied: false })
  for (const mode of ["share", "hide"]) {
    const preview = await app.serverSharing(server, mode, "")
    assert.deepEqual(preview, { ...inspected, confirm: mode === "share" ? "show-token" : "hide-token" })
    assert.deepEqual(await app.serverSharing(server, mode, preview.confirm), { ...inspected, applied: true })
  }
  await assert.rejects(app.serverSharing(server, "share", "old"), /series changed/)
  await assert.rejects(app.serverSharing(server, "", "old"))
  await assert.rejects(app.serverSharing(server, "public", "old"))
  assert.deepEqual(serverCalls, [
    { server }, { server, share: true }, { server, share: true, confirm: "show-token" },
    { server, hide: true }, { server, hide: true, confirm: "hide-token" }, { server, share: true, confirm: "old" },
  ])
  console.log("ok   server sharing keeps the full list and only applies an explicit preview confirmation")
  assert.deepEqual(await app.sharing(0), { recent: 0, paused: false, sent: 0, today: "0 bytes", enabled: false, audience: "none" })
  const first = (await app.shelf("", "", "name")).series[0].first
  call("read", { release: first })
  const shelf = await app.shelf("", "", "name")
  assert.equal(shelf.series.length, 1)
  const [book] = shelf.series
  const about = await app.about(book.id, 0)
  const chapters = await app.chapters(book.id, "", false, 0)
  const chapter = await app.chapter(chapters[1].release, 1, false)
  const name = await app.readerLink(chapter.release, 0)
  const portable = await app.readerLink(chapter.release, 1)
  assert.equal(portable, name + "?page=" + chapter.all[0].print)
  assert.deepEqual(await app.openComic(portable, "", false), { release: chapter.release, page: 1 })
  assert.deepEqual(await app.openComic("https://reader.invalid/#" + name, "", false), { release: chapter.release, page: 0 })
  await assert.rejects(app.readerLink(chapter.release, 2), /repeats/)
  assert.equal((await app.chapter(chapter.release, 2, true)).start, chapter.start)
  console.log("ok   local chapter and page links round-trip, repeated page links are refused")
  assert.equal(book.title, title)
  assert.equal(book.read, 1)
  assert.equal(about.id, book.id)
  assert.equal(about.first, chapters[0].release)
  assert.equal(about.now.release, chapter.release)
  assert.equal(chapter.id, book.id)
  assert.equal(chapter.before.release, chapters[0].release)
  assert.equal(chapter.after.release, chapters[2].release)
  assert.deepEqual(chapters.map(c => [c.number, c.pages, c.done]), [["1", 1, true], ["2", 2, false], ["3", 3, false]])
  assert.deepEqual(about.people, ["Ann Lee"])
  assert.deepEqual(about.tags, ["Quiet"])

  // A new signing identity changes release IDs on every run. Check all links
  // above before replacing only those IDs. Page prints and series IDs stay real.
  const releases = new Map(chapters.map((c, i) => [c.release, "fixture-" + (i + 1)]))
  assert.equal(releases.size, 3)
  for (const release of releases.keys()) assert.match(release, /^[a-f0-9]{64}$/)
  const rows = Object.entries({ shelf, about, chapters, chapter }).map(([name, answer]) =>
    `  answer call "${name}" with ${JSON.stringify(answer, (_, v) => releases.get(v) ?? v)}`)
  const start = "  // Generated by tests/fixtures.mjs. Begin."
  const end = "  // End of generated fixture."
  const block = [start, ...rows, end].join("\n")
  const source = readFileSync(test, "utf8")
  const a = source.indexOf(start), b = source.indexOf(end)
  assert(a >= 0 && b > a, "Missing fixture markers")
  if (process.argv.includes("--write")) writeFileSync(test, source.slice(0, a) + block + source.slice(b + end.length))
  else assert.equal(source.slice(a, b + end.length), block, "Engine or app changed. Review with node app/tests/fixtures.mjs --write and git diff")
  console.log("Engine and app agree on shelf, series, chapters and the next page.")
  const before = await app.closet(0)
  await assert.rejects(app.restyle("theme", '{"name":"Fog","light":{"ink":"#cccccc"}}'), /ink on bg/)
  assert.deepEqual(await app.closet(1), before)
  console.log("ok   a theme file that breaks a rule is refused and changes nothing")
  const local = await app.lookup(book.title, "library")
  assert(local.matches.some(m => m.id === book.id && m.creator === "Ann Lee"))
  await assert.rejects(() => app.lookup("Moon", "unknown"), /Choose where/)
  await app.saveDetails(book.id, "", "", "An evening crossing.", "", "Manual")
  const changed = await app.about(book.id, 1)
  assert.equal(changed.sources, "Summary, Manual")
  assert.equal(changed.blurb, "An evening crossing.")
  assert.deepEqual(changed.people, about.people)
  await app.saveDetails(book.id, "", "", one.matches[0].summary, "", "Server “Attic”")
  const reviewed = await app.about(book.id, 2)
  assert.equal(reviewed.sources, "Summary, Server “Attic”")
  assert.equal(reviewed.blurb, "A ferry rides.")
  assert.equal(reviewed.title, about.title)
  assert.deepEqual(reviewed.people, about.people)
  assert.deepEqual(reviewed.tags, about.tags)
  console.log("Local metadata lookup and selective offline attribution passed.")
  const imported = join(dir, "list.json")
  const saved = JSON.parse(call("remember", { title: "Crossing", upto: "2" }))
  writeFileSync(imported, JSON.stringify({ ferry: "list", version: 1, things: [{ title: "Crossing", kind: "comic", upto: 7, links: ["test:23"] }] }))
  const trial = await app.importList(imported, "", "", true, [], "", "", "")
  assert.equal(trial.uncertain, 1)
  assert.equal(trial.review[0].choices[0].id, saved.id)
  const selected = await app.importList(imported, "", "", true, [], trial.picks, trial.review[0].id, saved.id)
  assert.equal(selected.uncertain, 0)
  assert.equal(selected.more, 1)
  assert.equal(JSON.parse(call("remembered", { words: "Crossing" })).remembered[0].upto, "2")
  const applied = await app.importList(imported, "", "", false, [], selected.picks, "", "")
  assert.equal(applied.more, 1)
  assert.equal(JSON.parse(call("remembered", { words: "Crossing" })).remembered[0].upto, "7")
  console.log("ok   Title-only matches wait for an explicit choice through the app bridge")
  const backup = join(dir, "test.tachibk")
  const field = (n, bytes) => [n * 8 + 2, bytes.length, ...bytes]
  const comic = [8, 42, ...field(2, Buffer.from("/bay")), ...field(3, Buffer.from("Bay")), 130, 1, 7, 32, 1, 77, 0, 0, 64, 64]
  writeFileSync(backup, gzipSync(Buffer.from(field(1, comic))))
  const preview = await app.mihonBackup(backup, "", "", "", 0, "", "", "")
  assert.equal(preview.rows[0].change, "new")
  assert.equal(preview.total, 1)
  const receipt = await app.mihonBackup(backup, preview.picks, "", "", 0, preview.confirm, "", "")
  assert.equal(receipt.committed, 1)
  rmSync(backup)
  const history = await app.mihonHistory(0)
  assert.equal(history.next, 0)
  assert.equal(history.jobs[0].operation, receipt.operation)
  assert.equal(history.jobs[0].state, "complete")
  assert.equal(JSON.stringify(history).includes(backup), false)
  assert.equal((await app.mihonBackup("", "", "", "", 0, "", "status", receipt.operation)).state, "complete")
  assert.equal((await app.mihonBackup("", "", "", "", 0, "", "undo", receipt.operation)).state, "undone")
  console.log("ok   Mihon preview, confirmed apply, status and undo through the app bridge")
  if (process.argv.includes("--sharing")) {
    const { exercise } = await import("./sharing.mjs")
    await exercise({ app, call, dir, root, ferry, page, print: chapter.all[0].print })
  }
  // Two occurrences of the same picture can have different descriptions.
  const key = newKey(), descriptions = ["A moonlit pier.", "The same pier, seen in a dream.", undefined]
  const files = descriptions.map(alt => ({ print: sha(page), type: "image/jpeg", bytes: page.length, alt }))
  const signed = seal(key, { kind: "release", by: key.id, title: "Pier", number: 1, docks: [], files })
  writeFileSync(join(root, "Pier.cbz"), zip([...files.map((_, i) => [i + ".jpg", page]), ["ferry/release.json", Buffer.from(signed)]]))
  call("look")
  const described = await app.chapter(sha(signed), 1, true)
  assert.deepEqual(described.all.map(p => p.alt ?? undefined), descriptions)
  assert.deepEqual(JSON.parse(described.book).flat().map(p => p.alt ?? undefined), descriptions)
  console.log("ok   signed page descriptions keep their position in strips and spreads")
}
// Finish loading this module before app.ts imports its bridge.
generate().finally(() => rmSync(dir, { recursive: true, force: true }))
