// Your own chapters on all your devices, checked from outside: real ferries that fetch from each other by themselves, are
// killed halfway, and stop once a device is removed. node ferry/everywhere.test.mjs
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { guest, link as invited } from "./invited.mjs"
import { DatabaseSync } from "node:sqlite"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-everywhere-"), stops = new Map()
const { check: T, exit } = reporter()
process.on("exit", () => { for (const stop of stops.values()) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const wait = ms => new Promise(ok => setTimeout(ok, ms))
const until = async (yes, most = 30000) => { for (const end = Date.now() + most; Date.now() < end; await wait(100)) { const is = await yes(); if (is) return is } return null }

const ferry = command(FERRY, tmp, true)
const share = (who, port = 0) => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", `${port}`, "--data", `${tmp}/${who}-data`])
  stops.set(who, () => new Promise(gone => { if (p.exitCode !== null || p.signalCode) return gone(); p.on("exit", gone); p.kill("SIGKILL") }))
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const files = who => readdirSync(`${tmp}/${who}`).filter(d => !d.startsWith(".")).flatMap(d => readdirSync(`${tmp}/${who}/${d}`).filter(f => f.endsWith(".cbz")).map(f => `${d}/${f}`)).sort()
const has = (who, name) => existsSync(`${tmp}/${who}/${name}.cbz`)
const book = (pages = 4, size = 20000) => { const one = png(size); return zip(Array.from({ length: pages }, (_, n) => [`${n + 1}.png`, one()])) }
const add = (who, name, what = book()) => { mkdirSync(`${tmp}/${who}/${name.split("/")[0]}`, { recursive: true }); writeFileSync(`${tmp}/${who}/${name}.cbz`, what) }
const works = async who => (await ferry(who, "series")).is.series.reduce(async (all, s) => [...await all, ...(await ferry(who, "shelf", "--series", s.id)).is.works.map(w => ({ ...w, series: s.title }))], [])
const work = async (who, label) => (await works(who)).find(w => w.label === label)

for (const who of ["desk", "phone"]) mkdirSync(`${tmp}/${who}`)
add("desk", "Night Garden/Chapter 1"); add("phone", "Low Tide/Chapter 1")
const at = await share("desk"), phoneAt = await share("phone"), port = new URL(at).port, phonePort = new URL(phoneAt).port
await ferry("phone", "sync", "--as", "phone")
await ferry("phone", "join", (await ferry("desk", "pair")).is.link)
await ferry("phone", "sync")

T("what was on the phone comes to the computer by itself", await until(() => has("desk", "Low Tide/Chapter 1")), files("desk").join())
{ const began = Date.now(); add("phone", "Low Tide/Chapter 2")
  T("so does what you add there later", await until(() => has("desk", "Low Tide/Chapter 2")), `${((Date.now() - began) / 1000).toFixed(1)} s`)
  T("with the same pages", readFileSync(`${tmp}/desk/Low Tide/Chapter 2.cbz`).length > 80000 && (await work("desk", "Chapter 2"))?.release === (await work("phone", "Chapter 2"))?.release) }
{ await wait(1500); T("the phone isn't sent the computer's files", files("phone").length === 2 && (await works("phone")).length === 2, files("phone").join())
  await ferry("phone", "sync", "--shelves"); const listed = await work("phone", "Chapter 1") && (await works("phone")).filter(w => w.away)
  T("it can list them, with none of the files", listed.length === 1 && listed[0].series === "Night Garden" && files("phone").length === 2)
  const r = await ferry("phone", "sync", "--bring", "everything"); T("a choice that doesn't exist is refused", r.code === 2 && /phones, all, none/.test(r.said), r.said.trim().slice(0, 80))
  await ferry("phone", "sync", "--bring", "all", "--shelves"); await stops.get("phone")(); await share("phone", phonePort)
  T("and it gets them all once you ask for that", await until(() => has("phone", "Night Garden/Chapter 1")), files("phone").join())
  add("desk", "Night Garden/Chapter 2"); T("new ones too", await until(() => has("phone", "Night Garden/Chapter 2"))) }

{ const one = await work("desk", "Chapter 2").then(async () => (await works("desk")).find(w => w.series === "Low Tide" && w.label === "Chapter 2"))
  const r = await ferry("desk", "where", one.release); T("it says which devices have a chapter, and asks them", r.is.here && r.is.devices.length === 1 && r.is.devices[0].has && r.is.devices[0].asked && r.is.devices[0].ago === 0, JSON.stringify(r.is.devices))
  await stops.get("phone")(); await wait(1100); const old = (await ferry("desk", "where", one.release)).is.devices[0]; T("with that one off, it says when it last had it", old.has && !old.asked && old.ago >= 1, JSON.stringify(old))
  const sync = await ferry("desk", "sync"); T("a phone that's asleep isn't trouble", sync.code === 0 && sync.is.devices[0].why === null && sync.is.devices[0].link === null, sync.said.slice(0, 160))
  await share("phone", phonePort) }

// Taken off the computer to make room, it stays off until you open it.
{ await until(async () => (await ferry("desk", "sync")).is.devices[0].link); const one = (await works("desk")).find(w => w.series === "Low Tide" && w.label === "Chapter 1"); const gone = await ferry("desk", "remove", one.release)
  add("phone", "Low Tide/Chapter 3"); await until(async () => (await work("desk", "Chapter 3"))?.away === "") // on its shelf, and not only in its folder
  rmSync(`${tmp}/desk/Low Tide/Chapter 3.cbz`); await ferry("desk", "look"); add("phone", "Low Tide/Chapter 4"); await until(() => has("desk", "Low Tide/Chapter 4"))
  T("neither does one you deleted", has("desk", "Low Tide/Chapter 4") && !has("desk", "Low Tide/Chapter 3"))
  T("a chapter you made room with doesn't come back by itself", gone.code === 0 && !has("desk", "Low Tide/Chapter 1"), `${gone.said.trim().slice(0, 90)} | ${files("desk").join()}`) }

// Broken off halfway, from each end. A slow line stands between them, so there is a halfway.
const PAGES = 6, SIZE = 3_000_000, total = PAGES * SIZE, MB = n => `${(n / 1e6).toFixed(1)} MB`
const partial = who => { const dir = `${tmp}/${who}/.ferry-coming/pages`; return existsSync(dir) ? readdirSync(dir).reduce((n, f) => { try { return n + statSync(`${dir}/${f}`).size } catch { return n } }, 0) : 0 }
const own = (who, sql, ...args) => { const home = `${tmp}/${who}-data`, db = new DatabaseSync(`${home}/${readdirSync(home).find(f => /^[0-9a-f]+-.*\.db$/.test(f))}`, { timeout: 5000 }); try { return db.prepare(sql).all(...args) } finally { db.close() } }
let sent = 0
const slow = createServer(a => {
  const b = connect(phonePort, "127.0.0.1"); let free = 0
  for (const s of [a, b]) { s.on("error", () => {}); s.on("close", () => { a.destroy(); b.destroy() }) }
  a.pipe(b)
  // About 1.5 MB a second for each line, and only as much read ahead as that takes.
  b.on("data", d => { sent += d.length; a.write(d); b.pause(); free = Math.max(free, Date.now()) + d.length / 1500; setTimeout(() => b.resume(), free - Date.now()) })
})
await new Promise(ok => slow.listen(0, "127.0.0.1", ok))
{ // The computer is told that it found the phone again, and it's the slow line.
  const said = own("phone", "select value from own where name = 'door'")[0].value, id = (await ferry("desk", "sync")).is.devices[0].id
  own("desk", "insert or replace into own (name, value) values (?, ?)", `near ${id}`, `${said} http://127.0.0.1:${slow.address().port}/#${said.split("#")[1]}`)
  T("a device that was found somewhere else is asked there", (await ferry("desk", "sync")).is.devices[0].link.includes(`:${slow.address().port}/`)) }
for (const [who, name, back] of [["phone", "Chapter 20", phonePort], ["desk", "Chapter 21", port]]) {
  sent = 0; add("phone", `Low Tide/${name}`, book(PAGES, SIZE))
  const half = await until(() => partial("desk") > total / 3 && partial("desk")); await stops.get(who)()
  const kept = partial("desk"), before = sent; T(`the ${who} is killed halfway through a chapter`, half && kept > total / 4 && kept < total && !has("desk", `Low Tide/${name}`), `${MB(kept)} of ${MB(total)}`)
  await share(who, back); const done = await until(() => has("desk", `Low Tide/${name}`), 60000), again = sent - before
  T("it goes on by itself from where it was", done && again < total - kept + total / 5, `${MB(again)} more`)
  const [a, b] = ["desk", "phone"].map(w => readFileSync(`${tmp}/${w}/Low Tide/${name}.cbz`)); T("and nothing's missing", a.length >= total && b.length >= total && (await ferry("desk", "where", (await work("desk", name)).release)).is.devices[0].has)
}

// The phone is lost. It had a line open to the computer when that happened.
{ const one = await work("desk", "Chapter 21"), line = await guest(`127.0.0.1:${port}`), secret = readFileSync(`${tmp}/phone-data/ours`)
  await line.device(secret, at.split("#")[1]); const list = `/f/${one.release}`
  const before = await line.ask(list); await ferry("desk", "pair", "--again"); const after = await line.ask(list); line.end()
  T("a device you remove gets nothing more, even on a line that was open", /^HTTP\/1.1 200/.test(before) && !/^HTTP\/1.1 200/.test(after), `${before.slice(9, 12)}, then ${after.slice(9, 12)}`)
  add("desk", "Night Garden/Chapter 9"); await ferry("desk", "look"); const r = await ferry("phone", "sync", "--shelves"); await wait(1500)
  T("it hears of nothing new", r.code === 1 && !(await work("phone", "Chapter 9")) && !has("phone", "Night Garden/Chapter 9"), r.said.slice(0, 200))
  add("phone", "Low Tide/Chapter 30"); await wait(6000); T("and nothing of its own comes here", !has("desk", "Low Tide/Chapter 30")) }

slow.close(); exit()
