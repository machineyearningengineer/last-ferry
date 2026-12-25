// Making room, checked from outside: a chapter only leaves a device while another of yours has it, even if both let go at once. node ferry/room.test.mjs
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? new URL("../target/release/ferry", import.meta.url).pathname
const tmp = mkdtempSync(tmpdir() + "/ferry-room-"), up = {}
let bad = 0
process.on("exit", () => { for (const p of Object.values(up)) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])
const book = () => zip(Array.from({ length: 4 }, (_, n) => [`${n + 1}.png`, picture()]))

const ferry = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("exit", code => { let is = {}; try { is = JSON.parse(said) } catch {} ok({ code, is, said: said + wrong }) })
})
const share = (who, port = "0") => new Promise(ok => {
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", port, "--data", `${tmp}/${who}-data`]); let said = ""
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL") })
const files = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz")).sort().join()
const id = async who => (await ferry(who, "series")).is.series[0].id, chapters = async who => (await ferry(who, "shelf", "--series", await id(who))).is.works

mkdirSync(`${tmp}/desk/Low Tide`, { recursive: true }); for (const who of ["tablet", "laptop"]) mkdirSync(`${tmp}/${who}`)
for (const n of [1, 2, 3]) writeFileSync(`${tmp}/desk/Low Tide/Chapter ${n}.cbz`, book())
const at = await share("desk"), port = /:(\d+)\//.exec(at)[1]
for (const who of ["tablet", "laptop"]) { await ferry(who, "join", (await ferry("desk", "pair")).is.link); await ferry(who, "sync", "--shelves"); await ferry(who, "resume", "--id", await id(who)) }

const [one, two, three] = await chapters("tablet")
{ await ferry("tablet", "read", one.release, "--page", "3"); const r = await ferry("tablet", "remove", one.release), now = await chapters("tablet")
  T("a chapter leaves, and says how much room that made", r.code === 0 && r.is.removed === 1 && r.is.bytes === one.bytes && files("tablet") === "Low Tide/Chapter 2.cbz,Low Tide/Chapter 3.cbz", r.said.trim().slice(0, 90))
  T("it's still on the shelf, in its place, with your page", now.length === 3 && now[0].release === one.release && now[0].away === "asleep" && now[0].page === 3)
  T("the series still has its cover", (await ferry("tablet", "pages", one.release)).is.missing.length === 3) }
{ const r = await ferry("tablet", "resume", "--id", one.release); T("opening it brings the same one back", r.code === 0 && files("tablet").includes("Chapter 1.cbz") && (await chapters("tablet"))[0].release === one.release && (await chapters("tablet"))[0].page === 3) }
{ const r = await ferry("desk", "remove", await id("desk")); T("a file you added yourself is never deleted", r.code !== 0 && r.is.removed === 0 && r.is.kept.length === 3 && files("desk").split(",").length === 3, r.is.kept?.[0].why) }
{ const r = await ferry("tablet", "remove", await id("tablet")); T("a whole series can leave, and its place on the shelf stays", r.is.removed === 3 && files("tablet") === "" && !existsSync(`${tmp}/tablet/Low Tide`) && (await chapters("tablet")).every(w => w.away === "asleep"))
  const a = (await ferry("tablet", "about", await id("tablet"))).is; T("it says none of it is here, which device has it, and when that was heard", a.here === 0 && a.with.length === 1 && a.with[0].yours && a.with[0].name !== "" && a.with[0].works === 3 && a.with[0].ago < 600, JSON.stringify([a.here, a.with.map(w => [w.yours, w.works, w.when])]))
  const s = await ferry("tablet", "sync", "--shelves"); T("and nothing is listed twice", s.is.devices.every(d => d.why || d.listed === 0) && (await chapters("tablet")).length === 3); await ferry("tablet", "resume", "--id", await id("tablet")) }

// The desk still remembers its comics, but they aren't there now, as if somebody unplugged the drive.
const desk = `${tmp}/desk`, away = `${tmp}/away`
const back = async () => { for (let n = 0; n < 60 && !files("tablet").includes("Chapter 2.cbz"); n++) { await ferry("tablet", "resume", "--id", two.release); await new Promise(ok => setTimeout(ok, 500)) } }
for (const [how, go, come] of [
  ["its folder is empty", () => { mkdirSync(away); renameSync(`${desk}/Low Tide`, `${away}/Low Tide`) }, () => { renameSync(`${away}/Low Tide`, `${desk}/Low Tide`); rmSync(away, { recursive: true }) }],
  ["its folder is gone", () => renameSync(desk, away), () => renameSync(away, desk)],
  ["that one file is gone", () => renameSync(`${desk}/Low Tide/Chapter 2.cbz`, `${tmp}/two`), () => renameSync(`${tmp}/two`, `${desk}/Low Tide/Chapter 2.cbz`)],
]) {
  go(); const r = await ferry("tablet", "remove", two.release); T(`a chapter stays if the desk had it too, but ${how}`, r.code !== 0 && r.is.removed === 0 && files("tablet").includes("Chapter 2.cbz"), r.is.kept?.[0]?.why ?? "it was deleted")
  come(); await back()
}
{ let r; for (let n = 0; n < 60 && r?.is.removed !== 1; n++) { r = await ferry("tablet", "remove", two.release); await new Promise(ok => setTimeout(ok, 500)) }
  T("and it can leave once the desk has it again", r.is.removed === 1 && !files("tablet").includes("Chapter 2.cbz")); await back() }

{ await stop("desk"); const r = await ferry("tablet", "remove", two.release); T("if nobody who has it can be reached, it stays", r.code !== 0 && r.is.removed === 0 && files("tablet").includes("Chapter 2.cbz"), r.is.kept?.[0].why) }

// Now the desk loses its files, so the tablet and the laptop have the only two copies.
rmSync(`${tmp}/desk/Low Tide`, { recursive: true }); await share("tablet"); await share("laptop"); await share("desk", port)
const met = async who => (await ferry(who, "sync")).is.devices.filter(d => d.heard !== null).length === 2
let know = false; for (let n = 0; n < 20 && !know; n++) know = (await Promise.all(["tablet", "laptop"].map(met))).every(Boolean)
T("they know where each other are", know)
{ let lost = 0, both = 0, left = 0
  for (let n = 0; n < 12; n++) {
    const [a, b] = await Promise.all(["tablet", "laptop"].map(who => ferry(who, "remove", three.release))), here = ["tablet", "laptop"].filter(who => files(who).includes("Chapter 3.cbz"))
    lost += here.length === 0; both += here.length === 2; left += a.is.removed + b.is.removed
    for (const who of ["tablet", "laptop"]) if (!here.includes(who)) await ferry(who, "resume", "--id", three.release)
  }
  T("two that let go of it at the same moment never both do", lost === 0 && left > 0, `12 tries: one let go ${left} times, neither did ${both} times`)
  T("and it came back each time", left > 0 && files("tablet") === files("laptop") && files("tablet").includes("Chapter 3.cbz")) }

process.exit(bad ? 1 : 0)
