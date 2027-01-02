// Reading your shelf in another app, checked from outside. The requests are the ones KOReader 2026.07 sends: no session, its
// password in every one, `identity` only, HEAD before GET, and the MD5 of the password when it syncs your place. node ferry/apps.test.mjs
import { spawn, spawnSync } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { request } from "node:http"
import { connect } from "node:net"
import { networkInterfaces, tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { fileURLToPath } from "node:url"
import { deflateRawSync } from "node:zlib"
import { zip } from "../prototype/onefile.mjs"
import { guest, invite, own } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-apps-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more && !ok ? ` (${more})` : ""}`) }
const lan = Object.values(networkInterfaces()).flat().find(a => a.family === "IPv4" && !a.internal)?.address
if (!lan) { console.log("FAIL this needs a network address"); process.exit(1) }
const sha = b => createHash("sha256").update(b).digest("hex")
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(5000)])

// A shelf with one public series of CBZs, a chapter that's loose pages, one private series, and a name that tries to be XML.
const shelf = `${tmp}/shelf`, data = `${tmp}/data`, pages = [1, 2, 3].map(picture), odd = `Salt & "Sea" <b>`
const put = (at, files) => { mkdirSync(at.slice(0, at.lastIndexOf("/")), { recursive: true }); writeFileSync(at, files) }
const first = zip([["2.png", pages[1]], ["10.png", pages[2]], ["1.png", pages[0]], ["notes.txt", Buffer.from("hello")]])
put(`${shelf}/Harbour Lights/Chapter 1.cbz`, first)
put(`${shelf}/Harbour Lights/Chapter 2.cbz`, zip([["b.png", picture()], ["b1.png", picture()], ["c.png", picture()], ["d.png", picture()], ["ComicInfo.xml", Buffer.from(`<ComicInfo><Title>Salt &amp; "Sea" &lt;b&gt;</Title></ComicInfo>`)]]))
put(`${shelf}/Harbour Lights/Chapter 3/1.png`, picture()); put(`${shelf}/Harbour Lights/Chapter 3/2.png`, picture())
for (const v of [1, 2]) put(`${shelf}/Two Volumes/Volume ${v}/Chapter 1.cbz`, zip([["1.png", picture()]]))
put(`${shelf}/Quiet Things/Chapter 1.cbz`, zip([["1.png", picture()]]))
const run = (...a) => { const r = spawnSync(FERRY, [...a, "--data", data], { encoding: "utf8" }); return { code: r.status, said: r.stdout + r.stderr } }
const J = (...a) => { const r = run(...a, shelf, "--json"); try { return JSON.parse(r.said) } catch { throw Error(`${a[0]}: ${r.said}`) } }
run("look", shelf)
const all = J("series").series, lights = all.find(s => s.title === "Harbour Lights"), quiet = all.find(s => s.title === "Quiet Things")
run("private", quiet.id, shelf)

T("nothing is on until you make a password", /No other app/.test(run("passwords", shelf).said))
T("and one can't be made while nobody could use it", run("password", "Kobo", shelf).code !== 0)
const share = port => new Promise((ok, no) => {
  const p = spawn(FERRY, ["share", "--network", shelf, "--port", port, "--data", data]); let said = ""
  const end = () => { if (p.exitCode === null) p.kill("SIGKILL") }; stops.push(end)
  for (const out of [p.stdout, p.stderr]) out.on("data", d => { said += d; const page = own(said); if (page) ok([new URL(page).port, page]) })
  p.on("close", () => no(Error(said)))
})
let [door, near] = await share("0")
const made = J("password", "Kobo"), open = J("password", "Mine", "--private")
T("you get an address, a name and a password", new RegExp(`^http://[0-9.]+:${door}/opds$`).test(made.address) && made.user === "ferry" && /^[a-z2-9]{16}$/.test(made.password), JSON.stringify(made.address))
T("the password isn't kept anywhere", !readFileSync(`${data}/apps.json`, "utf8").includes(made.password) && !run("passwords", shelf).said.includes(made.password))
T("one app has one password", /has a password already/.test(run("password", "Kobo", shelf).said))

