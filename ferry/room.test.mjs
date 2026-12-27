// Making room, checked from outside: a chapter only leaves a device while another of yours has it, even if both let go at once. node ferry/room.test.mjs
import { fileURLToPath } from "node:url"
import { command, png as makePicture, reporter } from "./fixtures.mjs"
import { spawn, spawnSync } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { toCbz, unzip } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-room-"), up = {}
const { check: T, exit } = reporter()
process.on("exit", () => { for (const p of Object.values(up)) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const picture = makePicture(20000)
const book = () => zip(Array.from({ length: 4 }, (_, n) => [`${n + 1}.png`, picture()]))

// What's in a CBZ, by the list at its end. Ferry never squeezes what it writes.
const inside = z => { let at = z.readUInt32LE(z.length - 6); return Array.from({ length: z.readUInt16LE(z.length - 12) }, () => {
  const size = z.readUInt32LE(at + 24), long = z.readUInt16LE(at + 28), head = z.readUInt32LE(at + 42), name = z.toString("utf8", at + 46, at + 46 + long), from = head + 30 + z.readUInt16LE(head + 26) + z.readUInt16LE(head + 28)
  at += 46 + long + z.readUInt16LE(at + 30) + z.readUInt16LE(at + 32); return [name, z.subarray(from, from + size)] }) }

const ferry = command(FERRY, tmp, true)
const share = (who, port = "0") => new Promise(ok => {
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", port, "--data", `${tmp}/${who}-data`])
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
{
  const first = await ferry("tablet", "copies", "--most", "1")
  T("a complete pair leaves the attention list empty with a cursor", first.code === 0 && first.is.checked === 1 && first.is.short.length === 0 && !!first.is.next)
  const rest = await ferry("tablet", "copies", "--after", first.is.next)
  T("the remaining two independent copies are checked", rest.is.checked === 2 && rest.is.short.length === 0 && rest.is.next === null)
  const path = tmp + "/tablet/Low Tide/Chapter 1.cbz", saved = readFileSync(path)
  try {
    const broken = Buffer.from(saved)
    broken[128] ^= 1
    writeFileSync(path, broken)
    const report = await ferry("tablet", "copies")
    T("a damaged local chapter needs attention even with a healthy peer", report.is.short.some(w => w.release === one.release && w.state === "unverified"))
  } finally { writeFileSync(path, saved) }
  const repaired = await ferry("tablet", "copies")
  T("the recovered file clears the warning without a transfer", repaired.is.short.length === 0)
}
{ await ferry("tablet", "read", one.release, "--page", "3"); const r = await ferry("tablet", "remove", one.release), now = await chapters("tablet")
  T("a chapter leaves, and says how much room that made", r.code === 0 && r.is.removed === 1 && r.is.bytes === one.bytes && files("tablet") === "Low Tide/Chapter 2.cbz,Low Tide/Chapter 3.cbz", r.said.trim().slice(0, 90))
  T("it's still on the shelf, in its place, with your page", now.length === 3 && now[0].release === one.release && now[0].away === "asleep" && now[0].page === 3)
  T("the series still has its cover", (await ferry("tablet", "pages", one.release)).is.missing.length === 3) }
{ const input = [1, 3].map(page => JSON.stringify({ jsonrpc: "2.0", id: page, method: "tools/call",
    params: { name: "record", arguments: { action: "read", with: { release: one.release, page } } } })).join("\n") + "\n"
  const replies = spawnSync(FERRY, ["mcp", `${tmp}/tablet`, "--data", `${tmp}/tablet-data`, "--short"], { input, encoding: "utf8" })
  const pages = replies.stdout.trim().split("\n").map(line => JSON.parse(line).result?.structuredContent?.page)
  T("record can change a missing chapter’s page without resuming its download", pages.join() === "1,3" && (await chapters("tablet"))[0].away === "asleep" && !files("tablet").includes("Chapter 1.cbz")) }
{ const r = await ferry("tablet", "resume", "--id", one.release); T("opening it brings the same one back", r.code === 0 && files("tablet").includes("Chapter 1.cbz") && (await chapters("tablet"))[0].release === one.release && (await chapters("tablet"))[0].page === 3) }
{ const r = await ferry("desk", "remove", await id("desk")); T("a file you added yourself is never deleted", r.code !== 0 && r.is.removed === 0 && r.is.kept.length === 3 && files("desk").split(",").length === 3, r.is.kept?.[0].why) }
{ const r = await ferry("tablet", "remove", await id("tablet")); T("a whole series can leave, and its place on the shelf stays", r.is.removed === 3 && files("tablet") === "" && !existsSync(`${tmp}/tablet/Low Tide`) && (await chapters("tablet")).every(w => w.away === "asleep"))
  const a = (await ferry("tablet", "about", await id("tablet"))).is; T("it says none of it is here, which device has it, and when that was heard", a.here === 0 && a.with.length === 1 && a.with[0].yours && a.with[0].name !== "" && a.with[0].works === 3 && a.with[0].ago < 600, JSON.stringify([a.here, a.with.map(w => [w.yours, w.works, w.when])]))
  const s = await ferry("tablet", "sync", "--shelves"); T("and nothing is listed twice", s.is.devices.every(d => d.why || d.listed === 0) && (await chapters("tablet")).length === 3); await ferry("tablet", "resume", "--id", await id("tablet")) }
// An agent's list with a chapter, and then the series it's in. The first one leaves its list behind, and that mustn't stop the second.
{ const code = `ferry.remove{id = "${one.release}"} ferry.remove{id = "${await id("tablet")}"}`, input = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "script", arguments: { code } } }) + "\n"
  spawnSync(FERRY, ["mcp", `${tmp}/tablet`, "--data", `${tmp}/tablet-data`, "--short"], { input }); const list = (await ferry("tablet", "approve")).is, r = await ferry("tablet", "approve", "--code", list.code)
  T("a script can remove a chapter and then the rest of its series", list.cannot_be_undone?.length === 2 && r.code === 0 && r.is.done?.length === 2 && files("tablet") === "", r.said.trim().slice(0, 300)); await ferry("tablet", "resume", "--id", await id("tablet")) }

// What you remember about a series isn't a copy of it, so the desk doesn't count because of that. And it's still remembered after a chapter leaves.
{ await ferry("desk", "remember", "--title", "Low Tide", "--series", await id("desk"), "--upto", "3"); await ferry("tablet", "sync", "--shelves")
  const known = async who => (await ferry(who, "remembered", "--series", await id(who))).is.remembered?.[0]?.upto, was = [await known("desk"), await known("tablet")], r = await ferry("tablet", "remove", two.release)
  T("what you remember about a series stays when a chapter leaves", was.every(upto => upto === "3") && r.is.removed === 1 && await known("tablet") === "3", `${was}, ${r.said.trim().slice(0, 90)}`); await ferry("tablet", "resume", "--id", two.release) }
// The desk still remembers its comics, but they aren't there now, as if somebody unplugged the drive.
const desk = `${tmp}/desk`, away = `${tmp}/away`
const back = async () => { for (let n = 0; n < 60 && !files("tablet").includes("Chapter 2.cbz"); n++) { await ferry("tablet", "resume", "--id", two.release); await new Promise(ok => setTimeout(ok, 500)) } }
for (const [how, go, come] of [
  ["its folder is empty", () => { mkdirSync(away); renameSync(`${desk}/Low Tide`, `${away}/Low Tide`) }, () => { renameSync(`${away}/Low Tide`, `${desk}/Low Tide`); rmSync(away, { recursive: true }) }],
  ["its folder is gone", () => renameSync(desk, away), () => renameSync(away, desk)],
  ["that one file is gone", () => renameSync(`${desk}/Low Tide/Chapter 2.cbz`, `${tmp}/two`), () => renameSync(`${tmp}/two`, `${desk}/Low Tide/Chapter 2.cbz`)],
]) {
  go()
  const report = await ferry("tablet", "copies")
  T("no verified second copy when " + how, report.is.short.some(w => w.release === two.release))
  const r = await ferry("tablet", "remove", two.release); T(`a chapter stays if the desk had it too, but ${how}`, r.code !== 0 && r.is.removed === 0 && files("tablet").includes("Chapter 2.cbz"), r.is.kept?.[0]?.why ?? "it was deleted")
  come(); await back()
}
{ let r; for (let n = 0; n < 60 && r?.is.removed !== 1; n++) { r = await ferry("tablet", "remove", two.release); await new Promise(ok => setTimeout(ok, 500)) }
  T("and it can leave once the desk has it again", r.is.removed === 1 && !files("tablet").includes("Chapter 2.cbz")); await back() }

{ await stop("desk")
  const report = await ferry("tablet", "copies")
  T("an offline peer leaves the copy count unknown", report.is.short.some(w => w.release === two.release && w.state === "unreachable"))
  const r = await ferry("tablet", "remove", two.release); T("if nobody who has it can be reached, it stays", r.code !== 0 && r.is.removed === 0 && files("tablet").includes("Chapter 2.cbz"), r.is.kept?.[0].why) }

// Now the desk loses its files, so the tablet and the laptop have the only two copies.
rmSync(`${tmp}/desk/Low Tide`, { recursive: true }); await share("tablet"); await share("laptop"); await share("desk", port)
const met = async who => (await ferry(who, "sync")).is.devices.filter(d => d.heard !== null).length === 2
let know = false; for (let n = 0; n < 20 && !know; n++) know = (await Promise.all(["tablet", "laptop"].map(met))).every(Boolean)
T("they know where each other are", know)
{ let lost = 0, both = 0, left = 0
  for (let n = 0; n < 12; n++) {
    const [a, b] = await Promise.all(["tablet", "laptop"].map(who => ferry(who, "remove", three.release))), here = ["tablet", "laptop"].filter(who => files(who).includes("Chapter 3.cbz"))
    lost += here.length === 0; both += here.length === 2; left += a.is.removed + b.is.removed
    for (const who of ["tablet", "laptop"]) if (!here.includes(who)) {
      const resumed = await ferry(who, "resume", "--id", three.release)
      if (resumed.code !== 0 || !files(who).includes("Chapter 3.cbz")) throw Error(`Round ${n + 1}: ${who} did not restore chapter 3`)
    }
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
// A disk that went bad says nothing. The file has the size and the times the desk remembers, but another byte in one page. Try a non-middle page first.
for (const index of [0, 2]) {
  const f = `${tmp}/desk2/Damp/Chapter 1.cbz`, b = readFileSync(f), at = b.indexOf(damp[index]) + 9000; b[at] ^= 1; writeFileSync(f, b)
  const s = statSync(f, { bigint: true }), home = `${tmp}/desk2-data`, db = new DatabaseSync(`${home}/${readdirSync(home).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`)
  const n = db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = 'Damp/Chapter 1.cbz'").run(s.size, s.mtimeNs, s.ctimeNs, s.ino).changes; db.close()
  const r = await drop(pad, wet); T(`a chapter stays if keeper page ${index + 1} is wrong`, Number(n) === 1 && r.is.removed === 0 && has(pad, wet), r.is.kept?.[0]?.why ?? "it was deleted")
  b[at] ^= 1; writeFileSync(f, b)
}

// From here on, only these two have them.
await share(pad); await share(lap)
{ let know = false; for (let n = 0; n < 20 && !know; n++) know = (await Promise.all([pad, lap].map(met))).every(Boolean); T("these two know where each other are", know) }
await stop(desk2)
const mini = "mini"; mkdirSync(`${tmp}/mini`); for (let n = 0; n < 5 && (await ferry(mini, "join", (await ferry(pad, "pair")).is.link)).code; n++); await ferry(mini, "sync", "--shelves")
{ const [a, b] = await Promise.all([drop(pad, volume), drop(lap, first)])
  T("a volume and its chapters don't count as each other, because both could leave", a.is.removed === 0 && b.is.removed === 0 && has(pad, volume) && has(lap, first), `${files(pad)} and ${files(lap)}`) }
// It's private from here on, and your own devices still have to hear the truth about it.
{ const hide = async who => ferry(who, "private", (await ferry(who, "series")).is.series.find(s => s.title === "Lone").id), done = [await hide(pad), await hide(lap)]; T("a series can be private here", done.every(r => r.code === 0), done.map(r => r.said.trim().slice(0, 60)).join(" / ")) }
// The cover stays behind, and here that's every page.
// On a busy computer the first may not hear from the other in time. Then it keeps its own, and says so.
{ let a; for (let n = 0; n < 10 && a?.is.removed !== 1; n++) a = await drop(pad, lone); const b = await drop(lap, lone); T("a chapter with one page stays if the other one has only its cover", a.is.removed === 1 && b.is.removed === 0 && has(lap, lone), a.is.removed === 1 ? b.is.kept?.[0]?.why ?? "it was deleted" : `the first one never let go: ${a.is.kept?.[0]?.why}`)
  for (let n = 0; n < 6; n++) for (const who of [pad, lap]) await ferry(who, "sync", "--shelves")
  T("and it's still there after they've talked", has(lap, lone)) }
{ await ferry(pad, "resume", "--id", its[lone].release, "--later"); const now = (await all(pad))[lone]?.away, b = await drop(lap, lone)
  T("it stays while the other one is still getting it, even if every page is there", now === "coming" && b.is.removed === 0 && has(lap, lone), `${now}, ${b.is.kept?.[0]?.why ?? "it was deleted"}`)
  await stop(lap); const r = await get(mini, lone); T("but anybody can still copy those pages", r.code === 0 && has(mini, lone), r.said.trim().slice(0, 90)) }
{ await get(pad, lone); const r = await drop(lap, lone); T("and it can leave once the other one has it", has(pad, lone) && r.is.removed === 1 && !has(lap, lone)) }

// The same file Ferry makes from a list. Our other program also writes a number in it.
const made = (sealed, parts) => zip(unzip(toCbz(sealed, print => parts.find(b => sha(b) === print))).map(([name, b]) => [name, name === "ComicInfo.xml" ? Buffer.from(b.toString().replace(/<Number>.*<\/Number>/, "")) : b])), strange = []
// Not a comic: two pages, a book, and a film that's a little over 64 MB, so it comes in five pieces.
{ const MB = 1 << 20, film = randomBytes(64 * MB + 10), cut = Array.from({ length: 5 }, (_, n) => film.subarray(n * 16 * MB, (n + 1) * 16 * MB))
  const parts = [picture(), picture(), Buffer.from("%PDF-1.7\nnot really"), ...cut], types = ["image/png", "image/png", "application/pdf", ...cut.map(() => "video/x-next-year")]
  const maker = newKey(), dock = `${tmp}/dock`, about = { title: "Premiere", number: 1, docks: [] }, first = pack(dock, maker, { ...about, pages: parts.map((bytes, i) => ({ bytes, type: types[i], alt: "" })) })
  const list = JSON.parse(JSON.parse(readFileSync(`${dock}/f/${first}`)).body).files; list[3].whole = { print: sha(film), bytes: film.length }
  const release = put(dock, maker, { kind: "release", by: maker.id, ...about, files: list }), sealed = readFileSync(`${dock}/f/${release}`), go = () => ferry(lap, "remove", release)
  writeFileSync(`${tmp}/lap/Premiere.cbz`, made(sealed, parts))
  const paper = pack(dock, maker, { title: "Paper", number: 1, docks: [], pages: [{ bytes: parts[2], type: types[2], alt: "" }] })
  strange.push(["a film in pieces", release, made(sealed, parts)], ["a release with one file", paper, made(readFileSync(`${dock}/f/${paper}`), parts)])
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

// What a device remembers. The index of its folder, or the file with what your devices told each other.
const nap = ms => new Promise(ok => setTimeout(ok, ms)), number = who => readFileSync(`${tmp}/${who}-data/device`, "utf8").split(" ")[0]
const asks = (who, what, f) => { const home = `${tmp}/${who}-data`, db = new DatabaseSync(`${home}/${what === "yours" ? "yours.db" : readdirSync(home).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); try { db.exec("pragma busy_timeout = 5000"); return f(db) } finally { db.close() } }
const door = (who, other) => asks(who, "yours", db => db.prepare("select value from fact where what = 'ferry' and cast(about as text) = ?").get(number(other))?.value ?? "")
// `who` has to know where `other` is now, or a chapter that stays proves nothing.
const knows = async (who, other, link) => { const port = /:(\d+)\//.exec(link)[1]; for (let n = 0; n < 30; n++) { if (door(who, other).includes(`:${port}`)) return true; await ferry(other, "sync"); await ferry(who, "sync"); await nap(300) } return false }
const why = r => r.is.kept?.[0]?.why ?? r.said.trim().slice(0, 90)

// The plug was pulled after the file went and before the index heard. Only the page it kept for a cover is there, and that's every page.
const lapped = await share(lap)
{ T("they know where each other are again", await knows(pad, lap, lapped)); await get(lap, lone)
  const at = `${tmp}/pad/${lone}.cbz`, page = inside(readFileSync(at))[0][1], wait = `${tmp}/pad/.ferry-coming/pages`, kept = `${wait}/${createHash("sha256").update(page).digest("hex")}`
  T("both have it", has(pad, lone) && has(lap, lone)); renameSync(at, `${tmp}/lone`); mkdirSync(wait, { recursive: true }); writeFileSync(kept, page)
  const r = await drop(lap, lone); T("a chapter stays if the other one only has its pages left, and not its file", r.is.removed === 0 && has(lap, lone), why(r))
  rmSync(kept); renameSync(`${tmp}/lone`, at); await ferry(pad, "look"); if (!has(lap, lone)) await get(lap, lone) }
// The plug is pulled while the pad waits for an answer. It never let go, so the other one can still count on it.
{ up[lap].kill("SIGSTOP"); const home = `${tmp}/pad-data`, p = spawn(FERRY, ["remove", its[lone].release, `${tmp}/pad`, "--json", "--data", home], { stdio: "ignore" }), over = new Promise(ok => p.on("exit", ok))
  const marked = () => asks(pad, "index", db => db.prepare("select count(*) as n from own where name like 'leaving %'").get().n) > 0
  let saw = false; for (let n = 0; n < 500 && !saw && p.exitCode === null; n++) { saw = marked(); await nap(20) }
  p.kill("SIGKILL"); await over; up[lap].kill("SIGCONT"); T("making room was cut off halfway", saw && marked() && has(pad, lone))
  const r = await drop(lap, lone); T("a device that was cut off while making room still counts", r.is.removed === 1 && !has(lap, lone) && has(pad, lone), why(r)) }

// Nothing is written where a drive should be. If a number is there from before, that doesn't make it the drive.
{ const at = `${tmp}/${mini}`, on = async () => { const w = (await all(mini))[lone]; return !!w && !w.away }, was = await on(); renameSync(at, `${at}-away`); mkdirSync(at)
  await ferry(mini, "sync"); T("nothing is written where a drive should be", !readdirSync(at).length, readdirSync(at).join())
  mkdirSync(`${at}/.ferry-devices`, { recursive: true }); writeFileSync(`${at}/.ferry-devices/${number(mini)}`, "")
  // The desk is off by now, so `sync` says it couldn't reach that one. It has to reach the other two.
  const s = await ferry(mini, "sync"), r = await ferry(mini, "look"), met = s.is.devices?.filter(d => d.heard !== null).map(d => d.id).sort().join(); T("a drive that's away leaves the shelf as it was, even if devices left their numbers there", met === [pad, lap].map(number).sort().join() && r.code === 2 && /its drive isn't plugged in/.test(r.said) && was && await on(), r.said.trim().slice(-140))
  rmSync(at, { recursive: true }); renameSync(`${at}-away`, at) }

// What somebody put in a chapter after it came can't come back, so it stays. These two are new to each other.
const [yard, shed] = ["yard", "shed"], names = ["Same", "Page", "Note", "Said", "Comment", "Bare"].map(n => `Tides/${n}`); mkdirSync(`${tmp}/yard/Tides`, { recursive: true }); mkdirSync(`${tmp}/shed`)
for (const name of names) writeFileSync(`${tmp}/yard/${name}.cbz`, book())
mkdirSync(`${tmp}/yard/Quick`); for (const n of ["A", "B"]) writeFileSync(`${tmp}/yard/Quick/${n}.cbz`, book())
await share(yard); await ferry(shed, "join", (await ferry(yard, "pair")).is.link); await ferry(shed, "sync", "--shelves"); Object.assign(its, await all(shed)); for (const name of names) await get(shed, name)
T("the shed has all of them", names.every(n => has(shed, n)), files(shed))
const change = (name, f) => { const at = `${tmp}/shed/${name}.cbz`; writeFileSync(at, f(inside(readFileSync(at)))) }
change("Tides/Same", all => zip(all))
change("Tides/Page", all => zip([...all, ["0005.png", picture()]]))
change("Tides/Note", all => zip([...all, ["my notes.txt", Buffer.from("The lamp on page 3!")]]))
change("Tides/Said", all => zip(all.map(([name, b]) => [name, name === "ComicInfo.xml" ? Buffer.from(b.toString().replace("</ComicInfo>", "<Notes>mine</Notes></ComicInfo>")) : b])))
change("Tides/Comment", all => { const z = zip(all), say = Buffer.from("mine"); z.writeUInt16LE(say.length, z.length - 2); return Buffer.concat([z, say]) })
change("Tides/Bare", all => zip([...all.filter(([name]) => name !== "ferry/release.json"), ["my notes.txt", Buffer.from("The lamp on page 3!")]]))
for (const [name, what] of [["Page", "a page"], ["Note", "a note"], ["Said", "something about it"], ["Comment", "a comment"], ["Bare", "a note to, and took the seal out of,"]]) { const r = await drop(shed, `Tides/${name}`); T(`a chapter you added ${what}${name === "Bare" ? "" : " to"} stays`, r.is.removed === 0 && has(shed, `Tides/${name}`), why(r)) }
// Once it's signed as yours it's another release, and nobody else has that one.
{ await ferry(shed, "look"); const tides = (await ferry(shed, "series")).is.series.find(s => s.title === "Tides").id, own = (await ferry(shed, "shelf", "--series", tides)).is.works.filter(w => w.title === "Page" && !w.away), r = await ferry(shed, "remove", own[0]?.release ?? "none")
  T("and the one with your page stays under its new number too", own.length === 1 && own[0].release !== its["Tides/Page"].release && r.is.removed === 0 && has(shed, "Tides/Page"), why(r)) }
{ const says = value => asks(shed, "yours", db => db.prepare("update fact set value = ? where what = 'alone' and cast(about as text) = ?").run(value, number(yard)).changes)
  const said = asks(shed, "yours", db => db.prepare("select value from fact where what = 'alone' and cast(about as text) = ?").get(number(yard))?.value) ?? "1"
  says(""); const r = await drop(shed, "Tides/Same"); T("an older Ferry doesn't count, because it can't tell if you share a folder", r.is.removed === 0 && has(shed, "Tides/Same"), why(r))
  T("and it says what to do about that", /older Ferry.*30 days/.test(why(r))); says(said); if (!has(shed, "Tides/Same")) await get(shed, "Tides/Same")
  // The yard can't tell who asks. It may be the older one, and that one never looks for others in its folder.
  const fact = (what, value) => asks(yard, "yours", db => { const me = number(shed), was = db.prepare("select value from fact where what = ? and cast(about as text) = ?").get(what, me)?.value; db.prepare("update fact set value = ? where what = ? and cast(about as text) = ?").run(value, what, me); return was })
  const looks = fact("alone", ""), no = await drop(shed, "Tides/Same"); T("nobody is told yes while one of your devices has an older Ferry", !!looks && no.is.removed === 0 && has(shed, "Tides/Same"), why(no)); if (!has(shed, "Tides/Same")) await get(shed, "Tides/Same")
  const today = Math.floor(Date.now() / 86_400_000), again = async () => { if (!has(shed, "Tides/Same")) await get(shed, "Tides/Same") }
  fact("alone", String(today - 1)); fact("on", String(today)); const back = await drop(shed, "Tides/Same"); T("or while one went back to an older Ferry, which says it's on but not that it looks", back.is.removed === 0 && has(shed, "Tides/Same"), why(back)); await again()
  fact("alone", ""); fact("on", String(today + 5000)); const ahead = await drop(shed, "Tides/Same"), aged = asks(yard, "index", db => db.prepare("update own set value = ? where name = ?").run(`${today + 5000} ${today - 31}`, `noticed ${number(shed)}`).changes)
  T("or while its clock is years ahead", ahead.is.removed === 0 && has(shed, "Tides/Same"), why(ahead)); await again(); fact("alone", ""); fact("on", String(today + 5000))
  const later = await drop(shed, "Tides/Same"); T("but not for ever, only until nothing new was heard from it for a month", aged === 1 && later.is.removed === 1, why(later)); await again()
  fact("alone", ""); const on = fact("on", String(today - 31)); T("unless that one hasn't been on for a month", !!on); const now = await drop(shed, "Tides/Same"); T("one you changed nothing in can leave", now.is.removed === 1 && !has(shed, "Tides/Same"), why(now)); fact("alone", looks ?? "1"); fact("on", String(today)); await ferry(shed, "sync") }
// B was written a moment ago, and it changes while the shed is still asking about A. Its size stays the same.
{ for (const n of ["A", "B"]) await get(shed, `Quick/${n}`); const at = `${tmp}/shed/Quick/B.cbz`, b = readFileSync(at), quick = (await ferry(shed, "series")).is.series.find(s => s.title === "Quick").id
  up[yard].kill("SIGSTOP"); writeFileSync(at, b); let said = ""; const p = spawn(FERRY, ["remove", quick, `${tmp}/shed`, "--json", "--data", `${tmp}/shed-data`]), over = new Promise(ok => p.on("close", ok)); p.stdout.on("data", d => said += d)
  const marked = () => asks(shed, "index", db => db.prepare("select count(*) as n from own where name like 'leaving %'").get().n) > 0; let saw = false; for (let n = 0; n < 500 && !saw && p.exitCode === null; n++) { saw = marked(); await nap(20) }
  b[b.indexOf(inside(b)[1][1]) + 9000] ^= 1; writeFileSync(at, b); up[yard].kill("SIGCONT"); await over
  T("a page you changed while others were leaving stays", saw && !has(shed, "Quick/A") && has(shed, "Quick/B"), said.trim().slice(-160)) }

// Two devices with one folder, like a drive on the network. What they both have is one file.
const [first1, second1, outer, inner] = ["first1", "second1", "outer", "inner"]
mkdirSync(`${tmp}/nas/comics`, { recursive: true }); for (const who of [first1, second1]) symlinkSync(`${tmp}/nas/comics`, `${tmp}/${who}`)
mkdirSync(`${tmp}/big/comics`, { recursive: true }); symlinkSync(`${tmp}/big`, `${tmp}/outer`); symlinkSync(`${tmp}/big/comics`, `${tmp}/inner`)
for (const who of [first1, inner]) { await ferry(who, "join", (await ferry(pad, "pair")).is.link); await ferry(who, "sync", "--shelves"); await get(who, lone) }
for (const [who, other] of [[second1, first1], [outer, inner]]) { await ferry(who, "join", (await ferry(pad, "pair")).is.link); await ferry(who, "look"); T(`${who} sees what ${other} fetched`, files(who).includes("Chapter 1.cbz")) }
await get(lap, lone)
// Everybody hears where the others are while the pad is up. After that, only the ones a test is about are on.
{ const links = { [lap]: lapped }; for (const who of [first1, second1, outer, inner]) links[who] = await share(who)
  let know = true; for (const [who, other] of [[first1, second1], [second1, first1], [outer, inner], [inner, outer], [first1, lap]]) know &&= await knows(who, other, links[other])
  T("all of them know where each other are", know); for (const who of [pad, lap, first1, second1, outer, inner]) await stop(who)
  const on = who => share(who, /:(\d+)\//.exec(links[who])[1])

  const file = folder => `${tmp}/${folder}/comics/${lone}.cbz`, saved = readFileSync(file("nas")), back = folder => { if (!existsSync(file(folder))) { mkdirSync(`${tmp}/${folder}/comics/Lone`, { recursive: true }); writeFileSync(file(folder), saved) } }
  await on(first1); await on(second1)
  { const report = await ferry(first1, "copies", "--most", "50")
    T("a shared folder does not clear a copy warning", report.is.short.some(w => w.release === its[lone].release)) }
  { const r = await drop(first1, lone); T("two devices with one folder don't count as each other, because it's one file", r.is.removed === 0 && existsSync(file("nas")), why(r)); back("nas") }
  { const both = await Promise.all([first1, second1].map(who => drop(who, lone))); T("and not when both make room at once", both.every(r => r.is.removed === 0) && existsSync(file("nas")), both.map(why).join(" / ")); back("nas") }
   for (const [what, release, bytes] of strange) { const at = `${tmp}/nas/comics/Strange.cbz`; writeFileSync(at, bytes); for (const who of [first1, second1]) await ferry(who, "look")
     const r = await ferry(first1, "remove", release); T(`and not for ${what}`, r.is.removed === 0 && existsSync(at) && /this is its copy too/.test(why(r)), why(r)); rmSync(at, { force: true }) }
  await stop(first1); await stop(second1); await on(outer); await on(inner)
  for (const who of [inner, outer]) { const r = await drop(who, lone); T(`${who} keeps it when one has a part of the other's folder`, r.is.removed === 0 && existsSync(file("big")), why(r)); back("big") }
  await stop(outer); await stop(inner)

  // The last one here is the lap, with a copy of its own. A device that moved out of the folder doesn't matter for good, if somebody else has the chapter.
  await on(lap); const other = `${tmp}/nas/comics/.ferry-devices/${number(second1)}`, month = new Date(Date.now() - 31 * 86_400_000), early = await drop(first1, lone)
  T("it stays while the other device was in the folder lately", early.is.removed === 0 && existsSync(file("nas")), why(early)); back("nas")
  // A program that copies the folder anywhere else may give the number another name until it has come.
  const cloud = `${tmp}/nas/comics/.ferry-devices/.${number(second1)}.icloud`; if (existsSync(other)) renameSync(other, cloud); const hid = await drop(first1, lone); T("or its number is there under a longer name", existsSync(cloud) && hid.is.removed === 0 && existsSync(file("nas")), why(hid)); back("nas"); if (existsSync(cloud)) renameSync(cloud, other)
  if (existsSync(other)) utimesSync(other, month, month)
  // The lap's own folder may be a copy of this one that a program keeps the same, and the lap was off for a month.
  const marker = `${tmp}/nas/comics/.ferry-devices/${number(lap)}`; mkdirSync(`${tmp}/nas/comics/.ferry-devices`, { recursive: true }); writeFileSync(marker, ""); utimesSync(marker, month, month)
  const old = await drop(first1, lone); T("a device whose number is in the folder never counts, however old that is", old.is.removed === 0 && existsSync(file("nas")), why(old)); T("and it says what to do if the folder isn't shared any more", /no other device uses that folder, and no program copies it anywhere else, delete .*\.ferry-devices/.test(why(old))); back("nas"); rmSync(marker)
  // The lap can't leave its number, so it can't promise anything.
  rmSync(`${tmp}/lap/.ferry-devices`, { recursive: true, force: true }); chmodSync(`${tmp}/lap`, 0o555); const shut = await drop(first1, lone); chmodSync(`${tmp}/lap`, 0o755)
  T("one that can't write to its folder doesn't count, and that's what it says", shut.is.removed === 0 && existsSync(file("nas")) && /can't write to its comics folder/.test(why(shut)), why(shut)); back("nas")
  const r = await drop(first1, lone); T("and can leave once that's more than a month ago", existsSync(other) && r.is.removed === 1 && !existsSync(file("nas")) && has(lap, lone), why(r)) }

exit()
