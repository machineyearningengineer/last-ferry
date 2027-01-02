// Reading your shelf in another app, checked from outside. The requests are the ones KOReader 2026.07 sends: no session, its
// password in every one, `identity` only, and HEAD before GET. node ferry/apps.test.mjs
import { spawn, spawnSync } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { request } from "node:http"
import { networkInterfaces, tmpdir } from "node:os"
import { fileURLToPath } from "node:url"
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
put(`${shelf}/Harbour Lights/Chapter 2.cbz`, zip([["1.png", picture()], ["ComicInfo.xml", Buffer.from(`<ComicInfo><Title>Salt &amp; "Sea" &lt;b&gt;</Title></ComicInfo>`)]]))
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
const door = await new Promise((ok, no) => {
  const p = spawn(FERRY, ["share", "--network", shelf, "--port", "0", "--data", data]); let said = ""
  const end = () => { if (p.exitCode === null) p.kill("SIGKILL") }; stops.push(end)
  for (const out of [p.stdout, p.stderr]) out.on("data", d => { said += d; const page = own(said); if (page) ok(new URL(page).port) })
  p.on("close", () => no(Error(said)))
})
const made = J("password", "Kobo"), open = J("password", "Mine", "--private")
T("you get an address, a name and a password", new RegExp(`^http://[0-9.]+:${door}/opds$`).test(made.address) && made.user === "ferry" && /^[a-z2-9]{16}$/.test(made.password), JSON.stringify(made.address))
T("the password isn't kept anywhere", !readFileSync(`${data}/apps.json`, "utf8").includes(made.password) && !run("passwords", shelf).said.includes(made.password))
T("one app has one password", /has a password already/.test(run("password", "Kobo", shelf).said))

const basic = password => "Basic " + Buffer.from(`ferry:${password}`).toString("base64")
const ask = (path, { password = made.password, method = "GET", headers } = {}) => new Promise((ok, no) => {
  const q = request({ host: lan, port: door, path, method, headers: headers ?? { "accept-encoding": "identity", authorization: basic(password), "user-agent": "KOReader/2026.07" } }, s => {
    const all = []; s.on("data", d => all.push(d)); s.on("end", () => ok({ code: s.statusCode, kind: s.headers["content-type"], name: s.headers["content-disposition"], long: Number(s.headers["content-length"]), body: Buffer.concat(all), text: Buffer.concat(all).toString() }))
  })
  // Ferry hangs up on a stranger, maybe just as this picks that line again. An app asks once more on a new one, and so does this.
  q.on("error", e => q.reusedSocket && e.code === "ECONNRESET" ? ask(path, { password, method, headers }).then(ok, no) : no(e)); q.end()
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
const cover = await ask(hrefs(list.text, "image")[0]); T("there's a cover", cover.code === 200 && cover.kind === "image/png")
T("you can search", titles((await ask("/opds/find?words=harbour")).text).join() === "Harbour Lights" && titles((await ask("/opds/find?words=quiet")).text).length === 0)
run("read", J("shelf", "--series", lights.id).works[0].release, shelf, "--page", "2")
const reading = await ask("/opds/reading"); T("what you're reading is there, and where you are", titles(reading.text).length === 1 && reading.text.includes('pse:lastRead="2"'), reading.text)

// What's private can't be reached by its address either.
const q = await ask(`/opds/series/${hrefs(everything.text, "subsection").find(h => !list.text.includes(h)).split("/").at(-1)}`, { password: open.password })
const hidden = [...hrefs(everything.text, "subsection"), ...hrefs(everything.text, "image"), ...hrefs(q.text, "acquisition"), ...hrefs(q.text, "stream").map(h => h.replace("{pageNumber}", 0))].filter(h => !list.text.includes(h) && !books.text.includes(h))
const seen = []; for (const h of hidden) seen.push([(await ask(h)).code, (await ask(h, { password: open.password })).code])
T("nor can an address for something private be used", seen.length === 4 && seen.every(([no, yes]) => no === 404 && yes === 200), JSON.stringify(seen))

// A stranger hears what they'd hear about anything.
const nothing = await ask("/nothing", { headers: {} }), same = r => r.code === 404 && r.text === nothing.text
T("nobody else hears that there's a catalogue", same(await ask("/opds", { headers: {} })) && same(await ask("/opds", { password: "a".repeat(16) })) && same(await ask(files[0], { headers: {} })) && same(await ask("/opds", { headers: { authorization: "Bearer x" } })))
T("the password opens nothing but the catalogue", same(await ask("/")) && same(await ask("/opds/../")) && same(await ask("/opds", { method: "POST" })) && same(await ask("/opds/")))
{ const ben = await guest(`${lan}:${door}`, await invite(FERRY, shelf, data, `${lan}:${door}`, "Ben"))
  T("somebody you invited doesn't get it by being invited", (await ben.ask("/opds")).startsWith("HTTP/1.1 404")); ben.end() }

{ const at = `${data}/apps.json`, was = readFileSync(at); writeFileSync(at, "{"); const r = run("passwords", shelf); writeFileSync(at, was)
  T("a damaged list isn't an empty one", r.code !== 0 && /is damaged/.test(r.said), r.said) }
const ended = run("revoke", "Kobo", shelf)
T("ending one stops it at once and leaves the other", ended.code === 0 && same(await ask("/opds")) && same(await ask(stream[0].replace("{pageNumber}", 0))) && (await ask("/opds", { password: open.password })).code === 200, ended.said)
run("spare", `${tmp}/safe.txt`, shelf); const back = run("restore", `${tmp}/safe.txt`, shelf, "--stolen")
T("and a stolen key ends them all", /other app's password has ended/.test(back.said) && readFileSync(`${data}/apps.json`, "utf8").trim() === "[]", back.said)
process.exit(bad ? 1 : 0)
