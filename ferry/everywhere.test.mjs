// Your own chapters on all your devices, checked from outside: real ferries that fetch from each other by themselves, are
// killed halfway, and stop once a device is removed. node ferry/everywhere.test.mjs
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs"
import { devices } from "./everywhere.mjs"
import { guest } from "./invited.mjs"

const { tmp, stops, T, exit, wait, until, ferry, share, files, has, book, add, works, work, slowly, through } = devices("everywhere")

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
const slow = await slowly(phonePort)
{ await through("desk", "phone", slow)
  T("a device that was found somewhere else is asked there", (await ferry("desk", "sync")).is.devices[0].link.includes(`:${slow.port}/`)) }
for (const [who, name, back] of [["phone", "Chapter 20", phonePort], ["desk", "Chapter 21", port]]) {
  add("phone", `Low Tide/${name}`, book(PAGES, SIZE))
  const half = await until(() => partial("desk") > total / 3 && partial("desk")); await stops.get(who)()
  const kept = partial("desk"), before = slow.sent(); T(`the ${who} is killed halfway through a chapter`, half && kept > total / 4 && kept < total && !has("desk", `Low Tide/${name}`), `${MB(kept)} of ${MB(total)}`)
  await share(who, back); const done = await until(() => has("desk", `Low Tide/${name}`), 60000), again = slow.sent() - before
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
