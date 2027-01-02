// A shelf that looks after itself, checked from outside: what goes bad on the disk is noticed and mended while Ferry is sharing, and nothing you changed is ever undone. node ferry/mend.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-mend-"), up = {}
let bad = 0
process.on("exit", () => { for (const p of Object.values(up)) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const nap = ms => new Promise(ok => setTimeout(ok, ms))
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])
const pages = () => Array.from({ length: 4 }, (_, n) => [`${n + 1}.png`, picture()])

const ferry = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, `${tmp}/${who}`, ...a, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", code => { let is = {}; try { is = JSON.parse(said) } catch {} ok({ code, is, said: said + wrong }) })
})
const copy = (from, who) => new Promise(ok => { const p = spawn(FERRY, ["copy", from, `${tmp}/${who}`, "--keep-free", "0", "--data", `${tmp}/${who}-data`]); p.on("exit", ok) })
const share = (who, port = "0") => new Promise(ok => {
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", port, "--data", `${tmp}/${who}-data`])
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL") })
// A chapter you copy gets a folder of its own.
const inside = (who, name) => existsSync(`${tmp}/${who}/${name}`) ? `${name}/${name}.cbz` : `${name}.cbz`, file = (who, name) => `${tmp}/${who}/${inside(who, name)}`
const index = (who, f) => { const at = `${tmp}/${who}-data`, db = new DatabaseSync(`${at}/${readdirSync(at).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); try { return f(db) } finally { db.close() } }
const own = (who, name) => index(who, db => db.prepare("select value from own where name = ?").get(name)?.value)
// Changes the bytes, and makes it look as if nobody wrote to the file. That's what a bad disk looks like, or one that drops out for a moment.
const turns = (who, name, b) => {
  const at = file(who, name); writeFileSync(at, b); const s = statSync(at, { bigint: true })
  index(who, db => db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, inside(who, name)))
}
const rot = (who, name, byte) => { const b = readFileSync(file(who, name)); b[byte] ^= 1; turns(who, name, b) }
const until = async (ok, ms = 15000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(200)) if (await ok()) return true; return false }
const tomorrow = who => index(who, db => { db.exec("delete from own where name = 'mended'"); db.exec("update own set value = '0 0 0' where name = 'round'") })

// Each story has a shelf of its own, copied from Ann's, so none waits for another. Ferry starts looking five seconds after it opens.
mkdirSync(`${tmp}/ann`); for (const name of ["Low Tide", "Night Garden", "Paper Fox"]) writeFileSync(file("ann", name), zip(pages()))
const link = await share("ann")
// Every page the publisher signed is there and right, and so is the signature.
const whole = async (who, name) => { const c = await fromCbz(readFileSync(file(who, name))).catch(() => null); return !!c?.release && c.missing === 0 }
const state = async who => (await ferry(who, "state")).is, healthy = async who => (await state(who)).troubles.length === 0
/** Opens it as if it were tomorrow, waits until Ferry has looked and mended what it could, and closes it. */
const day = async (who, ms = 0) => { tomorrow(who); await share(who); if (!await until(() => own(who, "mended"))) throw Error("Repair round did not finish"); await nap(ms); await stop(who) }
const endless = b => { b = Buffer.from(b); b.fill(0, b.length - 22); return b }, same = (who, name, b) => readFileSync(file(who, name)).equals(b), size = (who, name) => readFileSync(file(who, name)).length

await Promise.all([
  (async (who = "ben") => {
    await copy(link, who); rot(who, "Low Tide", 3000); T("one changed bit is enough to spoil it", !await whole(who, "Low Tide")); await share(who)
    T("a file that went bad is mended by itself, with every page right", await until(() => whole(who, "Low Tide")))
    // The file is put right first, and it's written down a moment later.
    const both = async () => { const kinds = (await ferry(who, "news")).is.news.map(n => n.kind); return kinds.includes("page.damaged") && kinds.includes("page.mended") && await healthy(who) }
    T("and it says both things happened", await until(both))
    T("a small shelf is read whole on the first day", (await state(who)).last_check > Date.now() / 1000 - 60); await stop(who)
    rot(who, "Night Garden", 3000); await share(who); await nap(7000)
    T("it's read once a day, not every time you open it", await healthy(who)); await stop(who)
  })(),
  (async (who = "cat") => {
    mkdirSync(`${tmp}/bea`); writeFileSync(file("bea", "Night Garden"), zip(pages())); const from = await share("bea"), port = /:(\d+)\//.exec(from)[1]; await copy(from, who); await stop("bea")
    rot(who, "Night Garden", 3000); const rotten = readFileSync(file(who, "Night Garden")); await share(who)
    T("with nobody there, it's noticed and left alone", await until(async () => !await healthy(who)) && await until(() => own(who, "mended")) && same(who, "Night Garden", rotten)); await stop(who)
    await share("bea", port); tomorrow(who); await share(who)
    T("and it's mended on another day, when somebody is", await until(() => whole(who, "Night Garden"))); await stop(who)
  })(),
  (async (who = "dan") => {
    await copy(link, who); await share(who); const mine = zip(pages()); writeFileSync(file(who, "Paper Fox"), mine); const checked = await until(() => own(who, "round") && !own(who, "round").startsWith("0 "))
    T("a file you changed yourself is never put back", checked && same(who, "Paper Fox", mine) && await healthy(who)); await stop(who)
  })(),
  // A note beside the pages goes bad with one of them. Mending would leave the note out, so that waits for you.
  (async (who = "eve") => {
    mkdirSync(`${tmp}/${who}`); const credits = picture(), noted = zip([...pages(), ["credits.png", credits], ["note.txt", Buffer.from("from my sister ".repeat(50))]])
    writeFileSync(file(who, "Noted"), noted); writeFileSync(file(who, "Other"), zip([["1.png", credits]])); await ferry(who, "look")
    rot(who, "Noted", noted.indexOf("from my sister") + 20); rot(who, "Noted", noted.indexOf(credits) + 500); const torn = readFileSync(file(who, "Noted")); await day(who, 1500)
    T("nothing is left out while nobody's looking", same(who, "Noted", torn))
    const asked = await ferry(who, "repair"); T("and it's mended when you ask, and says what it left out", asked.is.mended?.join() === "Noted.cbz" && asked.is.notes_lost.join() === "note.txt")
  })(),
  // The list at the end of a CBZ can't be read. Nobody knows what else was in it, so that waits for you too.
  (async (who = "fay") => {
    mkdirSync(`${tmp}/${who}`); const credits = picture(), listed = zip([...pages(), ["credits.png", credits], ["note.txt", Buffer.from("from my brother")]])
    writeFileSync(file(who, "Listed"), listed); writeFileSync(file(who, "Other"), zip([["1.png", credits]])); await ferry(who, "look")
    const cut = endless(listed); cut[cut.indexOf(credits) + 500] ^= 1; turns(who, "Listed", cut); await day(who, 1500)
    T("with its list gone, nothing is left out while nobody's looking", same(who, "Listed", cut))
    const told = await ferry(who, "repair"); T("and when you ask, it's mended and you hear that something may be missing", told.is.mended?.join() === "Listed.cbz" && told.is.notes_lost.join() === "Anything beside the pages in Listed.cbz", told.is.notes_lost?.join())
  })(),
  // The drive drops out on the first look, so no page is known. It's back for a check, and drops out again while mending.
  (async (who = "gus") => {
    mkdirSync(`${tmp}/${who}`); const good = zip(pages()), away = endless(good)
    const unread = async name => { writeFileSync(file(who, name), away); await ferry(who, "look"); turns(who, name, good); const { code, is } = await ferry(who, "check"); turns(who, name, away); return code === 1 && is.damaged.map(d => d.file).join() === `${name}.cbz` }
    T("a comic that couldn't be read the first time counts as damaged later", await unread("Asked")); let r = await ferry(who, "repair")
    T("mending never puts an empty file in its place", same(who, "Asked", away), `${away.length} bytes, now ${size(who, "Asked")}`); T("and it says why it wasn't mended", r.code === 1 && /nothing to mend it with, and it still can't be read/.test(r.is.left[0]?.why), r.is.left[0]?.why)
    turns(who, "Asked", good); r = await ferry(who, "repair"); T("once the drive is back, the same words read it again", /It was read again just now/.test(r.is.left[0]?.why) && same(who, "Asked", good) && await healthy(who), r.is.left[0]?.why)
    await unread("Alone"); await day(who, 1500); T("nor does it when it mends by itself", same(who, "Alone", away), `${away.length} bytes, now ${size(who, "Alone")}`)
    turns(who, "Alone", good); tomorrow(who); await share(who); T("and that one is read again by itself too", await until(() => healthy(who)) && same(who, "Alone", good)); await stop(who)
  })(),
  // The drive only drops out for a moment, and the comic is fine. What Ferry can't read then isn't in the new file, so the old one has to stay.
  (async (who = "hal") => {
    await copy(link, who); const old = (name, n = "") => { try { return readFileSync(`${file(who, name)}${n}.old`) } catch { return Buffer.alloc(0) } }, before = async (name, first, then) => { writeFileSync(file(who, name), first); await ferry(who, "look"); turns(who, name, then); await ferry(who, "check"); return (await ferry(who, "repair")).is }
    const third = pages(), three = zip(third), skipped = Buffer.from(three); skipped.fill(0, three.indexOf(third[2][1]), three.indexOf(third[2][1]) + 100); const ended = endless(three)
    let r = await before("Three", skipped, ended); T("a page the first look missed is still in the old file", old("Three").equals(ended) && r.mended?.join() === "Three.cbz" && r.kept?.join() === "Three.cbz.old", `${ended.length} bytes, now ${size(who, "Three")} and ${old("Three").length} beside it`)
    const extra = zip([...pages(), ["bonus.gif", Buffer.concat([Buffer.from("GIF89a"), randomBytes(9000)])], ["note.txt", Buffer.from("from my aunt")]]), gone = endless(extra); writeFileSync(`${file(who, "Extra")}.old`, "mine")
    r = await before("Extra", extra, gone); T("so are a GIF and a note, and an older file with that name isn't written over", old("Extra", " (2)").equals(gone) && old("Extra").equals(Buffer.from("mine")) && r.kept?.join() === "Extra.cbz (2).old", r.kept?.join())
    await ferry(who, "look"); const packed = await new Promise(ok => { const p = spawn(FERRY, ["pack", `${tmp}/all.ferry`, `${tmp}/${who}`, "--keep-free", "0", "--data", `${tmp}/${who}-data`]); let said = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => said += d); p.on("close", () => ok(said)) })
    T("they aren't comics on the shelf, and a pack says they aren't in it", /Not in it, because Ferry can't read them: .*Extra\.cbz \(2\)\.old/.test(packed) && !index(who, db => db.prepare("select cast(path as text) as at from file").all()).some(f => f.at.endsWith(".old")), packed.trim().split("\n").at(-1))
    rot(who, "Low Tide", 3000); await ferry(who, "check"); await ferry(who, "repair"); T("and mending something else leaves them there", old("Three").equals(ended) && old("Extra", " (2)").equals(gone))
    // A mend that stopped halfway leaves only the new file, under a name that isn't on the shelf.
    rot(who, "Low Tide", 3000); await ferry(who, "check"); const low = file(who, "Low Tide"); renameSync(low, `${low}.new`); r = await ferry(who, "repair")
    T("if a comic is missing and a mended one is beside it, mending says so", /missing, and Low Tide\.cbz\.new/.test(r.is.left?.[0]?.why) && statSync(`${low}.new`).size > 0, r.is.left?.[0]?.why); renameSync(`${low}.new`, low)
  })(),
])
T("nothing half-finished is left behind", ["ben", "cat", "dan", "eve", "fay", "gus", "hal"].every(who => readdirSync(`${tmp}/${who}`, { recursive: true }).every(f => !f.includes(".part") && !f.endsWith(".new"))))
process.exit(bad ? 1 : 0)
