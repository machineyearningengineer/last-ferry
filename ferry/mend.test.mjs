// A shelf that looks after itself, checked from outside: what goes bad on the disk is noticed and mended while Ferry is sharing, and nothing you changed is ever undone. node ferry/mend.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs"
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
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("exit", code => { let is = {}; try { is = JSON.parse(said) } catch {} ok({ code, is, said: said + wrong }) })
})
const copy = (from, who) => new Promise(ok => { const p = spawn(FERRY, ["copy", from, `${tmp}/${who}`, "--keep-free", "0", "--data", `${tmp}/${who}-data`]); p.on("exit", ok) })
const share = (who, port = "0") => new Promise(ok => {
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", port, "--data", `${tmp}/${who}-data`])
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL") })
const file = (who, name) => `${tmp}/${who}/${name}.cbz`, print = at => createHash("sha256").update(readFileSync(at)).digest("hex")
const index = (who, f) => { const at = `${tmp}/${who}-data`, db = new DatabaseSync(`${at}/${readdirSync(at).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); try { return f(db) } finally { db.close() } }
const own = (who, name) => index(who, db => db.prepare("select value from own where name = ?").get(name)?.value)
// Changes the bytes, and makes it look as if nobody wrote to the file. That's what a bad disk looks like, or one that drops out for a moment.
const turns = (who, name, b) => {
  const at = file(who, name); writeFileSync(at, b); const s = statSync(at, { bigint: true })
  index(who, db => db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, `${name}.cbz`))
}
const rot = (who, name, byte) => { const b = readFileSync(file(who, name)); b[byte] ^= 1; turns(who, name, b) }
const until = async (ok, ms = 15000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(200)) if (await ok()) return true; return false }
const tomorrow = who => index(who, db => { db.exec("delete from own where name = 'mended'"); db.exec("update own set value = '0 0 0' where name = 'round'") })

for (const who of ["ann", "ben"]) mkdirSync(`${tmp}/${who}`)
for (const name of ["Low Tide", "Night Garden", "Paper Fox"]) writeFileSync(file("ann", name), zip(pages()))
const link = await share("ann"), port = /:(\d+)\//.exec(link)[1]; await copy(link, "ben")
// Every page the publisher signed is there and right, and so is the signature.
const whole = async name => { const c = await fromCbz(readFileSync(file("ben", name))).catch(() => null); return !!c?.release && c.missing === 0 }

rot("ben", "Low Tide", 3000); T("one changed bit is enough to spoil it", !await whole("Low Tide")); await share("ben")
T("a file that went bad is mended by itself, with every page right", await until(() => whole("Low Tide")))
// The file is put right first, and it's written down a moment later.
const both = async () => { const kinds = (await ferry("ben", "news")).is.news.map(n => n.kind); return kinds.includes("page.damaged") && kinds.includes("page.mended") && (await ferry("ben", "state")).is.troubles.length === 0 }
T("and it says both things happened", await until(both))
T("a small shelf is read whole on the first day", (await ferry("ben", "state")).is.last_check > Date.now() / 1000 - 60)
await stop("ben")

rot("ben", "Night Garden", 3000); const rotten = print(file("ben", "Night Garden")); await share("ben"); await nap(7000)
T("it's read once a day, not every time you open it", (await ferry("ben", "state")).is.troubles.length === 0); await stop("ben")

await stop("ann"); tomorrow("ben"); await share("ben")
T("with nobody there, it's noticed and left alone", await until(async () => (await ferry("ben", "state")).is.troubles.length === 1) && await until(() => own("ben", "mended")) && print(file("ben", "Night Garden")) === rotten); await stop("ben")
await share("ann", port); tomorrow("ben"); await share("ben")
T("and it's mended on another day, when somebody is", await until(() => whole("Night Garden"))); await stop("ben")

tomorrow("ben"); await share("ben"); const mine = zip(pages()); writeFileSync(file("ben", "Paper Fox"), mine); const checked = await until(() => own("ben", "round") && !own("ben", "round").startsWith("0 "))
T("a file you changed yourself is never put back", checked && readFileSync(file("ben", "Paper Fox")).equals(mine) && (await ferry("ben", "state")).is.troubles.length === 0); await stop("ben")

// A note beside the pages goes bad with one of them. Mending would leave the note out, so that waits for you.
const credits = picture(), noted = zip([...pages(), ["credits.png", credits], ["note.txt", Buffer.from("from my sister ".repeat(50))]]); writeFileSync(file("ben", "Noted"), noted); writeFileSync(file("ben", "Other"), zip([["1.png", credits]])); await ferry("ben", "look")
rot("ben", "Noted", noted.indexOf("from my sister") + 20); rot("ben", "Noted", noted.indexOf(credits) + 500); const torn = print(file("ben", "Noted")); tomorrow("ben"); await share("ben"); const roundDone = await until(() => own("ben", "mended"))
await nap(500); T("nothing is left out while nobody's looking", roundDone && print(file("ben", "Noted")) === torn); await stop("ben")
const asked = await ferry("ben", "repair"); T("and it's mended when you ask, and says what it left out", asked.is.mended?.join() === "Noted.cbz" && asked.is.notes_lost.join() === "note.txt")

// The list at the end of a CBZ can't be read. Nobody knows what else was in it, so that waits for you too.
const endless = b => { b = Buffer.from(b); b.fill(0, b.length - 22); return b }, same = (name, b) => readFileSync(file("ben", name)).equals(b)
const listed = zip([...pages(), ["credits.png", credits], ["note.txt", Buffer.from("from my brother")]]); writeFileSync(file("ben", "Listed"), listed); await ferry("ben", "look")
const cut = endless(listed); cut[cut.indexOf(credits) + 500] ^= 1; turns("ben", "Listed", cut); tomorrow("ben"); await share("ben"); const listedDone = await until(() => own("ben", "mended")); await nap(1500); await stop("ben")
T("with its list gone, nothing is left out while nobody's looking", listedDone && same("Listed", cut))
const told = await ferry("ben", "repair"); T("and when you ask, it's mended and you hear that something may be missing", told.is.mended?.join() === "Listed.cbz" && told.is.notes_lost.join() === "Anything beside the pages in Listed.cbz", told.is.notes_lost?.join())

// The drive drops out on the first look, so no page is known. It's back for a check, and drops out again while mending.
const good = zip(pages()), away = endless(good), healthy = async () => (await ferry("ben", "state")).is.troubles.length === 0
const unread = async name => { writeFileSync(file("ben", name), away); await ferry("ben", "look"); turns("ben", name, good); const { code, is } = await ferry("ben", "check"); turns("ben", name, away); return code === 1 && is.damaged.map(d => d.file).join() === `${name}.cbz` }
T("a comic that couldn't be read the first time counts as damaged later", await unread("Asked")); let r = await ferry("ben", "repair")
T("mending never puts an empty file in its place", same("Asked", away), `${away.length} bytes, now ${readFileSync(file("ben", "Asked")).length}`); T("and it says why it wasn't mended", r.code === 1 && /nothing to mend it with, and it still can't be read/.test(r.is.left[0]?.why), r.is.left[0]?.why)
turns("ben", "Asked", good); r = await ferry("ben", "repair"); T("once the drive is back, the same words read it again", /It was read again just now/.test(r.is.left[0]?.why) && same("Asked", good) && await healthy(), r.is.left[0]?.why)
await unread("Alone"); tomorrow("ben"); await share("ben"); const aloneDone = await until(() => own("ben", "mended")); await nap(1500); await stop("ben")
T("nor does it when it mends by itself", aloneDone && same("Alone", away), `${away.length} bytes, now ${readFileSync(file("ben", "Alone")).length}`)
turns("ben", "Alone", good); tomorrow("ben"); await share("ben"); T("and that one is read again by itself too", await until(healthy) && same("Alone", good)); await stop("ben")

// The drive only drops out for a moment, and the comic is fine. What Ferry can't read then isn't in the new file, so the old one has to stay.
const old = (name, n = "") => { try { return readFileSync(`${file("ben", name)}${n}.old`) } catch { return Buffer.alloc(0) } }, before = async (name, first, then) => { writeFileSync(file("ben", name), first); await ferry("ben", "look"); turns("ben", name, then); await ferry("ben", "check"); return (await ferry("ben", "repair")).is }
const third = pages(), three = zip(third), skipped = Buffer.from(three); skipped.fill(0, three.indexOf(third[2][1]), three.indexOf(third[2][1]) + 100); const ended = endless(three)
r = await before("Three", skipped, ended); T("a page the first look missed is still in the old file", old("Three").equals(ended) && r.mended?.join() === "Three.cbz" && r.kept?.join() === "Three.cbz.old", `${ended.length} bytes, now ${readFileSync(file("ben", "Three")).length} and ${old("Three").length} beside it`)
const extra = zip([...pages(), ["bonus.gif", Buffer.concat([Buffer.from("GIF89a"), randomBytes(9000)])], ["note.txt", Buffer.from("from my aunt")]]), gone = endless(extra); writeFileSync(`${file("ben", "Extra")}.old`, "mine")
r = await before("Extra", extra, gone); T("so are a GIF and a note, and an older file with that name isn't written over", old("Extra", " (2)").equals(gone) && old("Extra").equals(Buffer.from("mine")) && r.kept?.join() === "Extra.cbz (2).old", r.kept?.join())
await ferry("ben", "look"); const packed = await new Promise(ok => { const p = spawn(FERRY, ["pack", `${tmp}/all.ferry`, `${tmp}/ben`, "--keep-free", "0", "--data", `${tmp}/ben-data`]); let said = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => said += d); p.on("exit", () => ok(said)) })
T("they aren't comics on the shelf, and a pack says they aren't in it", /Not in it, because Ferry can't read them: .*Extra\.cbz \(2\)\.old/.test(packed) && !index("ben", db => db.prepare("select cast(path as text) as at from file").all()).some(f => f.at.endsWith(".old")), packed.trim().split("\n").at(-1))
rot("ben", "Low Tide", 3000); await ferry("ben", "check"); await ferry("ben", "repair"); T("and mending something else leaves them there", old("Three").equals(ended) && old("Extra", " (2)").equals(gone))
// A mend that stopped halfway leaves only the new file, under a name that isn't on the shelf.
rot("ben", "Low Tide", 3000); await ferry("ben", "check"); const low = file("ben", "Low Tide"); renameSync(low, `${low}.new`); r = await ferry("ben", "repair")
T("if a comic is missing and a mended one is beside it, mending says so", /missing, and Low Tide\.cbz\.new/.test(r.is.left?.[0]?.why) && statSync(`${low}.new`).size > 0, r.is.left?.[0]?.why); renameSync(`${low}.new`, low)
T("nothing half-finished is left behind", readdirSync(`${tmp}/ben`).every(f => !f.includes(".part") && !f.endsWith(".new")))
process.exit(bad ? 1 : 0)
