// Making room, checked from outside: a chapter only leaves a device while another of yours has it, even if both let go at once. node ferry/room.test.mjs
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { toCbz, unzip } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"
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

// A second shelf, on devices of its own. The desk has all of these, and the other two fetch what they're told to.
const [desk2, pad, lap] = ["desk2", "pad", "lap"], sheet = Array.from({ length: 4 }, picture), png = (...all) => zip(all.map((b, n) => [`${n + 1}.png`, b]))
for (const at of ["desk2/Lone", "desk2/Tides", "desk2/Loose/Chapter 1", "desk2/Damp", "pad", "lap"]) mkdirSync(`${tmp}/${at}`, { recursive: true })
writeFileSync(`${tmp}/desk2/Lone/Chapter 1.cbz`, png(picture()))
for (const [name, ...all] of [["Volume 1", ...sheet], ["Chapter 1", ...sheet.slice(0, 2)], ["Chapter 2", ...sheet.slice(2)]]) writeFileSync(`${tmp}/desk2/Tides/${name}.cbz`, png(...all))
sheet.forEach((_, n) => writeFileSync(`${tmp}/desk2/Loose/Chapter 1/${n + 1}.png`, picture()))
const damp = Array.from({ length: 4 }, picture); writeFileSync(`${tmp}/desk2/Damp/Chapter 1.cbz`, png(...damp))
await share(desk2)
for (const who of [pad, lap]) { await ferry(who, "join", (await ferry(desk2, "pair")).is.link); await ferry(who, "sync", "--shelves") }
const all = async who => { const out = {}; for (const s of (await ferry(who, "series")).is.series) for (const w of (await ferry(who, "shelf", "--series", s.id)).is.works) out[`${s.title}/${w.title}`] = w; return out }
const its = await all(pad), get = (who, name) => ferry(who, "resume", "--id", its[name].release), drop = (who, name) => ferry(who, "remove", its[name].release), has = (who, name) => files(who).split(",").includes(`${name}.cbz`)
const [lone, volume, first, second, loose, wet] = ["Lone/Chapter 1", "Tides/Volume 1", "Tides/Chapter 1", "Tides/Chapter 2", "Loose/Chapter 1", "Damp/Chapter 1"]
for (const [who, ...names] of [[pad, lone, volume, loose, wet], [lap, lone, first, second]]) for (const name of names) await get(who, name)
T("each has what it was told to fetch", [lone, volume, loose, wet].every(n => has(pad, n)) && [lone, first, second].every(n => has(lap, n)), `${files(pad)} and ${files(lap)}`)

// Straight after, before the desk has looked at its folder again.
{ rmSync(`${tmp}/desk2/Loose/Chapter 1/1.png`); const r = await drop(pad, loose)
  T("a chapter stays if one of the desk's loose pictures is gone", r.is.removed === 0 && has(pad, loose), r.is.kept?.[0]?.why ?? "it was deleted") }
// A disk that went bad says nothing. The file has the size and the times the desk remembers, but another byte in page 3.
{ const f = `${tmp}/desk2/Damp/Chapter 1.cbz`, b = readFileSync(f), at = b.indexOf(damp[2]) + 9000; b[at] ^= 1; writeFileSync(f, b)
  const s = statSync(f, { bigint: true }), home = `${tmp}/desk2-data`, db = new DatabaseSync(`${home}/${readdirSync(home).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`)
  const n = db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = 'Damp/Chapter 1.cbz'").run(s.size, s.mtimeNs, s.ctimeNs, s.ino).changes; db.close()
  const r = await drop(pad, wet); T("a chapter stays if the page the desk sends is wrong", Number(n) === 1 && r.is.removed === 0 && has(pad, wet), r.is.kept?.[0]?.why ?? "it was deleted") }

// From here on, only these two have them.
await share(pad); await share(lap)
{ let know = false; for (let n = 0; n < 20 && !know; n++) know = (await Promise.all([pad, lap].map(met))).every(Boolean); T("these two know where each other are", know) }
await stop(desk2)
const mini = "mini"; mkdirSync(`${tmp}/mini`); await ferry(mini, "join", (await ferry(pad, "pair")).is.link); await ferry(mini, "sync", "--shelves")
{ const [a, b] = await Promise.all([drop(pad, volume), drop(lap, first)])
  T("a volume and its chapters don't count as each other, because both could leave", a.is.removed === 0 && b.is.removed === 0 && has(pad, volume) && has(lap, first), `${files(pad)} and ${files(lap)}`) }