const basic = password => "Basic " + Buffer.from(`ferry:${password}`).toString("base64")
const ask = (path, { password = made.password, method = "GET", headers, body } = {}) => new Promise((ok, no) => {
  const q = request({ host: lan, port: door, path, method, headers: headers ?? { "accept-encoding": "identity", authorization: basic(password), "user-agent": "KOReader/2026.07" } }, s => {
    const all = []; s.on("data", d => all.push(d)); s.on("end", () => ok({ code: s.statusCode, kind: s.headers["content-type"], name: s.headers["content-disposition"], cookie: s.headers["set-cookie"]?.[0], long: Number(s.headers["content-length"]), body: Buffer.concat(all), text: Buffer.concat(all).toString() }))
  })
  // Ferry hangs up on a stranger, maybe just as this picks that line again. An app asks once more on a new one, and so does this.
  q.on("error", e => q.reusedSocket && e.code === "ECONNRESET" ? ask(path, { password, method, headers, body }).then(ok, no) : no(e)); q.end(body)
})
const hrefs = (text, rel) => [...text.matchAll(/<link rel="([^"]+)"[^>]* href="([^"]+)"/g)].filter(m => m[1].endsWith(rel)).map(m => m[2])
const titles = text => [...text.matchAll(/<entry><id>[^<]*<\/id><title>([^<]*)/g)].map(m => m[1])

const home = await ask("/opds"), head = await ask("/opds", { method: "HEAD" })
T("the catalogue opens", home.code === 200 && home.kind.startsWith("application/atom+xml") && titles(home.text).length === 3, home.text)
T("asking about it first gives the same length and nothing else", head.code === 200 && head.long === home.body.length && head.body.length === 0)
const list = await ask(hrefs(home.text, "subsection").find(h => h.endsWith("/all")))
T("your series are in it, without what's private", titles(list.text).join() === "Harbour Lights,Two Volumes", titles(list.text).join())
const everything = await ask("/opds/all", { password: open.password })
T("a password that may see what's private does", titles(everything.text).sort().join() === "Harbour Lights,Quiet Things,Two Volumes", titles(everything.text).join())
const books = await ask(hrefs(list.text, "subsection")[0]), stream = hrefs(books.text, "stream"), files = hrefs(books.text, "acquisition")
T("a chapter says which series it's in", titles(books.text)[0] === "Harbour Lights, Chapter 1" && titles(books.text).length === 3, titles(books.text).join(" | "))
T("a name can't break the catalogue", !books.text.includes("<b>") && !books.text.includes(odd), books.text)
const twice = await ask(hrefs(list.text, "subsection")[1]), saved = await Promise.all(hrefs(twice.text, "acquisition").map(h => ask(h)))
T("two volumes that each start at 1 don't share a name", titles(twice.text).join() === "Two Volumes, Volume 1, Chapter 1,Two Volumes, Volume 2, Chapter 1" && new Set(saved.map(f => f.name)).size === 2, titles(twice.text).join(" | "))
T("only a chapter that's one CBZ can be downloaded", files.length === 2 && stream.length === 3, files.join())
const shown = []; for (const n of [0, 1, 2]) shown.push(await ask(stream[0].replace("{pageNumber}", n)))
T("its pages come in reading order, without what isn't a page", books.text.includes('pse:count="3"') && shown.every((p, i) => p.kind === "image/png" && sha(p.body) === sha(pages[i])))
T("and stop at the last one", (await ask(stream[0].replace("{pageNumber}", 3))).code === 404)
const file = await ask(files[0])
T("a download is the same file, with a name", sha(file.body) === sha(first) && file.kind === "application/vnd.comicbook+zip" && /filename="Harbour Lights, Chapter 1\.cbz"/.test(file.name), file.name)
{ const held = new DatabaseSync(`${data}/yours.db`); held.exec("begin immediate"); const r = await ask(files[1]); held.exec("rollback"); held.close()
  T("and it still comes while Ferry can't write down which one it was", r.code === 200 && r.long === r.body.length && r.body.length > 0, String(r.code)) }
const cover = await ask(hrefs(list.text, "image")[0]); T("there's a cover", cover.code === 200 && cover.kind === "image/png")
T("you can search", titles((await ask("/opds/find?words=harbour")).text).join() === "Harbour Lights" && titles((await ask("/opds/find?words=quiet")).text).length === 0)
run("read", J("shelf", "--series", lights.id).works[0].release, shelf, "--page", "2")
const reading = await ask("/opds/reading"); T("what you're reading is there, and where you are", titles(reading.text).length === 1 && reading.text.includes('pse:lastRead="2"'), reading.text)

