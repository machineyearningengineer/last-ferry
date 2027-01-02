// A shelf that keeps up with its folder, checked from outside: what you add, change or take out while Ferry is sharing reaches people without starting it again. node ferry/fresh.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { get } from "node:http"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { zip } from "../prototype/onefile.mjs"
import { link as invited, near, keyOf } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-fresh-"), up = []
let bad = 0
process.on("exit", () => { for (const p of up) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const nap = ms => new Promise(ok => setTimeout(ok, ms))
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])
const chapter = (n = 4) => zip(Array.from({ length: n }, (_, i) => [`${i + 1}.png`, picture()]))
const run = (...a) => new Promise(ok => { const p = spawn(FERRY, a); p.on("exit", ok) })
const says = (who, name, ...a) => new Promise(ok => { const p = spawn(FERRY, [name, `${tmp}/${who}`, ...a, "--json", "--data", `${tmp}/${who}-data`]); let said = ""; p.stdout.on("data", d => said += d); p.on("close", () => ok(said)) })
const share = who => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", "0", "--data", `${tmp}/${who}-data`]); up.push(p)
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
// Read from the index itself, because asking Ferry to look would be cheating.
const index = (who, f) => { const at = `${tmp}/${who}-data`, db = new DatabaseSync(`${at}/${readdirSync(at).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`, { readOnly: true }); try { return f(db) } finally { db.close() } }
const own = (who, name) => index(who, db => db.prepare("select value from own where name = ?").get(name)?.value)
// What a stranger would be told right now.
const told = who => JSON.parse(JSON.parse(own(who, "library")).body)
const titles = who => told(who).items.map(i => i.title).sort().join()
const until = async (ok, ms = 25000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(150)) try { if (await ok()) return true } catch {} return false }
const home = async (who, ...names) => { mkdirSync(`${tmp}/${who}`); for (const n of names) writeFileSync(`${tmp}/${who}/${n}.cbz`, chapter()); return share(who) }

