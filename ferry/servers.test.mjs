// Comics from a server you've connected, checked from outside. The people you invited never hear of them, and what gets you into
// the server is never in anything Ferry says. The pages it serves are what a real Komga and Kavita wrote. node ferry/servers.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { networkInterfaces, tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { zip } from "../prototype/onefile.mjs"
import { invite, keyOf, own, proof } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-servers-"), stops = []
let bad = 0, heard = ""
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const nap = ms => new Promise(ok => setTimeout(ok, ms))
const lan = Object.values(networkInterfaces()).flat().find(a => a.family === "IPv4" && !a.internal)?.address
if (!lan) { console.log("FAIL this needs a network address"); process.exit(1) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(9000)])
const sha = b => createHash("sha256").update(b).digest("hex")
const comic = (pages, info) => zip([...pages.map((p, i) => [`${i + 1}.png`, p]), ...(info ? [["ComicInfo.xml", Buffer.from(info)]] : [])])

// The pretend server. Komga's side wants a name and password, Kavita's has a key in every address.
const KEY = randomBytes(16).toString("hex"), PASSWORD = "Sëcret-" + randomBytes(8).toString("hex"), asked = [], strays = []
const real = name => readFileSync(new URL(`servers/${name}.xml`, import.meta.url), "utf8")
const NAMED = "<ComicInfo><Series>Harbour Lights</Series></ComicInfo>", lights = [1, 2, 3, 4].map(() => [picture(), picture()]), file = {}, page = {}
const stray = createServer((q, s) => { strays.push(q.url); s.end("no") }); await new Promise(ok => stray.listen(0, ok))
const away = `http://localhost:${stray.address().port}`
const feed = (title, books, next = "") => `<feed xmlns="http://www.w3.org/2005/Atom"><title>${title}</title><author><name>Komga</name></author>${next && `<link rel="next" href="${next}"/>`}${books.map(([name, link, type = "application/zip"]) => `<entry><title>${name}</title><link rel="http://opds-spec.org/acquisition" type="${type}" href="${link}"/></entry>`).join("")}</feed>`
const folders = (title, rows) => `<feed xmlns="http://www.w3.org/2005/Atom"><title>${title}</title><author><name>Komga</name></author>${rows.map(([name, link]) => `<entry><title>${name}</title><link rel="subsection" type="application/atom+xml;profile=opds-catalog;kind=navigation" href="${link}"/></entry>`).join("")}</feed>`
const server = createServer((q, s) => {
  asked.push(q.url)
  const path = decodeURI(q.url), at = `http://${q.headers.host}`, kavita = path.startsWith("/api/opds/")
  const known = kavita ? path.startsWith(`/api/opds/${KEY}`) : q.headers.authorization === "Basic " + Buffer.from("mira:" + PASSWORD).toString("base64")
  if (!known) { s.writeHead(401, kavita ? {} : { "www-authenticate": 'Basic realm="Realm"' }); return s.end() }
  const got = file[path] ?? file[path.replace(KEY, "KEY")]
  if (typeof got === "function") return got(s)
  if (got) { const name = path.split("/").at(-1); s.writeHead(200, { "content-type": "application/zip", "content-length": got.length, "content-disposition": `attachment; filename="=?UTF-8?Q?${name}?="; filename*=UTF-8''${encodeURIComponent(name)}` }); return s.end(got) }
  const text = page[path.replace(KEY, "KEY")]
  if (!text) { s.writeHead(404); return s.end() }
  s.writeHead(200, { "content-type": "application/atom+xml" }); s.write(text.slice(0, 40)); s.end(text.slice(40).replaceAll("http://127.0.0.1:25600", at).replaceAll("KEY", KEY))
})
await new Promise(ok => server.listen(0, "127.0.0.1", ok)); const PORT = server.address().port
const K = "/opds/v1.2", links = [...real("komga-series").matchAll(/acquisition" href="http:\/\/127.0.0.1:25600([^"]+)"/g)].map(m => decodeURI(m[1])), series = /rel="self" href="http:\/\/127.0.0.1:25600([^"]+)"/.exec(real("komga-series"))[1]
page[`${K}/catalog`] = folders("Komga OPDS catalog", [["Harbour Lights", series], ["Long Way", `${K}/series/7L`], ["Odd Things", `${K}/series/8O`], ["Elsewhere", `${away}/opds/x`]]).replace("<author>", `<link rel="search" type="application/opensearchdescription+xml" href="${K}/search"/><author>`)
page[`${K}/search`] = real("komga-search"); page[`${K}/series?search=long way`] = folders("Found", [["Long Way", `${K}/series/7L`]])
page[series] = real("komga-series"); links.forEach((link, i) => file[link] = comic(lights[i], NAMED))
page["/api/opds/KEY"] = real("kavita-root"); page["/api/opds/KEY/series/2"] = real("kavita-series")
;[...real("kavita-series").matchAll(/open-access" type="[^"]+" href="([^"]+)"/g)].forEach((m, i) => file[decodeURI(m[1])] = comic(lights[i]))
page["/api/opds/KEY/on-deck"] = folders("On Deck", [["Harbour Lights (4)", "/api/opds/KEY/series/2"]])
const long = [1, 2, 3, 4, 5].map(() => [picture()]); long.forEach((pages, i) => file[`/f/Long Way ${i + 1}.cbz`] = comic(pages))
const row = n => [`Long Way ${n}`, `/f/Long%20Way%20${n}.cbz`]
page[`${K}/series/7L`] = feed("Long Way", [row(1), row(2)], `${K}/series/7L?page=1`); page[`${K}/series/7L?page=1`] = feed("Long Way", [row(3), row(4)], "?page=2"); page[`${K}/series/7L?page=2`] = feed("Long Way", [row(5)], "?page=2")
file["/f/a.cbz"] = Buffer.concat([Buffer.from("Rar!\x1a\x07\x01\0", "latin1"), randomBytes(900)]); file["/f/b.cbz"] = Buffer.from("%PDF-1.7 " + "x".repeat(900)); file["/f/c.cbz"] = Buffer.from("<!doctype html><p>Please log in</p>")
file["/f/d.cbz"] = s => { s.writeHead(302, { location: `${away}/d.cbz` }); s.end() }
page[`${K}/series/8O`] = feed("Odd Things", [["A", "/f/a.cbz"], ["B", "/f/b.cbz"], ["C", "/f/c.cbz"], ["Not here", `${away}/e.cbz`], ["A book", "/f/x.epub", "application/epub+zip"]])
page[`${K}/series/9S`] = feed("Sent On", [["D", "/f/d.cbz"]])

const start = (who, name, a, typed = "") => { const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, "--data", `${tmp}/${who}-data`], { env: { ...process.env, HOME: tmp } }); p.stdin.on("error", () => {}); p.stdin.end(typed); for (const out of [p.stdout, p.stderr]) out.on("data", d => heard += d); return p }
const run = (who, name, a = [], typed) => new Promise(ok => { const p = start(who, name, a, typed); let said = "", out = ""; for (const from of [p.stdout, p.stderr]) from.on("data", d => said += d); p.stdout.on("data", d => out += d); p.on("close", code => ok({ code, out, said: said.trim() })) })
const json = async (who, name, ...a) => { const r = await run(who, name, [...a, "--json"]); try { return JSON.parse(r.out) } catch { throw Error(`${name}: ${r.said}`) } }
const share = (who, local = false) => new Promise(ok => { const p = start(who, "share", [...(local ? [] : ["--network"]), "--port", "0"]); let said = ""; stops.push(() => p.kill("SIGKILL")); p.stdout.on("data", d => { said += d; const page = own(said); if (page && (local || /ferry (invite|copy)/.test(said))) ok({ page, port: new URL(page).port }) }) })
const files = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => /\.(cbz|part)$/.test(f)).sort()
/** Opens the server and presses each of these in turn. */
const go = async (at, ...names) => { let now = await json("ann", "browse", "--at", at); for (const name of names) now = await json("ann", "browse", "--at", now.folders.find(f => f.title.startsWith(name)).at); return now }
const guest = async (port, link, host = lan) => {
  const s = await new Promise((ok, no) => { const s = secure({ port, host, rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
  const ask = path => new Promise(ok => {
    if (s.destroyed) throw new Error("The test connection closed before the next request")
    let got = Buffer.alloc(0)
    const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
    const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1]) over() }
    s.on("data", more); s.on("close", over); s.write(`GET ${path} HTTP/1.1\r\nhost: ${host}:${port}\r\n\r\n`)
  })
  await ask(`/line/${proof(link, sha(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))))}`)
  return { ask, end: () => s.destroy() }
}

// Ann shares a folder called Harbour Lights already, and its comics say the series has another name.
mkdirSync(`${tmp}/ann/Harbour Lights`, { recursive: true })
for (const n of [1, 2]) writeFileSync(`${tmp}/ann/Harbour Lights/Chapter ${n}.cbz`, comic([picture()], "<ComicInfo><Series>港の灯</Series></ComicInfo>"))
const ann = await share("ann"), link = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, `${lan}:${ann.port}`, "Ben"), key = keyOf(link), g = await guest(ann.port, link)
const news = () => g.ask(`/by/${key}.json`), first = await news(), nothing = await g.ask(`/f/${"0".repeat(64)}`)
const near = async print => (await fetch(`${ann.page}/f/${print}`)).status

