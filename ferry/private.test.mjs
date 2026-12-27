// What you keep private, checked from outside: a guest who knows exactly what to ask for hears the same as if it had never been
// there, and your own devices still get all of it. node ferry/private.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { networkInterfaces, tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { zip } from "../prototype/onefile.mjs"
import { invite, keyOf, own, proof } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-private-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const lan = Object.values(networkInterfaces()).flat().find(a => a.family === "IPv4" && !a.internal)?.address
if (!lan) { console.log("FAIL this needs a network address"); process.exit(1) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(200)])
const sha = b => createHash("sha256").update(b).digest("hex")
const put = (who, series, n) => { const pages = [1, 2].map(i => [`${i}.png`, picture()]); mkdirSync(`${tmp}/${who}/${series}`, { recursive: true }); writeFileSync(`${tmp}/${who}/${series}/Chapter ${n}.cbz`, zip(pages)); return sha(pages[0][1]) }
const run = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, "--data", `${tmp}/${who}-data`]); let said = ""
  for (const out of [p.stdout, p.stderr]) out.on("data", d => said += d); p.on("close", code => ok({ code, said }))
})
const json = async (who, ...a) => JSON.parse((await run(who, ...a, "--json")).said)
const share = (who, port = "0") => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", port, "--data", `${tmp}/${who}-data`]); let said = ""
  stops.push(() => p.kill("SIGKILL"))
  p.stdout.on("data", d => { said += d; const page = own(said), port = page && new URL(page).port; if (port && /ferry (invite|copy)/.test(said)) ok({ port, page, off: () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") }) }) })
})
const has = who => { try { return readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz")).map(f => f.split("/").at(-2)) } catch { return [] } }

/** A private line of one guest's own. Each answer comes whole, and the line stays open. */
const guest = async (at, link) => {
  const [host, port] = at.split(":"), s = await new Promise((ok, no) => { const s = secure({ port, host, rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
  const ask = (path, method = "GET") => new Promise(ok => {
    if (s.destroyed) throw new Error("The test connection closed before the next request")
    let got = Buffer.alloc(0)
    const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
    const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && (method === "HEAD" || got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1])) over() }
    s.on("data", more); s.on("close", over); s.write(`${method} ${path} HTTP/1.1\r\nhost: ${at}\r\n\r\n`)
  })
  if (link) await ask(`/line/${proof(link, sha(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))))}`)
  return { ask, end: () => s.destroy() }
}
const body = said => said.slice(said.indexOf("\r\n\r\n") + 4), code = said => +said.slice(9, 12), list = said => JSON.parse(JSON.parse(body(said)).body)
/** The shelf as a guest is told about it: its prints, its number and what's on it. */
const shelf = async (g, key) => {
  const now = list(await g.ask(`/by/${key}.json`)), whole = list(await g.ask(`/f/${now.list}`)), parts = whole.parts ?? []
  const items = [...whole.items ?? [], ...(await parts.reduce(async (all, p) => [...await all, ...JSON.parse(body(await g.ask(`/f/${p}`)))], []))]
  return { list: now.list, number: now.number, parts, items }
}

const open = put("ann", "Open", 1), shy = put("ann", "Shy", 1); put("ann", "Shy", 2)
for (let n = 0; n < 300; n++) put("ann", `Long ${n % 6}`, n)
mkdirSync(`${tmp}/desk`)
let ann = await share("ann"); const at = `${lan}:${ann.port}`, link = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Ben"), key = keyOf(link), bare = `http://${at}/#${key}`
const pair = async who => run(who, "join", /ferry:\/\/[^'\s]+pair=[^'\s]+/.exec((await run("ann", "pair")).said)[0].replace(/\/\/[^/]+/, `//${at}`))
const near = (path, headers) => fetch(ann.page + path, { headers })
await run("ben", "copy", link, "--later")
const g = await guest(at, link), before = await shelf(g, key), release = before.items.find(i => i.series === "Shy").release, id = (await json("ann", "series", "--most", "99")).series.find(s => s.title === "Shy").id
T("to start with a guest sees everything", before.items.length === 303 && code(await g.ask(`/f/${shy}`)) === 200)

// The reading-list link copies just the two selected chapters, even on a shelf with parts.
const pile = (await json("ann", "pile", "--name", "Short list", "--series", id)).pile
const limited = await json("ann", "invite", "Sam", "--at", at, "--pile", pile.id)
const sam = await guest(at, limited.link), selection = await shelf(sam, key)
T("the signed pile has only the selected series", limited.chapters === 2 && selection.items.length === 2 && selection.items.every(i => i.series === "Shy"))
T("HEAD sees only pages in the pile", code(await sam.ask(`/f/${shy}`, "HEAD")) === 200 && code(await sam.ask(`/f/${open}`, "HEAD")) === 404)
const pileCopy = await run("sam", "copy", limited.link)
T("a pile invitation copies only the selected chapters", pileCopy.code === 0 && readdirSync(tmp + "/sam", { recursive: true }).filter(f => f.endsWith(".cbz")).length === 2)
T("other series and the main catalogue stay outside the pile", code(await sam.ask(`/f/${open}`)) === 404 && code(await sam.ask(`/f/${before.list}`)) === 404)

// Hidden, while they're on the line and know every print.
const hid = await run("ann", "private", id), after = await shelf(g, key), nothing = await g.ask(`/f/${"0".repeat(64)}`), had = [`/f/${shy}`, `/f/${release}`, `/have/${release}`, `/f/${before.list}`, ...before.parts.filter(p => !after.parts.includes(p)).map(p => `/f/${p}`)]
T("keeping a series private says what that can't do", hid.code === 0 && /already keeps their copy/.test(hid.said), hid.said.trim())
T("making the series private closes its pile catalogue and pages", code(await sam.ask(`/f/${shy}`)) === 404 && code(await sam.ask(`/f/${selection.list}`)) === 404)
T("HEAD loses access on the same lines", await sam.ask(`/f/${shy}`, "HEAD") === nothing && await g.ask(`/f/${shy}`, "HEAD") === nothing)
T("a private series cannot be offered in a pile", (await run("ann", "invite", "Jo", "--pile", pile.id, "--at", at)).code !== 0)
await run("ann","uninvite","Sam")
sam.end()
const more = put("ann", "Shy", 3), number = after.number, told = async (g, paths = had) => (await paths.reduce(async (all, p) => [...await all, [p, await g.ask(p)]], [])).filter(([, said]) => said !== nothing).map(([p]) => p)
T("a guest who has all its prints hears what they'd hear about nothing", (await told(g)).length === 0 && code(nothing) === 404, `${had.length} asked, ${await told(g)}`)
T("it's off the shelf they're told about, with a later number", after.items.length === 301 && !after.items.some(i => i.series === "Shy") && after.number > before.number)
T("everything else is still there", code(await g.ask(`/f/${open}`)) === 200 && code(await g.ask(`/f/${after.parts[0]}`)) === 200)
const shown = await json("ann", "shown", "--most", "3"), rest = await json("ann", "shown", "--after", shown.next); T("and you can see what they see", shown.all === 7 && shown.chapters === 301 && shown.series.length === 3 && shown.series.every(s => s.id) && rest.series.length === 4 && rest.next === null && shown.private.map(s => s.title).join() === "Shy")

// More of it has arrived meanwhile, and nobody can tell.
// The guest keeps asking, because a line that's quiet for 15 seconds is closed.
let heard = false; for (let n = 0; n < 60 && (await near(`/f/${more}`)).status !== 200; n++) { heard ||= await g.ask(`/f/${more}`) !== nothing; await new Promise(ok => setTimeout(ok, 500)) }
T("a new chapter is private too, and yours at once", (await near(`/f/${more}`)).status === 200 && !heard && await g.ask(`/f/${more}`) === nothing)
await new Promise(ok => setTimeout(ok, 1500)); T("a guest can't even tell that something came", (await shelf(g, key)).number === number)

{ const c = await run("cat", "copy", await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Cat"), "--opened"), all = await json("cat", "series", "--most", "99"); T("somebody new never hears of it", c.code === 0 && all.series.length === 7 && !all.series.some(s => s.title === "Shy")) }
// Your own page, and a website you let in.
T("your own page still opens it", (await near(`/f/${release}`)).status === 200); const site = "https://reader.example", lent = (await json("ann", "allow", site)).links[0].slice(0, -1), as = path => fetch(lent + path, { headers: { origin: site } })
{ const news = async at => { const now = JSON.parse(JSON.parse(at).body); return JSON.parse(JSON.parse(await (await near(`/f/${now.list}`)).text()).body) }, all = await news(await (await near(`/by/${key}.json`)).text()), items = [...all.items ?? [], ...(await Promise.all((all.parts ?? []).map(async p => (await near(`/f/${p}`)).json()))).flat()]
  T("and lists it, now that it knows it's you", items.some(i => i.series === "Shy")) }
T("a website open on your computer doesn't", (await as(`/f/${open}`)).status === 200 && (await as(`/f/${shy}`)).status === 404)
await run("ann", "public"); { const s = await fetch(`http://${at}/f/${shy}`), o = await fetch(`http://${at}/f/${open}`); T("nor does anybody at all, when the shelf is public", s.status === 404 && o.status === 200) } await run("ann", "public", "--off")

// Your own devices.
// Another is hidden here just now, and copied from there before they've swapped anything. Both copy at the same time.
const joined = await pair("desk"), long = (await json("ann", "series", "--most", "99")).series.find(s => s.title === "Long 5").id; await run("ann", "private", long); mkdirSync(`${tmp}/tab`); await pair("tab"); await run("ann", "private", long, "--off"); await run("ann", "private", long)
const [copied] = await Promise.all(["desk", "tab"].map(who => run(who, "copy", bare, "--keep-free", "0"))); T("your own device copies all of it", joined.code === 0 && copied.code === 0 && has("desk").filter(s => s === "Shy").length === 3 && has("desk").length === 304, copied.said.trim().split("\n").at(-1))
const desk = await share("desk"), there = `${lan}:${desk.port}`, deans = await invite(FERRY, `${tmp}/desk`, `${tmp}/desk-data`, there, "Dean"), d = await guest(there, deans)
T("and doesn't pass it on to the people invited there", !(await shelf(d, keyOf(deans))).items.some(i => i.series === "Shy") && await d.ask(`/f/${shy}`) === nothing && code(await d.ask(`/f/${open}`)) === 200); d.end()
{ const t = await json("tab", "shown"); T("one that copies it later hears first that it's private", t.private.map(s => s.title).sort().join() === "Long 5,Shy" && has("tab").includes("Long 5"), t.private.map(s => s.title).join()); await run("ann", "private", long, "--off") }

// People become devices, and the other way round.
{ const first = await run("ben", "copy", bare, "--opened"), count = async () => (await json("ben", "series", "--most", "99")).series.find(s => s.title === "Shy")?.chapters ?? 0, was = await count(); await pair("ben"); const now = await run("ben", "copy", bare, "--opened"), sees = await count()
  T("a guest who's paired later gets the rest", first.code === 0 && now.code === 0 && was < 3 && sees === 3, `${was} then ${sees}. ${now.said.trim().split("\n").at(-1)}`)
  await run("ann", "pair", "--again"); const again = await run("ben", "copy", await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Ben again"), "--opened"); T("a device that's only a guest now isn't told the shelf is old", again.code === 0, again.said.trim().split("\n").at(-1)) }

// Packed up and opened somewhere else.
{ await ann.off(); const packed = await run("ann", "pack", `${tmp}/all.ferry`); mkdirSync(`${tmp}/new`); const opened = await run("new", "unpack", `${tmp}/all.ferry`), s = await json("new", "shown"); T("it's still private after a move", packed.code === 0 && opened.code === 0 && s.private.map(s => s.title).join() === "Shy", (packed.said + opened.said).trim().split("\n").at(-1)); ann = await share("ann", ann.port) }

// Shared again.
{ g.end(); const back = await run("ann", "private", id, "--off"), h = await guest(at, link), all = await shelf(h, key); T("shared again, everybody sees it", back.code === 0 && all.items.filter(i => i.series === "Shy").length === 3 && code(await h.ask(`/f/${shy}`)) === 200 && all.number > number, back.said.trim()); h.end() }
process.exit(bad ? 1 : 0)