// It's private from here on, and your own devices still have to hear the truth about it.
{ const hide = async who => ferry(who, "private", (await ferry(who, "series")).is.series.find(s => s.title === "Lone").id), done = [await hide(pad), await hide(lap)]; T("a series can be private here", done.every(r => r.code === 0), done.map(r => r.said.trim().slice(0, 60)).join(" / ")) }
// The cover stays behind, and here that's every page.
{ const a = await drop(pad, lone), b = await drop(lap, lone); T("a chapter with one page stays if the other one has only its cover", a.is.removed === 1 && b.is.removed === 0 && has(lap, lone), b.is.kept?.[0]?.why ?? "it was deleted")
  for (let n = 0; n < 6; n++) for (const who of [pad, lap]) await ferry(who, "sync", "--shelves")
  T("and it's still there after they've talked", has(lap, lone)) }
{ await ferry(pad, "resume", "--id", its[lone].release, "--later"); const now = (await all(pad))[lone]?.away, b = await drop(lap, lone)
  T("it stays while the other one is still getting it, even if every page is there", now === "coming" && b.is.removed === 0 && has(lap, lone), `${now}, ${b.is.kept?.[0]?.why ?? "it was deleted"}`)
  await stop(lap); const r = await get(mini, lone); T("but anybody can still copy those pages", r.code === 0 && has(mini, lone), r.said.trim().slice(0, 90)) }
{ await get(pad, lone); const r = await drop(lap, lone); T("and it can leave once the other one has it", has(pad, lone) && r.is.removed === 1 && !has(lap, lone)) }

// Not a comic: two pages, a book, and a film that's a little over 64 MB, so it comes in five pieces.
{ const MB = 1 << 20, film = randomBytes(64 * MB + 10), cut = Array.from({ length: 5 }, (_, n) => film.subarray(n * 16 * MB, (n + 1) * 16 * MB))
  const parts = [picture(), picture(), Buffer.from("%PDF-1.7\nnot really"), ...cut], types = ["image/png", "image/png", "application/pdf", ...cut.map(() => "video/x-next-year")]
  const maker = newKey(), dock = `${tmp}/dock`, about = { title: "Premiere", number: 1, docks: [] }, first = pack(dock, maker, { ...about, pages: parts.map((bytes, i) => ({ bytes, type: types[i], alt: "" })) })
  const list = JSON.parse(JSON.parse(readFileSync(`${dock}/f/${first}`)).body).files; list[3].whole = { print: sha(film), bytes: film.length }
  const release = put(dock, maker, { kind: "release", by: maker.id, ...about, files: list }), sealed = readFileSync(`${dock}/f/${release}`), go = () => ferry(lap, "remove", release)
  writeFileSync(`${tmp}/lap/Premiere.cbz`, toCbz(sealed, print => parts.find(b => sha(b) === print)))
  const there = () => files(lap).split(",").includes("Premiere.cbz"), state = async () => (await ferry(pad, "pages", release)).is.away
  await share(lap); for (let n = 0; n < 20 && await state() !== "asleep"; n++) { await ferry(lap, "sync"); await ferry(pad, "sync", "--shelves") }
  await stop(lap); await ferry(pad, "resume", "--id", release, "--later")
  // Its pieces get there one by one, and half of the last one.
  const pages = `${tmp}/pad/.ferry-coming/pages`, wait = (b, all = b) => writeFileSync(`${pages}/${sha(all)}`, b); mkdirSync(pages, { recursive: true })
  parts.slice(0, -1).forEach(b => wait(b)); wait(cut[4].subarray(5), cut[4])
  { const now = await state(), r = await go(); T("a film stays while the other one has only half of its last piece", now === "coming" && r.is.removed === 0 && there(), `${now}, ${r.is.kept?.[0]?.why ?? "it was deleted"}`) }
  wait(cut[4]); { const now = await state(), r = await go(); T("and while its pieces are all there, but it isn't finished", now === "coming" && r.is.removed === 0 && there(), `${now}, ${r.is.kept?.[0]?.why ?? "it was deleted"}`) }
  await ferry(pad, "resume", "--id", release); { const now = await state(), r = await go(); T("it can leave once the other one has finished it", now === "" && r.is.removed === 1 && !there(), `${now}, ${r.said.trim().slice(0, 90)}`) }
  await ferry(lap, "resume", "--id", release); const held = there() ? new Set(unzip(readFileSync(`${tmp}/lap/Premiere.cbz`)).map(([, b]) => sha(b))) : new Set()
  T("and every piece of it comes back", parts.every(b => held.has(sha(b)))) }

process.exit(bad ? 1 : 0)