// Your place, both ways. KOReader names a book by the MD5 of a few looks at its file, and only sends the MD5 of the password.
const md5 = b => createHash("md5").update(b).digest("hex")
const called = b => md5(Buffer.concat([0, ...Array.from({ length: 11 }, (_, i) => 1024 * 4 ** i)].filter(at => at < b.length).map(at => b.subarray(at, at + 1024))))
const sync = (path, { password = made.password, method = "GET", key = md5(password), body } = {}) => ask(path, { method, body, headers: { accept: "application/vnd.koreader.v1+json", "x-auth-user": "ferry", "x-auth-key": key, ...(body ? { "content-type": "application/json", "content-length": Buffer.byteLength(body) } : {}) } })
const push = (document, progress, percentage, more) => sync("/opds/syncs/progress", { method: "PUT", body: JSON.stringify({ document, progress: String(progress), percentage, device: "Kobo", device_id: "K1" }), ...more })
const pull = async (document, more) => { const r = await sync(`/opds/syncs/progress/${document}`, more); return { code: r.code, ...JSON.parse(r.text || "{}") } }
const works = () => J("shelf", "--series", lights.id).works, one = called(first), file2 = (await ask(files[1])).body, two = called(file2)
T("KOReader's sign-in works", (await sync("/opds/users/auth")).code === 200)
const here = await pull(one)
T("it's told the page you're on in Ferry", here.progress === "2" && Math.abs(here.percentage - 2 / 3) < 1e-9 && here.device === "Ferry" && Math.abs(here.timestamp - Date.now() / 1000) < 600, JSON.stringify(here))
T("and nothing about a chapter you haven't opened", (await pull(two)).percentage === undefined)
// It shows b.png, b1.png, c.png, d.png. Ferry has the first two the other way round.
const put2 = await push(two, 1, 0.25), at2 = works()[1]
T("Ferry goes to the page KOReader was on, though they order pages differently", put2.code === 200 && at2.page === 2 && !at2.done, put2.code + JSON.stringify(at2))
// When it scrolls, it sends the page at the top, and how far the lowest one it shows is.
await push(two, 2, 0.75); T("and when it scrolls past two at once", works()[1].page === 1, String(works()[1].page))
await push(two, 1, 0.25)
const echo = await pull(two); T("and says who it heard that from", echo.device === "Kobo" && echo.device_id === "K1" && echo.progress === "1" && echo.percentage === 0.25, JSON.stringify(echo))
run("read", at2.release, shelf, "--page", "3"); T("until you read on in Ferry", (await pull(two)).progress === "3" && (await pull(two)).device === "Ferry")
await push(two, 4, 1); T("the last page finishes it", works()[1].done)
await push(two, 2, 0.5); T("and going back doesn't undo that", works()[1].done)
run("read", at2.release, shelf, "--page", "3"); T("reading it again in Ferry gives the page, not the end", (await pull(two)).progress === "3")
const before = JSON.stringify(works()), strange = await push("0".repeat(32), 5, 0.5), junk = await sync("/opds/syncs/progress", { method: "PUT", body: "{" }), far = await push(one, 9, 7)
T("a book that isn't from here changes nothing, and doesn't hold up the rest", strange.code === 200 && junk.code === 200 && far.code === 200 && JSON.stringify(works()) === before)
{ const index = new DatabaseSync(`${data}/${readdirSync(data).find(f => /^[0-9a-f]+-.*\.db$/.test(f))}`), look = on => index.exec(`pragma busy_timeout = 5000; update series set checked = ${on} where title = 'Harbour Lights'`)
  look(0); const no = await push(two, 1, 0.25); look(1); index.close(); const was = works()[1].page, yes = await push(two, 1, 0.25)
  T("a place that comes while its series is being looked at is asked for again", no.code === 404 && was === 3 && yes.code === 200 && works()[1].page === 2, `${no.code} ${was} ${yes.code}`) }