// Getting in.
const at = `http://127.0.0.1:${PORT}`
{ const none = await run("ann", "connect", [], at + "\n"), wrong = await run("ann", "connect", ["--user", "mira", "--password"], `${at}\nnope\n`)
  T("it says what's missing, or that the password is wrong", none.code === 2 && /Add --user/.test(none.said) && wrong.code === 2 && /doesn't know that name and password/.test(wrong.said), wrong.said) }
{ const r = await run("ann", "connect", ["--user", "mira", "--password"], `${at}\n${PASSWORD}\n`), k = await run("ann", "connect", [], `${at}/api/opds/${KEY}\n`), all = await json("ann", "browse")
  T("Komga is found by its address, and Kavita by its link", r.code === 0 && k.code === 0 && all.servers.map(s => s.title).join() === "Komga,Kavita", r.said)
  T("only you can read what gets you in", (statSync(`${tmp}/ann-data/servers.json`).mode & 0o777) === 0o600) }
{ const r = await run("ann", "connect", [PASSWORD], ""); T("a password typed into the command is refused, not used", r.code === 2); }
{ const p = spawn(FERRY, ["mcp", `${tmp}/ann`, "--data", `${tmp}/ann-data`], { env: { ...process.env, HOME: tmp } }); let said = ""; p.stdout.on("data", d => said += d); const _meta = { "io.modelcontextprotocol/protocolVersion": "2026-07-28" }, call = (id, name, args) => JSON.stringify({ jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args, _meta } })
  p.stdin.end([call(1, "browse", { at: "Kavita" }), call(2, "connect", { address: at }), call(3, "disconnect", { server: "Komga" })].join("\n") + "\n"); await new Promise(ok => p.on("close", ok)); heard += said
  const denied = said.trim().split("\n").map(l => JSON.parse(l))
  T("server connections stay outside the shelf tools", denied.length === 3 && [1, 2, 3].every(id => denied.filter(r => r.id === id && r.error?.code === -32602).length === 1)) }

// Looking around.
{ const top = await go("Komga"), found = await json("ann", "browse", "--at", "Komga", "--words", "long way"); T("you see what's on it, and nothing that leads to another server", top.folders.map(f => f.title).join() === "Harbour Lights,Long Way,Odd Things" && found.folders[0].title === "Long Way") }

// Keeping a series while a guest listens the whole time.
const lit = await go("Komga", "Harbour Lights"); let on = true, same = true, times = 0
const listening = (async () => { while (on) { same &&= await news() === first; times++; await nap(5) } })()
const kept = await json("ann", "keep", lit.at), prints = lights.flat().map(sha); for (let n = 0; n < 60 && await near(prints[0]) !== 200; n++) await nap(250)
await nap(1500); on = false; await listening
T("a whole series is kept", kept.kept === 4 && kept.series.length === 1 && kept.series[0].private && files("ann").length === 6, JSON.stringify(kept.series))
T("beside the folder you share, not in it", files("ann").filter(f => f.startsWith("Harbour Lights (Komga)/")).length === 4 && files("ann").filter(f => f.startsWith("Harbour Lights/")).length === 2, files("ann").at(0))
T("a guest who listened all along heard nothing", same && times > 20, `asked ${times} times, ${same ? "always the same answer" : "and the answer changed"}`)
T("and one who knows its prints hears what they'd hear about nothing", (await prints.reduce(async (all, p) => [...await all, await g.ask(`/f/${p}`)], [])).every(said => said === nothing) && await near(prints[7]) === 200)
{ const again = await json("ann", "keep", lit.at), other = await go("Kavita", "On Deck", "Harbour Lights"), same = await json("ann", "keep", other.at), now = await go("Komga", "Harbour Lights")
  T("keeping it twice, or from another server, adds nothing", again.had === 4 && same.had === 4 && again.kept + same.kept === 0 && files("ann").length === 6 && now.books.every(b => b.here)) }

// A long one, whose third comic is cut off the first time.
{ const whole = file["/f/Long Way 3.cbz"], way = await go("Komga", "Long Way"); file["/f/Long Way 3.cbz"] = s => { s.writeHead(200, { "content-length": whole.length }); s.write(whole.subarray(0, 4000)); setTimeout(() => s.destroy(), 100) }
  const cut = await run("ann", "keep", [way.at]), here = files("ann").filter(f => f.includes("Long")); file["/f/Long Way 3.cbz"] = whole
  T("a comic that's cut off isn't kept, and it says so", cut.code === 1 && here.length === 2 && !files("ann").some(f => f.endsWith(".part")) && /stopped halfway/.test(cut.said), cut.said.split("\n").at(-1))
  const rest = await json("ann", "keep", way.at); T("the same command gets the rest, from every page of the list", rest.kept === 3 && rest.had === 2 && files("ann").filter(f => f.startsWith("Long Way/")).length === 5) }

// Kept for later: the plug is pulled halfway through, and what's private stays private all along.
{ const many = Array.from({ length: 6 }, () => [picture()]); many.forEach((pages, i) => file[`/f/Night ${i + 1}.cbz`] = comic(pages))
  page[`${K}/series/5N`] = feed("Night Garden", many.map((_, i) => [`Night ${i + 1}`, `/f/Night%20${i + 1}.cbz`])); page[`${K}/catalog`] = page[`${K}/catalog`].replace("</feed>", `<entry><title>Night Garden</title><link rel="subsection" type="application/atom+xml;kind=navigation" href="${K}/series/5N"/></entry></feed>`)
  const whole = file["/f/Night 3.cbz"], before = await news(); file["/f/Night 3.cbz"] = s => { s.writeHead(200, { "content-length": whole.length }); s.write(whole.subarray(0, 4000)) }
  const way = await go("Komga", "Night Garden"), asked = await json("ann", "keep", way.at, "--later"), waits = await json("ann", "coming"), p = start("ann", "resume", [])
  for (let n = 0; n < 150 && !(files("ann").filter(f => /^Night Garden\/.*\.cbz$/.test(f)).length === 2 && files("ann").some(f => f.endsWith(".part"))); n++) await nap(100)
  const half = await json("ann", "coming"), died = new Promise(ok => p.on("close", ok)); p.kill("SIGKILL"); await died; file["/f/Night 3.cbz"] = whole
  const rest = await json("ann", "resume"), done = await json("ann", "coming")
  T("asking for later only writes it down", asked.id === waits.coming[0].id && waits.coming[0].comics === 0 && waits.coming[0].from === "Komga")
  T("a pulled plug loses only the comic it was on", half.coming[0].have === 2 && half.coming[0].comics === 6 && rest.kept === 4 && rest.left === 0 && done.coming.length === 0 && files("ann").filter(f => f.startsWith("Night Garden/")).length === 6 && !files("ann").some(f => f.endsWith(".part")), JSON.stringify([half.coming[0], rest]))
  T("and the people you invited hear nothing of it", await news() === before && await g.ask(`/f/${sha(many[0][0])}`) === nothing)
  await json("ann", "remove", (await json("ann", "series", "--most", "99")).series.find(s => s.title === "Night Garden").id, "--everywhere") }

// What isn't a comic, and what leads away.
{ const odd = await go("Komga", "Odd Things"), r = await run("ann", "keep", [odd.at]), says = ["a CBR", "a PDF", "isn't a comic", "an EPUB"]
  T("what it can't open is named and left out", r.code === 1 && says.every(s => r.said.includes(s)) && !files("ann").some(f => f.includes("Odd")), r.said.split("\n").slice(1).map(l => l.trim()).join("; "))
  page[`${K}/catalog`] = page[`${K}/catalog`].replace("Odd Things", "Sent On").replace("/series/8O", "/series/9S"); const sent = await run("ann", "keep", [(await go("Komga", "Sent On")).at]); T("nothing is ever asked of another website", strays.length === 0 && /another website/.test(sent.said), sent.said) }

// Removed from all your devices, and then you want one back.
{ const id = (await json("ann", "series", "--most", "99")).series.find(s => s.title === "Long Way").id, gone = await json("ann", "remove", id, "--everywhere"), way = await go("Komga", "Long Way"), all = await json("ann", "keep", way.at)
  T("what you removed doesn't come back with the rest", gone.removed === 5 && all.kept === 0 && all.removed === 5 && !files("ann").some(f => f.startsWith("Long Way/")))
  const one = await json("ann", "keep", way.at, "--book", way.books[1].book), left = files("ann").filter(f => f.startsWith("Long Way")); T("unless you ask for that one, and then there's one of it", one.kept + one.had === 1 && left.length === 1 && (await json("ann", "shown")).private.some(s => s.title === "Long Way"), JSON.stringify([one, left])) }

// Another device of yours shares a series by that name, and a guest of its own listens while it copies what you kept.
{ mkdirSync(`${tmp}/pad/Long Way`, { recursive: true }); const own = picture(), next = picture(); writeFileSync(`${tmp}/pad/Long Way/Chapter 9.cbz`, comic([own]))
  const at = `${lan}:${ann.port}`, joined = await run("pad", "join", [/ferry:\/\/[^'\s]+pair=[^'\s]+/.exec((await run("ann", "pair")).said)[0].replace(/\/\/[^/]+/, `//${at}`)]), pad = await share("pad"), d = await guest(pad.port, await invite(FERRY, `${tmp}/pad`, `${tmp}/pad-data`, `${lan}:${pad.port}`, "Dean"))
  const all = [...prints, sha(long[1][0])], none = await d.ask(`/f/${"0".repeat(64)}`); let on = true, quiet = true, times = 0; const listening = (async () => { while (on) { for (const p of all) quiet &&= await d.ask(`/f/${p}`) === none; times++; await nap(5) } })()
  const copied = await run("pad", "copy", [`http://${at}/#${key}`]); await nap(1500); on = false; await listening
  const shown = await json("pad", "shown"), within = name => files("pad").filter(f => f.startsWith(name + "/")).length, sees = async p => (await d.ask(`/f/${sha(p)}`)).startsWith("HTTP/1.1 200")
  T("your other device copies it apart from what you share there", joined.code === 0 && copied.code === 0 && within("Long Way") === 1 && within("Long Way (Komga)") === 1 && within("Harbour Lights (Komga)") === 4, files("pad").join("; "))
  T("and its guests hear nothing of it either", quiet && times > 5 && await sees(own), `asked ${times} times`)
  // You share it there, and the next one goes with it.
  await run("pad", "private", [shown.private.find(s => s.title.startsWith("Long Way")).id, "--off"]); file["/f/Long Way 6.cbz"] = comic([next]); page[`${K}/series/7L`] = feed("Long Way", [row(6)])
  const six = await json("ann", "keep", (await go("Komga", "Long Way")).at); await run("pad", "copy", [`http://${at}/#${key}`]); let seen = false; for (let n = 0; n < 40 && !seen; n++) { seen = await sees(next); await nap(250) }
  T("once you share it there, the next one goes with it", six.kept === 1 && within("Long Way (Komga)") === 2 && seen && await g.ask(`/f/${sha(next)}`) === nothing, files("pad").join("; "))
  // Making room. What you kept stays where you kept it, because being on the server isn't enough. The copy may go.
  const lights = async who => (await json(who, "shown")).private.find(s => s.title.startsWith("Harbour Lights")), here = await run("ann", "remove", [(await lights("ann")).id]), id = (await lights("pad")).id
  T("a comic from a server stays on the device you kept it on", here.code === 1 && /you added it yourself/.test(here.said) && files("ann").filter(f => f.startsWith("Harbour Lights (Komga)/")).length === 4, here.said.split("\n").at(-1))
  let room; for (let n = 0; n < 60; n++) { room = await run("pad", "remove", [id]); if (room.code === 0) break; await nap(500) }
  let hushed = true; for (const p of prints) hushed &&= await d.ask(`/f/${p}`) === none
  T("your other device can let its copy go, and it's still private there", room.code === 0 && within("Harbour Lights (Komga)") === 0 && !!await lights("pad") && hushed, room.said.split("\n").at(-1)); d.end() }

// Sharing it is your choice, and lasts.
{ await run("ann", "private", [kept.series[0].id, "--off"]); for (let n = 0; n < 40 && await news() === first; n++) await nap(250)
  T("once you share it, they see it", await news() !== first && (await g.ask(`/f/${prints[0]}`)).startsWith("HTTP/1.1 200")) }

await run("ann", "disconnect", ["Komga"]); await run("ann", "disconnect", ["Kavita"])
T("a server you drop leaves nothing behind, and your comics stay", !readFileSync(`${tmp}/ann-data/servers.json`, "utf8").includes(PASSWORD) && files("ann").length === 8 && (await json("ann", "browse")).servers.length === 0, `${files("ann").length}`)
g.end()

// A separate loopback shelf. Its ordinary folder and the first server series have the same name.
{
  const who = "scope", host = "127.0.0.1", ownPage = picture()
  mkdirSync(`${tmp}/${who}/Harbour Lights`, { recursive: true })
  writeFileSync(`${tmp}/${who}/Harbour Lights/Chapter 9.cbz`, comic([ownPage]))
  const { port } = await share(who, true)
  const visitor = await guest(port, await invite(FERRY, `${tmp}/${who}`, `${tmp}/${who}-data`, `${host}:${port}`), host)
  const sees = async bytes => (await visitor.ask(`/f/${sha(bytes)}`)).startsWith("HTTP/1.1 200")
  const visible = async (bytes, want) => {
    for (let i = 0; i < 40; i++) { if (await sees(bytes) === want) return true; await nap(150) }
    return false
  }
  const connect = await run(who, "connect", ["--user", "mira", "--password"], `${at}\n${PASSWORD}\n`)
  const catalogue = await json(who, "browse", "--at", "Komga")
  const keep = async title => (await json(who, "keep", catalogue.folders.find(f => f.title === title).at)).series[0]
  const harbour = await keep("Harbour Lights"), way = await keep("Long Way")
  const second = picture()
  page["/other/catalog"] = folders("Other", [["Dawn", "/other/series/1"]])
  page["/other/series/1"] = feed("Dawn", [["Chapter 1", "/other/dawn.cbz"]])
  file["/other/dawn.cbz"] = comic([second])
  await run(who, "connect", ["--name", "Other", "--user", "mira", "--password"], `${at}/other/catalog\n${PASSWORD}\n`)
  const other = (await json(who, "browse", "--at", "Other")).folders[0]
  const dawn = (await json(who, "keep", other.at)).series[0]
  const report = (...flags) => json(who, "server-sharing", "Komga", ...flags)
  const rejected = async (...flags) => [1, 2].includes((await run(who, "server-sharing", ["Komga", ...flags])).code)
  const apply = (flag, preview) => report(flag, "--confirm", preview.confirm)
  const fromServer = lights[0][0], original = asked.length
  const before = await report(), preview = await report("--share")
  T("one server lists just its private folders", connect.code === 0 && before.server === "Komga" && before.public === false &&
    before.series.length === 2 && [harbour.id, way.id].every(id => before.series.some(s => s.id === id && s.private && s.title)))
  T("a preview does not share anything", preview.applied === false && /^[a-f0-9]{64}$/.test(preview.confirm) &&
    await sees(ownPage) && !await sees(fromServer))
  T("a wrong print or a different decision cannot apply the preview",
    await rejected("--confirm", preview.confirm) && await rejected("--share", "--hide") &&
    await rejected("--share", "--confirm", "0".repeat(64)) && await rejected("--hide", "--confirm", preview.confirm) &&
    (await report()).series.every(s => s.private) && !await sees(fromServer))
  await invite(FERRY, `${tmp}/${who}`, `${tmp}/${who}-data`, `${host}:${port}`, "Later visitor")
  T("a new guest invalidates the preview", await rejected("--share", "--confirm", preview.confirm) &&
    (await report()).series.every(s => s.private) && !await sees(fromServer))
  const updated = await report("--share")
  await json(who, "private", way.id, "--off")
  T("a change to one folder invalidates the preview", await rejected("--share", "--confirm", updated.confirm) &&
    (await report()).series.find(s => s.id === harbour.id).private && !await sees(fromServer))
  const shared = await apply("--share", await report("--share"))
  const oldHide = await report("--hide")
  T("the guest can read confirmed folders while the shelf stays invite-only", shared.applied === true && shared.public === false &&
    shared.series.length === 2 && shared.series.every(s => !s.private) && await visible(fromServer, true) && await sees(ownPage))
  const others = await json(who, "server-sharing", "Other")
  T("the second server stays private", others.series.length === 1 && others.series[0].id === dawn.id && others.series[0].private && !await sees(second))
  T("sharing and inspecting never contacted the server", asked.length === original)
  const latePage = picture()
  page[`${K}/series/5N`] = feed("Night Garden", [["Night 7", "/f/late.cbz"]])
  file["/f/late.cbz"] = comic([latePage])
  const later = await keep("Night Garden"), afterKeep = asked.length
  const current = await report()
  T("a new series stays private and invalidates the old folder list", later.private && current.series.length === 3 &&
    current.series.find(s => s.id === later.id).private && !await sees(latePage) &&
    await rejected("--hide", "--confirm", oldHide.confirm) && await sees(fromServer))
  const hidden = await apply("--hide", await report("--hide"))
  T("hiding withdraws guest access without touching the independent namesake", hidden.applied === true &&
    hidden.series.length === 3 && hidden.series.every(s => s.private) && await visible(fromServer, false) && await sees(ownPage))
  const clean = await report("--share"), mixed = picture()
  writeFileSync(`${tmp}/${who}/Long Way/Chapter 99.cbz`, comic([mixed]))
  await json(who, "look")
  T("adding an independent chapter blocks sharing the mixed folder and the rest of the batch",
    await rejected("--share", "--confirm", clean.confirm) && await rejected("--share") &&
    (await report()).series.every(s => s.private) && !await sees(mixed) && !await sees(fromServer))
  T("hiding and checking freshness never contacted the server", asked.length === afterKeep)
  visitor.end()
}
{ const left = readdirSync(`${tmp}/ann-data`).filter(f => statSync(`${tmp}/ann-data/${f}`).isFile()).filter(f => { const raw = readFileSync(`${tmp}/ann-data/${f}`); return [KEY, PASSWORD, `:${PORT}`].some(s => raw.includes(s)) })
  T("no key, password or address was ever said or written elsewhere", ![KEY, PASSWORD, `:${PORT}`].some(s => heard.includes(s)) && left.length === 0, left.join()) }
process.exit(bad ? 1 : 0)
