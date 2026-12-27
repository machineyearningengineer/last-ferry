// Does Ferry fit into what people already have? CBZ, links, feeds, websites and half-finished copies. node open.test.mjs
import { mkdtempSync, readFileSync, writeFileSync, rmSync, readdirSync } from "node:fs"
import { createServer } from "node:http"
import { execFileSync as run } from "node:child_process"
import { randomBytes, createHash } from "node:crypto"
import { tmpdir } from "node:os"
import { pack, newKey } from "./pack.mjs"
import { open, page } from "./ferry.js"
import { share, visit, copy } from "./library.mjs"
import { toCbz, fromCbz } from "./cbz.mjs"
import { trace, finish, diff } from "./mine.mjs"
import { catalogue, added, rss, opds } from "./feeds.mjs"
import { link, webLink, read } from "./link.mjs"

let bad = 0
const T = (name, ok, note = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + name + (note ? ` (${note})` : "")) }
const refused = async f => { try { await f(); return false } catch (e) { return e.message } }
const tmp = mkdtempSync(tmpdir() + "/ferry-"), sha = b => createHash("sha256").update(b).digest("hex")
const picture = () => ({ bytes: Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), randomBytes(20000)]), type: "image/png", alt: "" })
const host = dir => new Promise(ok => { const s = createServer((q, a) => { s.hits.push(q.url); try { a.end(readFileSync(dir + new URL(q.url, "http://x").pathname)) } catch { a.writeHead(404).end() } }).listen(0, "127.0.0.1", () => ok({ hits: s.hits = [], url: `http://127.0.0.1:${s.address().port}`, off: () => { s.close(); s.closeAllConnections() } })) })

// 1. CBZ in and out
const pub = newKey(), D = tmp + "/pub", pages = Array.from({ length: 12 }, picture)
const print = pack(D, pub, { title: "The Last Ferry", number: 3, pages, docks: [] }), sealed = readFileSync(`${D}/f/${print}`)
const cbz = toCbz(sealed, p => readFileSync(`${D}/f/${p}`)); writeFileSync(tmp + "/a.cbz", cbz)
run("unzip", ["-tq", tmp + "/a.cbz"])
const names = run("unzip", ["-Z1", tmp + "/a.cbz"]).toString().trim().split("\n")
T("a release saves as an ordinary CBZ with pages in order", names.slice(0, 12).every((n, i) => n === `${String(i + 1).padStart(4, "0")}.png`) && names.includes("ComicInfo.xml"))
const back = await fromCbz(cbz)
T("opening that CBZ gives back the same signed release", back.release.print === print && back.release.by === pub.id && back.missing === 0)
const touched = Buffer.from(cbz); touched[touched.indexOf(pages[4].bytes.subarray(100, 140))] ^= 1
T("a CBZ with one changed page says so", (await fromCbz(touched)).missing === 1)
const dir = tmp + "/plain"; run("mkdir", [dir]); pages.slice(0, 11).forEach((p, i) => writeFileSync(`${dir}/${i + 1}.png`, p.bytes)); run("zip", ["-q", "-j", tmp + "/b.cbz", ...readdirSync(dir).map(f => `${dir}/${f}`)])
const plain = await fromCbz(readFileSync(tmp + "/b.cbz"))
T("a CBZ made by other software opens, 10 comes after 9", !plain.release && plain.pages.length === 11 && plain.pages[9].print === sha(pages[9].bytes))

// 2. A copy pieced together from several places
const pubB = newKey(), otherPages = [...pages.slice(0, 3), ...Array.from({ length: 9 }, picture)], printB = pack(D, pubB, { title: "The Last Ferry, another group", number: 1, pages: otherPages, docks: [] })
const rel = p => ({ ...JSON.parse(JSON.parse(readFileSync(`${D}/f/${p}`)).body), print: p }), known = [rel(print), rel(printB)]
const mix = [...pages.slice(0, 6), otherPages[6], ...pages.slice(7, 9), picture()].map(p => sha(p.bytes)), t = trace(mix, known)
T("a mixed copy knows where each page came from", t.releases[0].release === print && t.releases[0].have === 8 && t.releases[1].have === 4, `${t.releases[0].have} from one release, ${t.releases[1].have} from the other with 3 in both, ${t.only.length} of your own`)
T("it knows which pages are missing", t.releases[0].missing.join() === "7,10,11,12")
const re = pages.map(p => sha(p.bytes)); re[4] = sha(picture().bytes); const g = trace(re, known)
T("a re-saved page is placed by its neighbours, with no picture matching", g.guesses.length === 1 && g.guesses[0].mine === 5 && g.guesses[0].probably === 5)
const h = await host(D), get = async p => Buffer.from(await (await fetch(`${h.url}/f/${p.print}`)).arrayBuffer()), extra = await finish(mix, known[0], get)
T("the missing pages arrive from any copy", extra.length === 4 && trace([...mix, ...extra.map(p => p.print)], known).releases[0].missing.length === 0)
T("a wrong page isn't accepted", (await refused(() => finish(mix, known[0], async () => randomBytes(50)))) === "That page has been changed")

const v1 = rel(print), edit = (...ps) => ({ files: ps }), P = v1.files, X = { print: sha(randomBytes(9)), bytes: 700 }, d1 = diff(v1, edit(...P.slice(0, 6), X, ...P.slice(7))), d2 = diff(v1, edit(P[0], X, ...P.slice(1)))
T("two releases can be compared without opening a page", d1.redrawn.join() === "7" && d1.same === 11 && !d1.added.length && !d1.removed.length && d1.bytes === 700 && d2.added.join() === "2" && d2.moved.length === 11, "page 7 redrawn, 700 bytes to fetch")

