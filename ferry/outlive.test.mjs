// A book outlives its publisher's computer, because a reader chose to keep sharing it. Nobody shares one without choosing to.
// Separate homes that only know each other by invitation. node ferry/outlive.test.mjs
import { spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { fileURLToPath } from "node:url"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { command, png, reporter } from "./fixtures.mjs"
import { guest, keyOf, link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-outlive-"), up = new Map()
const { check: T, exit } = reporter()
process.on("exit", () => { for (const p of up.values()) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const late = setTimeout(() => { console.log("FAIL it took more than two minutes"); process.exit(1) }, 120000)

const ferry = command(FERRY, tmp, true), plain = command(FERRY, tmp)
const share = who => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", "0", "--data", `${tmp}/${who}-data`])
  up.set(who, p); invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up.get(who).on("exit", ok); up.get(who).kill("SIGKILL") })
const invite = async (who, name) => (await ferry(who, "invite", name)).is.link
const copy = (who, link, ...more) => ferry(who, "copy", link, "--keep-free", "0", ...more)
const picture = png(20000)
const put = (who, name, n = 2) => { const at = `${tmp}/${who}/${name}`; mkdirSync(at.slice(0, at.lastIndexOf("/")), { recursive: true }); writeFileSync(at, zip(Array.from({ length: n }, (_, i) => [`${i + 1}.png`, picture()]))) }
const files = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz") && !f.startsWith(".")).sort()
const shown = async who => { const { series, private: kept } = (await ferry(who, "shown")).is; return { seen: series.map(s => s.title).sort(), kept: kept.map(s => s.title).sort(), ids: Object.fromEntries([...series, ...kept].map(s => [s.title, s.id])) } }
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
/** What a guest hears about each of these, whatever `shown` says. */
const answers = async (link, paths) => { const g = await guest(new URL(link.replace("ferry:", "http:")).host, link), all = []; for (const at of paths) all.push(+(await g.ask(at, "HEAD")).split(" ")[1]); g.end(); return all }
const until = async (fine, tries = 150) => { while (tries--) { if (await fine()) return true; await new Promise(ok => setTimeout(ok, 100)) } return false }

for (const who of ["ann", "ben", "cat", "dan", "eve", "phone"]) mkdirSync(`${tmp}/${who}`)
for (const n of [1, 2]) put("ann", `Moon/Moon ${n}.cbz`)
put("ann", "Tide.cbz")
put("ben", "Moon/Moon 1.cbz")
const ann = await share("ann"), key = keyOf(ann), first = await share("ben")

// Ben copies while his own guests are already connected.
const all = (await ferry("ann", "shelf")).is.works, paths = []
for (const w of all) { paths.push(`/f/${w.release}`, `/f/${w.cover}`) }
const listed = await copy("ben", ann, "--later")
T("a guest can't ask for a copy that's still on its way", listed.is.queued === 3 && (await answers(first, paths)).every(code => code === 404))
const got = await ferry("ben", "resume", "--keep-free", "0")
const names = files("ben"), beside = names.map(f => f.split("/")[0]).find(f => /^Moon \(/.test(f))
T("the copies go beside what you share by that name", got.is.copied === 3 && !!beside && names.filter(f => f.startsWith(beside + "/")).length === 2 && names.includes("Moon/Moon 1.cbz"), names.join(", "))
await ferry("ben", "look")
let now = await shown("ben")
T("what you shared before stays shared, and nothing you copied is", now.seen.length === 1 && now.ids[now.seen[0]] === Buffer.from("Moon/").toString("hex") && now.kept.length === 2, JSON.stringify(now))
T("your guests hear nothing of them, even by their fingerprints", (await answers(first, paths)).every(code => code === 404))
await ferry("ben", "public")
T("neither does anybody, once your shelf is public", (await answers(first, paths)).every(code => code === 404))
await ferry("ben", "public", "--off")
const told = await plain("dan", "copy", ann, "--keep-free", "0")
T("a copy says that only you can see it, and how to share it", told.code === 0 && /Only you can see 2 new series/.test(told.said) && /ferry private [0-9a-f]+ --off/.test(told.said), told.said.trim().split("\n").at(-1))

// The index can be made again at any time.
for (const f of readdirSync(`${tmp}/dan-data`)) if (/^[0-9a-f]+-.*\.db/.test(f)) rmSync(`${tmp}/dan-data/${f}`)
await ferry("dan", "look"); now = await shown("dan")
T("they're still private after the index is made again", now.seen.length === 0 && now.kept.length === 2, JSON.stringify(now))

// Ben chooses one, and it's that one only.
const moon = Buffer.from(beside + "/").toString("hex"), moons = all.filter(w => w.series === "Moon")
const chose = await ferry("ben", "private", moon, "--off")
now = await shown("ben")
T("you choose to share one, and only that one", chose.is.private === false && now.seen.length === 2 && now.kept.length === 1, JSON.stringify(now))
put("ann", "Moon/Moon 3.cbz")
await until(async () => (await ferry("ann", "shelf")).is.works.length === 4)
// What Ben signed last, as Ben's guests hear it. A running shelf signs what a copy brought the next time it looks.
const notice = async () => { const g = await guest(new URL(first.replace("ferry:", "http:")).host, first), said = await g.ask(`/by/${keyOf(first)}.json`); g.end(); return said }
const before = await notice(), more = await copy("ben", ann); now = await shown("ben")
T("its next chapter is shared with it", more.is.copied === 1 && more.is.private === 0 && files("ben").filter(f => f.startsWith(beside + "/")).length === 3 && now.seen.length === 2, `${files("ben")}`)

T("your guests are told of that chapter", before.startsWith("HTTP/1.1 200") && await until(async () => { const said = await notice(); return said.startsWith("HTTP/1.1 200") && said !== before }))

// Cat only ever heard of it from Ann, and then Ann is gone for good.
const queued = await copy("cat", await invite("ann", "Cat"), "--later")
await stop("ann"); rmSync(`${tmp}/ann`, { recursive: true }); rmSync(`${tmp}/ann-data`, { recursive: true })
const nobody = await copy("cat", ann)
T("with nobody else to ask, it says what would help", queued.is.queued === 4 && nobody.code === 2 && /kept a copy, ask for an invitation/.test(nobody.said), nobody.said.trim())
const forCat = await invite("ben", "Cat"), rescued = await copy("cat", forCat)
// Ben still keeps "Tide" to himself, so that one goes on waiting for Ann.
const signed = async who => { const out = []; for (const f of files(who)) { const c = await fromCbz(readFileSync(`${tmp}/${who}/${f}`)); out.push(c.missing === 0 && c.release?.by === key) } return out }
T("the publisher is gone, and the reader who kept it finishes the copy", rescued.code === 2 && /1 to copy/.test(rescued.said) && !files("cat").some(f => f.startsWith("Tide")) && (await ferry("cat", "check")).code === 0 && (await signed("cat")).filter(Boolean).length === 3, `${files("cat")}`)
const exact = await ferry("eve", "copy", `ferry:${key}/${moons[0].release}`, "--via", await invite("ben", "Eve"), "--keep-free", "0")
T("somebody new gets one chapter by its publisher's name, signed by the publisher", exact.code === 0 && same(await signed("eve"), [true]) && (await shown("eve")).seen.length === 0, exact.said.trim().slice(0, 200))

// Somebody in between changes what Ben sends. Ben's shelf is public here, so a plain connection will do.
await ferry("ben", "public")
const at = new URL(forCat.replace("ferry:", "http:")).host, ben = keyOf(forCat)
let lie = () => false
const between = createServer(async (ask, answer) => {
  try {
    const real = await fetch(`http://${at}${ask.url}`, { signal: AbortSignal.timeout(5000) }), body = Buffer.from(await real.arrayBuffer())
    if (lie(ask.url)) body[body.length >> 1] ^= 1
    answer.writeHead(real.status, { "content-length": body.length }); answer.end(body)
  } catch { answer.destroy() }
})
await new Promise(ok => between.listen(0, "127.0.0.1", ok)); between.unref()
const through = `http://127.0.0.1:${between.address().port}/?plain#${ben}`
for (const [what, which] of [["the publisher's list", `/f/${moons[0].release}`], ["a page", `/f/${moons[0].cover}`]]) {
  const who = what.replaceAll(/\W/g, ""); mkdirSync(`${tmp}/${who}`); lie = path => path === which
  await copy(who, through); const kept = files(who)
  T(`${what} that was changed on the way is refused`, kept.length === 3 && !kept.includes(`${beside}/${moons[0].title}.cbz`) && (await ferry(who, "check")).code === 0, kept.join(", "))
}
mkdirSync(`${tmp}/fine`); lie = () => false
T("the same way works when nothing is changed", (await copy("fine", through)).code === 0 && files("fine").length === 4, `${files("fine")}`)
await ferry("ben", "public", "--off")

// Ben's own phone shares what Ben shares, and no more. A stranger's shelf isn't one of Ben's devices.
const joined = await ferry("phone", "join", (await ferry("ben", "pair")).is.link)
await copy("phone", `http://${at}/#${ben}`); await ferry("phone", "look")
now = await shown("phone"); const here = await shown("ben")
T("your other device keeps the same choices", joined.code === 0 && same(now.seen, here.seen) && same(now.kept, here.kept), JSON.stringify([now, here]))
put("eve", "Fox/Fox 1.cbz"); const eve = await share("eve"); await ferry("eve", "public")
const stranger = await copy("phone", `http://${new URL(eve.replace("ferry:", "http:")).host}/#${keyOf(eve)}`)
now = await shown("phone")
T("a public shelf isn't taken for one of your devices", stranger.code === 0 && now.kept.includes("Fox") && !now.seen.includes("Fox"), stranger.said.trim().slice(0, 300))

// Ben changes his mind.
await ferry("ben", "private", moon)
T("it can be made private again, and then nobody new gets it", (await answers(forCat, moons.map(w => `/f/${w.release}`))).every(code => code === 404))
clearTimeout(late); exit()