// Mihon, through the Komga extension and its own Komga tracker. These are the requests both of them send.
for (const n of ["10.1", "10.2", "11"]) put(`${shelf}/Night Buses/Chapter ${n}.cbz`, zip([["1.png", picture()]]))
run("look", shelf)
const mihon = (path, { password = made.password, cookie, method = "GET", body } = {}) => ask(`/opds${path}`, { method, body, headers: { "user-agent": "Mihon v0.21.3 (app.mihon)", ...(cookie ? { cookie } : { "x-api-key": password }), ...(body ? { "content-type": "application/json", "content-length": Buffer.byteLength(body) } : {}) } })
const find = ({ any = [], words = null, page = 0, ...more } = {}) => mihon(`/api/v1/series/list?page=${page}&sort=metadata.titleSort%2Casc`, { method: "POST", body: JSON.stringify({ condition: { allOf: [{ deleted: { operator: "isFalse" } }, ...any.map(a => ({ anyOf: a }))] }, fullTextSearch: words }), ...more })
const names = r => JSON.parse(r.text).content.map(s => s.metadata.title).join(), status = value => ({ readStatus: { operator: "is", value } })
const mine = await find(), [harbour, buses, volumes] = JSON.parse(mine.text).content, at = s => `/api/v1/series/${s.id}`
T("Mihon lists your series, without what's private", names(mine) === "Harbour Lights,Night Buses,Two Volumes" && JSON.parse(mine.text).last === true, mine.text)
T("and sees private ones only if you said so", names(await find({ password: open.password })) === "Harbour Lights,Night Buses,Quiet Things,Two Volumes")
T("it can search and filter", names(await find({ words: "night" })) === "Night Buses" && names(await find({ words: "quiet" })) === "" && names(await find({ any: [[status("UNREAD"), status("IN_PROGRESS")], [{ libraryId: { operator: "is", value: JSON.parse((await mihon("/api/v1/libraries")).text)[0].id } }]] })) === "Harbour Lights,Night Buses,Two Volumes" && names(await find({ any: [[status("READ")]] })) === "")
T("what Ferry has no answer for finds nothing", names(await find({ any: [[{ seriesStatus: { operator: "is", value: "ENDED" } }]] })) === "" && names(await find({ page: 1 })) === "")
const booksOf = async s => JSON.parse((await mihon(`${at(s)}/books?unpaged=true&media_status=READY&deleted=false`)).text).content
const ofBuses = await booksOf(buses), ofLights = await booksOf(harbour), ofVolumes = await booksOf(volumes)
T("chapters have their own numbers", ofBuses.map(b => b.metadata.numberSort).join() === "10.1,10.2,11" && ofLights.length === 3, JSON.stringify(ofBuses.map(b => b.metadata)))
T("unless they start again in each volume", ofVolumes.map(b => `${b.metadata.numberSort} ${b.metadata.title}`).join() === "1 Volume 1, Chapter 1,2 Volume 2, Chapter 1", JSON.stringify(ofVolumes.map(b => b.metadata)))
const leaves = JSON.parse((await mihon(`/api/v1/books/${ofLights[0].id}/pages`)).text), sheets = []
for (const leaf of leaves) sheets.push(await mihon(`/api/v1/books/${ofLights[0].id}/pages/${leaf.number}`))
T("its pages come in order", leaves.map(l => `${l.number} ${l.mediaType}`).join() === "1 image/png,2 image/png,3 image/png" && sheets.every((p, i) => p.kind === "image/png" && sha(p.body) === sha(pages[i])))
const face = await mihon(`${at(harbour)}/thumbnail`); T("and it has the cover", face.code === 200 && face.kind === "image/png")

const cookie = mine.cookie?.split(";")[0], path = s => `/api/v2/series/${s.id}/read-progress/tachiyomi`, state = async s => JSON.parse((await mihon(path(s), { cookie })).text)
const reach = (s, n, more = { cookie }) => mihon(path(s), { method: "PUT", body: JSON.stringify({ lastBookNumberSortRead: n }), ...more })
T("the cookie for its tracker isn't the password, and only goes back to this", /; Path=\/opds\/api; .*HttpOnly; SameSite=Strict$/.test(mine.cookie) && !mine.cookie.includes(made.password), mine.cookie)
T("the tracker starts at nothing read", JSON.stringify(await state(buses)) === JSON.stringify({ booksCount: 3, booksReadCount: 0, booksUnreadCount: 3, booksInProgressCount: 0, lastReadContinuousNumberSort: 0, maxNumberSort: 11 }), JSON.stringify(await state(buses)))
const doneIn = s => J("shelf", "--series", J("series").series.find(o => o.title === s).id).works.map(w => w.done).join()
// It keeps numbers as floats, so this is how 10.1 comes back.
await reach(buses, 10.1000003814697); T("finishing 10.1 in Mihon finishes it in Ferry, and not 10.2", doneIn("Night Buses") === "true,false,false", doneIn("Night Buses"))
await reach(buses, 0); T("and nothing it says makes it unread", doneIn("Night Buses") === "true,false,false")
await reach(volumes, 2); T("finishing the second volume's first chapter finishes both", doneIn("Two Volumes") === "true,true", doneIn("Two Volumes"))
run("read", J("shelf", "--series", J("series").series.find(o => o.title === "Night Buses").id).works[1].release, shelf)
T("finishing one in Ferry tells Mihon", (await state(buses)).lastReadContinuousNumberSort === 10.2 && (await mihon(at(buses), { cookie })).code === 200)
T("what isn't an answer changes nothing", (await mihon(path(buses), { method: "PUT", body: "{", cookie })).code === 404 && (await reach(buses, "11")).code === 200 && doneIn("Night Buses") === "true,true,false")