const identical = diff(edit(P[0], P[0]), edit(P[0], P[0]))
T("identical repeated pages stay in place", identical.same === 2 && !identical.moved.length && identical.bytes === 0)
const repeated = diff(edit(P[0], P[1], P[0], P[2]), edit(P[1], P[0], P[0], P[0]))
T("unchanged positions take priority and each remaining page moves only once",
  repeated.same === 1 && JSON.stringify(repeated.moved) === '[{"from":2,"to":1},{"from":1,"to":2}]' &&
  repeated.redrawn.join() === "4" && !repeated.added.length && !repeated.removed.length && repeated.bytes === 0)
const shorter = diff(edit(P[0], P[0]), edit(P[0])), longer = diff(edit(P[0]), edit(P[0], P[0]))
T("an extra copy can be added or removed without another download",
  shorter.removed.join() === "2" && longer.added.join() === "2" && longer.bytes === 0)
const twins = diff(edit(P[0]), edit(P[0], X, X))
T("two new copies of the same page need one download", twins.added.join() === "2,3" && twins.bytes === X.bytes)

// 3. Links
const it = { key: pub.id, release: print, page: sha(pages[2].bytes), at: ["https://dock.example", "https://b.example/x?y=1&z=2"] }
T("a Ferry link survives the round trip", JSON.stringify(read(link(it))) === JSON.stringify(it), `${link({ key: pub.id }).length} characters at its shortest`)
const web = webLink("https://reader.example/", it)
T("the same link works as a web address, and the server never sees it", JSON.stringify(read(web)) === JSON.stringify(it) && new URL(web).pathname + new URL(web).search === "/")
T("a damaged link, or one to a file on your disk, is refused", !!await refused(() => read("ferry:short")) && !!await refused(() => read(link(it).replace(print, "../../etc"))) && read(`ferry:${pub.id}?at=file:///etc/passwd&at=http://192.168.1.1`).at.length === 0)

// 4. A website that follows one shelf
const BIG = tmp + "/big", big = newKey(), labels = ["9", "10", "10.5", "Extra", "Season 2, 1"], items = []
for (const s of ["Night Garden", "Paper Fox"]) for (const [n, label] of labels.entries()) { const k = newKey(); items.push({ from: k.id, series: s, label, title: s, date: `2026-12-0${n + 1}`, release: pack(BIG, k, { title: s, number: 1, pages: [picture(), picture()], docks: [] }) }) }
const one = items[0].from
share(BIG, big, { name: "The big library", number: 1, items: items.slice(0, 9) })
const b = await host(BIG), first = await visit(b.url, big.id); share(BIG, big, { name: "The big library", number: 2, items }); const second = await visit(b.url, big.id)
T("a site follows one address and gets the whole shelf", first.items.length === 9)
T("next time it learns only what's new", added(first, second).map(i => i.label).join() === "Season 2, 1")
const flat = catalogue({ items: items.map(i => ({ ...i, from: one })) })
T("chapters keep the publisher's order, odd labels included", flat.length === 2 && flat[0].chapters.map(c => c.label).join("|") === labels.join("|"))
const SITE = tmp + "/site"; await copy(SITE, second.items.slice(0, 2)); const own = await host(SITE), item = second.items[0]
const listed = await open(item.from, [own.url, b.url]), path = "/f/" + listed.files[0].print
own.hits.length = b.hits.length = 0
const [local, from] = await page(listed, 0)
T("the site serves a page locally before asking its library", from === own.url && own.hits.includes(path) && !b.hits.includes(path))
const bytes = readFileSync(SITE + path)
rmSync(SITE + path)
own.hits.length = b.hits.length = 0
const [fallback, via] = await page(listed, 0)
T("a page missing from the site comes from the library", via === b.url && own.hits.includes(path) && b.hits.includes(path) && Buffer.from(await fallback.arrayBuffer()).equals(bytes) && local.size === bytes.length)
writeFileSync(SITE + path, bytes)
b.off(); T("the library goes offline and the site still opens what it kept", (await open(item.from, [own.url, b.url])).title === "Night Garden")
const feeds = [rss({ name: 'A & B "library"', items }, "https://site.example", i => "https://site.example/read/" + i.release), opds({ name: "A & B", by: big.id, items }, "https://site.example")]
for (const [i, f] of feeds.entries()) { writeFileSync(`${tmp}/${i}.xml`, f); run("xmllint", ["--noout", `${tmp}/${i}.xml`]) }
T("the shelf comes out as RSS and OPDS that parse", feeds[0].match(/<item>/g).length === 10 && feeds[1].match(/<entry>/g).length === 10)

const titles = { name: "Shelf", by: big.id, items: [{ series: "Tide" }, { series: "Sea", label: "2" }, { title: "Wind & Rain" }] }
for (const feed of [rss(titles, "https://site.example", () => "https://site.example/"), opds(titles, "https://site.example")]) {
  T("feed titles use only the fields present", ["Tide", "Sea, 2", "Wind &#38; Rain"].every(title => feed.includes(`<title>${title}</title>`)) && !feed.includes("undefined"))
}

h.off(); own.off(); rmSync(tmp, { recursive: true }); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