await Promise.all([
  (async () => {
    const link = await home("ann", "Low Tide"); const first = own("ann", "library"); await nap(12000)
    T("nothing is signed again while nothing changes", own("ann", "library") === first && titles("ann") === "Low Tide", titles("ann"))
    writeFileSync(`${tmp}/ann/Paper Fox.cbz`, chapter()); const at = Date.now()
    T("a new comic is on the shelf without starting again", await until(() => titles("ann") === "Low Tide,Paper Fox"), `${((Date.now() - at) / 1000).toFixed(1)} s`)
    await run("copy", link, `${tmp}/ben`, "--keep-free", "0", "--data", `${tmp}/ben-data`)
    T("and somebody with the same link gets it", readdirSync(`${tmp}/ben`, { recursive: true }).filter(f => f.endsWith(".cbz")).sort().join() === "Low Tide/Low Tide.cbz,Paper Fox/Paper Fox.cbz")
  })(),
  (async () => {
    await home("amy", "Low Tide", "Paper Fox")
    const was = JSON.stringify(told("amy")); writeFileSync(`${tmp}/amy/Paper Fox.cbz`, chapter(5))
    T("a comic you replaced is signed again", await until(() => JSON.stringify(told("amy")) !== was && titles("amy") === "Low Tide,Paper Fox" && index("amy", db => db.prepare("select count(*) n from page").get().n) === 9))
    rmSync(`${tmp}/amy/Low Tide.cbz`); T("one you took out isn't offered any more", await until(() => titles("amy") === "Paper Fox"))
  })(),
  (async () => {
    await home("cat", "Low Tide"); const dir = `${tmp}/cat/Night Garden`; mkdirSync(dir); let half = false
    for (let n = 1; n <= 6; n++) { writeFileSync(`${dir}/${n}.png`, picture()); for (let i = 0; i < 10; i++) { await nap(200); half ||= titles("cat") !== "Low Tide" } }
    T("half a chapter is never signed, however slowly it lands", !half)
    writeFileSync(`${tmp}/cat/Paper Fox.cbz`, chapter())
    T("then the whole of it is, in one go", await until(() => titles("cat") === "Low Tide,Night Garden,Paper Fox") && index("cat", db => db.prepare("select count(*) n from page").get().n) === 14)
  })(),
  (async () => {
    mkdirSync(`${tmp}/eve`); writeFileSync(`${tmp}/eve/Low Tide.cbz`, chapter())
    const p = spawn(FERRY, ["share", `${tmp}/eve`, "--name", "Eve's shelf", "--port", "0", "--data", `${tmp}/eve-data`]); up.push(p); await new Promise(ok => p.stdout.once("data", ok)); p.kill("SIGKILL"); await new Promise(ok => p.on("exit", ok))
    await says("eve", "pause"); await says("eve", "limit", "--gigabytes", "7"); await run("allow", "https://reader.example", `${tmp}/eve`, "--data", `${tmp}/eve-data`)
    const at = `${tmp}/eve-data`, was = told("eve"), all = async () => [JSON.parse(await says("eve", "state")).paused, JSON.parse(await says("eve", "limit")).limit].join()
    const before = await all(); for (const f of readdirSync(at)) if (/^[0-9a-f]+-/.test(f)) rmSync(`${at}/${f}`)
    const eve = await share("eve"), [door, key] = [near(eve) + "/", keyOf(eve)], now = told("eve"), as = site => new Promise(ok => get(`${door}by/${key}.json`, { headers: { origin: site } }, r => { r.resume(); ok(r.headers["access-control-allow-origin"]) }))
    T("nor does it forget which website you let in", await as("https://reader.example") === "https://reader.example" && !await as("https://other.example"))
    T("an update that makes the index again keeps you paused, limited and called the same", before === "true,7000000000" && await all() === before && now.name === "Eve's shelf" && now.number > was.number && existsSync(`${at}/yours.db`), await all())
  })(),
  (async () => {
    for (const s of ["Low Tide", "Best of"]) { mkdirSync(`${tmp}/fay/${s}`, { recursive: true }); mkdirSync(`${tmp}/fay/${s}/One`) }
    for (let n = 1; n <= 3; n++) { const p = picture(); for (const s of ["Low Tide", "Best of"]) writeFileSync(`${tmp}/fay/${s}/One/${n}.png`, p) }
    const link = await share("fay"), copy = (who, ...a) => new Promise(ok => { const p = spawn(FERRY, ["copy", link, `${tmp}/${who}`, ...a, "--keep-free", "0", "--json", "--data", `${tmp}/${who}-data`]); let said = ""; p.stdout.on("data", d => said += d); p.on("close", () => { const v = JSON.parse(said); ok([v.queued, v.already_had, v.removed, v.coming].join()) }) })
    const all = [await copy("gus"), await copy("gus"), await copy("hal", "--opened"), await copy("hal")]
    T("a chapter in two series comes once, and the counts add up to what they have", told("fay").items.length === 2 && all.join(" ") === "1,1,0,0 0,2,0,0 1,1,0,0 1,1,0,0", all.join(" "))
  })(),
  // A drive that's gone, and one that leaves an empty folder where it was. Each is looked at twice.
  ...[["dan", "a drive that's unplugged doesn't empty your shelf", "and it carries on when it's back"], ["ivy", "nor does an empty folder where the drive was", "and that one carries on too"]].map(async ([who, stays, back]) => {
    await home(who, "Low Tide", "Paper Fox"); const was = own(who, "library")
    renameSync(`${tmp}/${who}`, `${tmp}/${who}-away`); if (who === "ivy") mkdirSync(`${tmp}/${who}`); await nap(12000)
    T(stays, own(who, "library") === was)
    rmSync(`${tmp}/${who}`, { recursive: true, force: true }); renameSync(`${tmp}/${who}-away`, `${tmp}/${who}`); writeFileSync(`${tmp}/${who}/Night Garden.cbz`, chapter())
    T(back, await until(() => titles(who) === "Low Tide,Night Garden,Paper Fox"))
  }),
])
process.exit(bad ? 1 : 0)