// What's private can't be reached by its address either.
const veiled = JSON.parse((await find({ password: open.password })).text).content[2], within = JSON.parse((await mihon(`${at(veiled)}/books?unpaged=true`, { password: open.password })).text).content[0]
const shut = []; for (const p of [at(veiled), `${at(veiled)}/books?unpaged=true`, `${at(veiled)}/thumbnail`, path(veiled), `/api/v1/books/${within.id}/pages`, `/api/v1/books/${within.id}/pages/1`]) shut.push([(await mihon(p)).code, (await mihon(p, { password: open.password })).code])
await reach(veiled, 1); T("Mihon can't get to what's private", shut.every(([no, yes]) => no === 404 && yes === 200) && doneIn("Quiet Things") === "false", JSON.stringify(shut))
const q = await ask(`/opds/series/${hrefs(everything.text, "subsection").find(h => !list.text.includes(h)).split("/").at(-1)}`, { password: open.password })
const hidden = [...hrefs(everything.text, "subsection"), ...hrefs(everything.text, "image"), ...hrefs(q.text, "acquisition"), ...hrefs(q.text, "stream").map(h => h.replace("{pageNumber}", 0))].filter(h => !list.text.includes(h) && !books.text.includes(h))
const seen = []; for (const h of hidden) seen.push([(await ask(h)).code, (await ask(h, { password: open.password })).code])
T("nor can an address for something private be used", seen.length === 4 && seen.every(([no, yes]) => no === 404 && yes === 200), JSON.stringify(seen))

const secret = hidden.find(h => h.includes("/book/") || h.endsWith(".cbz")), private1 = secret && called((await ask(secret, { password: open.password })).body)
await push(private1, 1, 1, { password: open.password })
T("nor can its place", (await pull(private1)).percentage === undefined && (await push(private1, 1, 1)).code === 200 && (await pull(private1, { password: open.password })).percentage === 1, secret)

// A stranger hears what they'd hear about anything.
const nothing = await ask("/nothing", { headers: {} }), same = r => r.code === 404 && r.text === nothing.text
T("nobody else hears that there's a catalogue", same(await ask("/opds", { headers: {} })) && same(await ask("/opds", { password: "a".repeat(16) })) && same(await ask(files[0], { headers: {} })) && same(await ask("/opds", { headers: { authorization: "Bearer x" } })))
T("nor that places are kept", same(await sync("/opds/users/auth", { key: "0".repeat(32) })) && same(await push(one, 1, 0.3, { key: "0".repeat(32) })) && same(await sync(`/opds/syncs/progress/${one}`, { key: "0".repeat(32) })) && same(await sync("/opds/users/create", { method: "POST", body: "{}" })))
T("what syncs your place can't open the catalogue", same(await sync("/opds")) && same(await sync(files[0])))
T("nor that Mihon could read here", same(await find({ password: "a".repeat(16) })) && same(await find({ cookie: "ferry-place=" + "0".repeat(32) })) && same(await ask("/opds/api/v1/libraries", { headers: {} })) && same(await reach(buses, 11, { password: "a".repeat(16) })))
T("its cookie opens your place and nothing else", same(await find({ cookie })) && same(await mihon(`${at(buses)}/books?unpaged=true`, { cookie })) && same(await mihon(`/api/v1/books/${ofLights[0].id}/pages/1`, { cookie })) && same(await ask("/opds", { headers: { cookie } })))
T("the password opens nothing but the catalogue", same(await ask("/")) && same(await ask("/opds/../")) && same(await ask("/opds", { method: "POST" })) && same(await ask("/opds/")))

