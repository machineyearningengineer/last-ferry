// Removing something from every device, checked from outside: it goes everywhere, comes back everywhere, and a device that was off can't undo it. node ferry/gone.test.mjs
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-gone-"), up = {}
const { check: T, exit } = reporter()
process.on("exit", () => { for (const p of Object.values(up)) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const picture = png(20000)
const book = () => zip(Array.from({ length: 4 }, (_, n) => [`${n + 1}.png`, picture()]))

const ferry = command(FERRY, tmp, true)
const share = (who, port = "0") => new Promise(ok => {
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", port, "--data", `${tmp}/${who}-data`])
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL"); delete up[who] })
const files = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => !f.startsWith(".") && /\.(cbz|png)$/.test(f)).sort().join()
const titles = async who => (await ferry(who, "series")).is.series.map(s => s.title).join(), series = async (who, name) => (await ferry(who, "series")).is.series.find(s => s.title === name)
const chapters = async (who, name) => (await ferry(who, "shelf", "--series", (await series(who, name)).id)).is.works
const bin = who => existsSync(`${tmp}/${who}/.ferry-removed`) ? readdirSync(`${tmp}/${who}/.ferry-removed`) : [], sync = who => ferry(who, "sync", "--shelves")

for (const name of ["Low Tide", "Night Garden"]) { mkdirSync(`${tmp}/desk/${name}`, { recursive: true }); for (const n of [1, 2]) writeFileSync(`${tmp}/desk/${name}/Chapter ${n}.cbz`, book()) }
mkdirSync(`${tmp}/desk/Loose/Chapter 1`, { recursive: true }); for (const n of [1, 2]) writeFileSync(`${tmp}/desk/Loose/Chapter 1/${n}.png`, picture())
for (const who of ["tablet", "cabin"]) mkdirSync(`${tmp}/${who}`)
await share("desk")
for (const who of ["tablet", "cabin"]) { await ferry(who, "join", (await ferry("desk", "pair")).is.link); await sync(who); await ferry(who, "resume", "--id", (await series(who, "Low Tide")).id) }
const before = files("desk"), kept = files("cabin")
T("two devices have it, and the third only lists the rest", files("tablet") === kept && kept.split(",").length === 2 && (await titles("tablet")).includes("Night Garden"))

// The tablet removes a whole series. The cabin is off, and will be for a long time.
const [one] = await chapters("tablet", "Low Tide"); await ferry("tablet", "read", one.release, "--page", "3")
const gone = await ferry("tablet", "remove", (await series("tablet", "Low Tide")).id, "--everywhere")
T("a series leaves this device's shelf at once", gone.code === 0 && gone.is.removed === 2 && files("tablet") === "" && !(await titles("tablet")).includes("Low Tide") && bin("tablet").length === 2, gone.said.trim().slice(0, 100))
await sync("tablet"); T("and the others when they hear, even files you added yourself", !files("desk").includes("Low Tide") && !(await titles("desk")).includes("Low Tide") && bin("desk").length === 2)
await sync("tablet"); T("nobody lists it again", !(await titles("tablet")).includes("Low Tide"))
{ const r = (await ferry("desk", "removed")).is.removed; T("any of them can say what was removed, and for how long it can come back", r.length === 1 && r[0].title === "Low Tide" && r[0].chapters === 2 && r[0].here === 2 && r[0].days === 30 && r[0].id === gone.is.id, JSON.stringify(r[0]).slice(0, 110)) }

// Changing your mind, on another device than the one that removed it.
{ const r = await ferry("desk", "undo", gone.is.id); T("undo puts it back exactly where it was", r.code === 0 && r.is.back === 2 && files("desk") === before && bin("desk").length === 0, r.said.trim().slice(0, 90))
  await sync("tablet"); const now = await chapters("tablet", "Low Tide"); T("on all of them, with your page", files("tablet") === kept && now.length === 2 && now[0].page === 3 && !existsSync(`${tmp}/tablet/.ferry-removed`))
  const again = await ferry("desk", "undo", gone.is.id); T("undoing it twice says there's nothing to undo", again.code !== 0 && /Nothing was removed/.test(again.said)) }

// Loose pictures, and one chapter that's only listed.
{ const id = (await series("desk", "Loose")).id, r = await ferry("desk", "remove", id, "--everywhere"); T("a folder of pictures can go", r.code === 0 && !existsSync(`${tmp}/desk/Loose`)); await ferry("desk", "undo", r.is.id); T("and come back", files("desk") === before) }
{ await sync("tablet"); const [first] = await chapters("tablet", "Night Garden"), r = await ferry("tablet", "remove", first.release, "--everywhere"); await sync("tablet"); T("a chapter that's only listed here goes everywhere too", first.away === "asleep" && r.is.removed === 1 && !files("desk").includes("Night Garden/Chapter 1.cbz") && files("desk").includes("Night Garden/Chapter 2.cbz") && (await chapters("tablet", "Night Garden")).length === 1)
  await ferry("tablet", "undo", r.is.id); await sync("tablet"); T("and comes back as it was", files("desk") === before && (await chapters("tablet", "Night Garden"))[0].away === "asleep") }

// The index is thrown away while something is in the hidden folder.
{ const r = await ferry("tablet", "remove", (await series("tablet", "Low Tide")).id, "--everywhere"); for (const f of readdirSync(`${tmp}/tablet-data`).filter(f => /^[0-9a-f]{16}-/.test(f))) rmSync(`${tmp}/tablet-data/${f}`)
  await ferry("tablet", "look"); T("throwing the index away doesn't bring it back", !(await titles("tablet")).includes("Low Tide") && bin("tablet").length === 2); const u = await ferry("tablet", "undo", r.is.id); T("or lose it", u.is.back === 2 && files("tablet") === kept); await sync("tablet"); await sync("tablet") }

// Thirty days that it was on. A clock that jumps a year is still only one more day.
const last = await ferry("tablet", "remove", (await series("tablet", "Low Tide")).id, "--everywhere"); await sync("tablet")
const age = (who, days, day) => { for (const d of bin(who)) { const at = `${tmp}/${who}/.ferry-removed/${d}/about.json`; writeFileSync(at, JSON.stringify({ ...JSON.parse(readFileSync(at)), days, day })) } }
age("desk", 3, 1); await ferry("desk", "look"); T("a clock that jumped fifty years counts as one day", (await ferry("desk", "removed")).is.removed[0].days === 26)
age("desk", 29, 1); await ferry("desk", "look"); T("after thirty days it's deleted, and not before", bin("desk").length === 0 && !files("desk").includes("Low Tide"))
{ const r = await ferry("tablet", "empty"); T("or sooner, if you want the room", r.code === 0 && r.is.deleted === 2 && r.is.bytes > 100000 && bin("tablet").length === 0 && !existsSync(`${tmp}/tablet/.ferry-removed`), r.said.trim().slice(0, 80)) }

// Now the cabin wakes up. It still has both chapters, and shares them.
T("the cabin never heard", files("cabin") === kept); await share("cabin"); let took = 0; while (files("cabin") !== "" && took++ < 60) await sync("cabin")
T("a device that was off hears it, and keeps its files for thirty days of its own", files("cabin") === "" && bin("cabin").length === 2 && (await ferry("cabin", "removed")).is.removed[0].days === 30)
for (const who of ["desk", "tablet", "cabin"]) await sync(who); T("and it brings nothing back", !(await Promise.all(["desk", "tablet", "cabin"].map(titles))).join().includes("Low Tide"))
{ const r = await ferry("tablet", "undo", last.is.id); T("but you still can, from any device, because the cabin had it", r.code === 0 && r.is.back === 0); let n = 0; const back = async () => await series("tablet", "Low Tide") && (await chapters("tablet", "Low Tide")).every(w => w.away === "asleep"); n = 0; do await sync("tablet"); while (!await back() && n++ < 20); T("and it's on the others' shelves again", files("cabin") === kept && await back(), `cabin: ${files("cabin")}, tablet: ${(await titles("tablet"))}`)
  // Again at once, before the cabin has signed its shelf without it. Its list is the same as before, and the tablet still has to read it.
  const quick = await ferry("tablet", "remove", (await series("tablet", "Low Tide")).id, "--everywhere"); await ferry("tablet", "empty"); await sync("tablet"); const hidden = files("cabin") === "" && !await back(); await ferry("tablet", "undo", quick.is.id); await sync("tablet"); await sync("tablet")
  T("even if you change your mind at once", hidden && files("cabin") === kept && await back(), `cabin: ${files("cabin")}, tablet: ${(await titles("tablet"))}`) }

// Putting a file back by hand is changing your mind too.
{ copyFileSync(`${tmp}/cabin/Low Tide/Chapter 1.cbz`, `${tmp}/saved.cbz`); const at = (await chapters("cabin", "Low Tide"))[0].release; await ferry("cabin", "remove", at, "--everywhere"); mkdirSync(`${tmp}/cabin/Low Tide`, { recursive: true }); copyFileSync(`${tmp}/saved.cbz`, `${tmp}/cabin/Low Tide/Mine.cbz`)
  await ferry("cabin", "look"); const now = files("cabin"); await ferry("cabin", "look"); T("a file you put back yourself stays", now.includes("Mine.cbz") && files("cabin").includes("Mine.cbz") && (await ferry("cabin", "removed")).is.removed.length === 0, files("cabin")) }

// A file goes bad while it's hidden, and a list goes bad while it waits.
{ const at = (await chapters("cabin", "Low Tide")).find(w => !w.away).release, r = await ferry("cabin", "remove", at, "--everywhere"), dir = `${tmp}/cabin/.ferry-removed/${bin("cabin")[0]}`, b = readFileSync(`${dir}/0`); b.fill(7, 5000, 5200); writeFileSync(`${dir}/0`, b)
  const u = await ferry("cabin", "undo", r.is.id), l = await ferry("cabin", "state"); T("a file that went bad while it was hidden comes back, and says so", u.is.back === 1 && l.is.troubles.some(t => /damaged/.test(t.why))) }
{ await sync("tablet"); const [first] = await chapters("tablet", "Night Garden"), list = `${tmp}/tablet/.ferry-coming/${first.release}/list.json`; writeFileSync(list, "{}"); await ferry("tablet", "look"); const lost = (await chapters("tablet", "Night Garden")).length; await sync("tablet"); const now = await chapters("tablet", "Night Garden")
  T("a list that went bad is left out, and fetched again", lost === 1 && now.length === 2 && now[0].release === first.release, `${lost}, then ${now.length}`) }

// Nobody's on, and this device has lost every key it had.
{ for (const who of Object.keys(up)) await stop(who); const [first] = (await chapters("desk", "Night Garden")); for (const f of ["key", "ours", "spare"]) rmSync(`${tmp}/desk-data/${f}`, { force: true }); const r = await ferry("desk", "pages", first.release)
  T("a saved chapter opens with nobody on, and with no keys", r.code === 0 && r.is.pages.length === 4 && r.is.missing.length === 0 && !first.away) }

exit()