// Mihon remembers a number for weeks, and says it again. It has to mean what it did, whatever came and went since.
const write = (series, all) => { for (const n of all) put(`${shelf}/${series}/${n}.cbz`, zip([["1.png", picture()]])); run("look", shelf) }
const upTo = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => `Chapter ${a + i}`), called1 = async name => JSON.parse((await find({ words: name })).text).content[0]
const readIn = name => J("shelf", "--series", J("series").series.find(o => o.title === name).id).works.filter(w => w.done).length, sorts = async s => (await booksOf(s)).map(b => b.metadata.numberSort)
write("Old Roads", upTo(50, 60)); const roads = await called1("Old Roads"); await booksOf(roads); await reach(roads, 51)
const two1 = readIn("Old Roads"); write("Old Roads", ["Extra"]); await reach(roads, 51); const two2 = readIn("Old Roads"), all12 = await sorts(roads); await reach(roads, 51)
T("a chapter with no number doesn't change what 51 means", two1 === 2 && two2 === 2 && readIn("Old Roads") === 2 && all12.length === 12 && upTo(50, 60).every(c => all12.includes(Number(c.slice(8)))) && new Set(all12).size === 12, `${two1} ${two2} ${readIn("Old Roads")} ${all12}`)
write("Tall Ships", upTo(10, 40)); const ships = await called1("Tall Ships"); await booksOf(ships); write("Tall Ships", ["Extra", "Chapter 12.5"]); await sorts(ships); await reach(ships, 25)
T("nor what 25 does between 10 and 40, and what came in between isn't read", readIn("Tall Ships") === 16, String(readIn("Tall Ships")))
renameSync(`${shelf}/Tall Ships/Chapter 26.cbz`, `${shelf}/Tall Ships/Chapter 90.cbz`); rmSync(`${shelf}/Tall Ships/Chapter 27.cbz`); run("look", shelf); await sorts(ships)
await reach(ships, 27); const gone1 = readIn("Tall Ships"); await reach(ships, 28)
T("a number whose chapter is gone finishes nothing, and one that moved away isn't before 28", gone1 === 16 && readIn("Tall Ships") === 17, `${gone1} ${readIn("Tall Ships")}`)
// Another edition of chapter 1 turns out to be chapter 3. Both were 1 in Mihon, so nobody knows which one an old 1 means.
write("Far Hills", ["Chapter 1", "Chapter 2", "Chapter 5"]); const hills = await called1("Far Hills"); await booksOf(hills); write("Far Hills", ["Chapter 1 [Other]"]); const both = await sorts(hills)
renameSync(`${shelf}/Far Hills/Chapter 1 [Other].cbz`, `${shelf}/Far Hills/Chapter 3.cbz`); run("look", shelf); await reach(hills, 1); const neither = doneIn("Far Hills"); await reach(hills, 5); const split = doneIn("Far Hills"), apart = await sorts(hills)
await reach(hills, 1.1)
T("an edition that becomes a chapter of its own isn't finished by an old number", both.join() === "1,1,2,5" && neither === "false,false,false,false" && split === "false,true,false,true" && apart.join() === "1.1,2,3,5" && doneIn("Far Hills") === "true,true,false,true", `${both} | ${neither} | ${split} | ${apart} | ${doneIn("Far Hills")}`)
// The same, when Mihon heard of both at once, and the one that moved calls itself what both were called.
write("Twin Rivers", ["Volume 1/Chapter 1", "Volume 1/Chapter 2", "Volume 2/Chapter 1", "Volume 2/Chapter 1 [Other]", "Volume 2/Chapter 2"]); const twins = await called1("Twin Rivers"), pair = await sorts(twins)
renameSync(`${shelf}/Twin Rivers/Volume 2/Chapter 1 [Other].cbz`, `${shelf}/Twin Rivers/Volume 1/Chapter 3.cbz`); run("look", shelf); await reach(twins, 3); const old3 = doneIn("Twin Rivers"), now5 = await sorts(twins); await reach(twins, 3); await reach(twins, 4)
T("nor is one that came at the same time", pair.join() === "1,2,3,3,4" && old3 === "false,false,false,false,false" && now5.join() === "1,2,3.1,3.2,4" && doneIn("Twin Rivers") === "true,true,false,false,true", `${pair} | ${old3} | ${now5} | ${doneIn("Twin Rivers")}`)
write("Low Tide", ["Chapter 4", "Chapter 5", "Chapter 6"]); const tide = await called1("Low Tide"); await booksOf(tide)
renameSync(`${shelf}/Low Tide/Chapter 5.cbz`, `${shelf}/Low Tide/Chapter 50.cbz`); write("Low Tide", ["Chapter 7", "Chapter 8"]); const room = await sorts(tide); await reach(tide, 8)
T("new chapters get numbers after one moved away", room.join() === "4,6,7,8,5" && doneIn("Low Tide") === "true,true,true,true,false", `${room} | ${doneIn("Low Tide")}`)
const kept = [await sorts(roads), await sorts(ships)].join()
stops[0](); for (const f of readdirSync(data).filter(f => /^[0-9a-f]+-.*\.db/.test(f))) rmSync(`${data}/${f}`); run("look", shelf); [, near] = await share(door)
T("numbers stay when Ferry starts again with a new index", [await sorts(roads), await sorts(ships)].join() === kept && (await reach(roads, 51)).code === 200 && readIn("Old Roads") === 2)
{ const ben = await guest(`${lan}:${door}`, await invite(FERRY, shelf, data, `${lan}:${door}`, "Ben"))
  T("somebody you invited doesn't get it by being invited", (await ben.ask("/opds")).startsWith("HTTP/1.1 404")); ben.end() }

{ const at = `${data}/apps.json`, was = readFileSync(at); writeFileSync(at, "{"); const r = run("passwords", shelf); writeFileSync(at, was)
  T("a damaged list isn't an empty one", r.code !== 0 && /is damaged/.test(r.said), r.said) }
// The password is looked up when the question begins, so it can end while the rest is still on its way.
const sent = (path, password, said, part, then) => new Promise((ok, no) => {
  const body = JSON.stringify(said), q = request({ host: lan, port: door, path, method: "PUT", agent: false, headers: { "x-auth-user": "ferry", "x-auth-key": md5(password), "x-api-key": password, "content-type": "application/json", "content-length": Buffer.byteLength(body) } }, s => { let text = ""; s.on("data", d => { text += d }); s.on("end", () => ok({ code: s.statusCode, text, headers: s.headers })) })
  q.on("error", no); q.write(body.slice(0, part)); setTimeout(() => { try { then() } catch (e) { no(e) } q.end(body.slice(part)) }, 1000)
})
const halfway = async (path, password, said, then) => (await sent(path, password, said, 5, then)).code
// All of it is here, but something else is writing, so it waits. The password ends before its turn comes.
const queued = async (path, password, said, then) => {
  const held = new DatabaseSync(`${data}/yours.db`); held.exec("begin immediate"); let early = true, code = 0
  const answer = sent(path, password, said, undefined, () => { code = then(); early = false; held.exec("rollback"); held.close() })
  const r = await answer; return { ...r, waited: !early && code === 0 }
}
{ const slow = J("password", "Slow").password, was = JSON.stringify(works()), at = "/opds/syncs/progress", there = { progress: "1", percentage: 0.25, device: "Kobo", device_id: "K1" }
  const fine = await halfway(at, slow, { document: "0".repeat(32), ...there }, () => {}), code = await halfway(at, slow, { document: two, ...there }, () => run("revoke", "Slow", shelf))
  T("a place that's still coming when its password ends isn't kept", fine === 200 && code === 404 && JSON.stringify(works()) === was, `${fine} ${code} ${works()[1].page}`) }
{ const slow = J("password", "Slow").password, was = doneIn("Night Buses"), at = `/opds${path(buses)}`
  const fine = await halfway(at, slow, { lastBookNumberSortRead: 10.1 }, () => {}), code = await halfway(at, slow, { lastBookNumberSortRead: 11 }, () => run("revoke", "Slow", shelf))
  T("and it's the same for Mihon", fine === 200 && code === 404 && was === "true,true,false" && doneIn("Night Buses") === was, `${fine} ${code} ${doneIn("Night Buses")}`) }
const end1 = () => run("revoke", "Slow", shelf).code, stranger = r => same(r) && r.waited && !r.headers["set-cookie"]
{ const slow = J("password", "Slow").password, at = "/opds/syncs/progress", there = part => ({ document: two, progress: String(part * 4), percentage: part, device: "Kobo", device_id: "K1" })
  const fine = await queued(at, slow, there(0.5), () => 0), was = JSON.stringify(works()), page = works()[1].page, late = await queued(at, slow, there(0.75), end1)
  T("a place that waits its turn while its password ends isn't kept", fine.code === 200 && fine.waited && page === 1 && stranger(late) && JSON.stringify(works()) === was, `${fine.code} ${fine.waited} ${page} ${late.code} ${late.waited} ${works()[1].page}`) }
{ const slow = J("password", "Slow").password, at = `/opds${path(tide)}`
  write("Low Tide", ["Chapter 9", "Chapter 10"]); await booksOf(tide)
  const fine = await queued(at, slow, { lastBookNumberSortRead: 9 }, () => 0), was = doneIn("Low Tide"), late = await queued(at, slow, { lastBookNumberSortRead: 10 }, end1)
  T("nor is one from Mihon", fine.code === 200 && fine.waited && was === "true,true,true,true,true,false,false" && stranger(late) && doneIn("Low Tide") === was, `${fine.code} ${fine.waited} ${was} ${late.code} ${late.waited} ${doneIn("Low Tide")}`) }
// A page that's small on the disk and enormous once it's unpacked. Whoever reads it slowly keeps all of it in memory.
{ const big = Buffer.concat([picture(), Buffer.alloc(40 << 20)]), little = deflateRawSync(big), plain = zip([["1.png", big]]), at = 30 + 5, tail = Buffer.from(plain.subarray(at + big.length))
  for (const [b, o] of [[plain, 0], [tail, 2]]) { b.writeUInt16LE(8, o + 8); b.writeUInt32LE(little.length, o + 18) }
  tail.writeUInt32LE(at + little.length, tail.length - 6); put(`${shelf}/Wide Open/Chapter 1.cbz`, Buffer.concat([plain.subarray(0, at), little, tail])); run("look", shelf)
  const wide = hrefs((await ask(hrefs((await ask("/opds/all")).text, "subsection").at(-1))).text, "stream")[0].replace("{pageNumber}", 0), small = stream[0].replace("{pageNumber}", 0)
  const taste = path => new Promise((ok, no) => { const s = connect(door, lan); s.on("error", no); s.once("data", d => { s.pause(); ok({ code: +d.toString("latin1").slice(9, 12), end: () => s.destroy() }) }); s.write(`GET ${path} HTTP/1.1\r\nhost: ${lan}:${door}\r\nauthorization: ${basic(made.password)}\r\n\r\n`) })
  const slow = await taste(wide), next = await taste(wide), fine = await ask(small)
  const book = wide.match(/[0-9a-f]{64}/)[0], his1 = await mihon(`/api/v1/books/${book}/pages/1`), few = await mihon(`/api/v1/books/${ofLights[0].id}/pages/1`)
  T("and Mihon waits its turn for them too", his1.code === 503 && few.code === 200, `${his1.code} ${few.code}`)
  T("an app that reads slowly can't fill the memory with enormous pages", slow.code === 200 && next.code === 503, `${slow.code} ${next.code}`)
  T("and ordinary ones still come", fine.code === 200 && sha(fine.body) === sha(pages[0]), String(fine.code))
  const [ann, bob, cat] = await Promise.all(["Ann", "Bob", "Cat"].map(async name => guest(`${lan}:${door}`, await invite(FERRY, shelf, data, `${lan}:${door}`, name)))), page = `/f/${sha(big)}`
  const hers = await ann.taste(page), his = await bob.taste(page), hers2 = await cat.taste(`/f/${sha(pages[0])}`)
  T("guests have room of their own, with the same limit", hers === 200 && his === 503 && hers2 === 200, `${hers} ${his} ${hers2}`)
  T("you never wait", (await fetch(`${near}${page}`)).status === 200)
  slow.end(); const again = await taste(wide); T("and the room comes back when they leave", again.code === 200, String(again.code))
  for (const one of [again, next, ann, bob, cat]) one.end() }
const ended = run("revoke", "Kobo", shelf)
T("ending one stops it at once and leaves the other", ended.code === 0 && same(await ask("/opds")) && same(await sync("/opds/users/auth")) && same(await find()) && same(await mihon(path(buses), { cookie })) && same(await ask(stream[0].replace("{pageNumber}", 0))) && (await ask("/opds", { password: open.password })).code === 200, ended.said)
run("spare", `${tmp}/safe.txt`, shelf); const back = run("restore", `${tmp}/safe.txt`, shelf, "--stolen")
T("and a stolen key ends them all", /other app's password has ended/.test(back.said) && readFileSync(`${data}/apps.json`, "utf8").trim() === "[]", back.said)
process.exit(bad ? 1 : 0)
