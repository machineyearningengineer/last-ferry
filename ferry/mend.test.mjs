// A shelf that looks after itself, checked from outside: what goes bad on the disk is noticed and mended while Ferry is sharing, and nothing you changed is ever undone. node ferry/mend.test.mjs
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? new URL("../target/release/ferry", import.meta.url).pathname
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
  const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", port, "--data", `${tmp}/${who}-data`]); let said = ""
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL") })
const file = (who, name) => `${tmp}/${who}/${name}.cbz`, print = at => createHash("sha256").update(readFileSync(at)).digest("hex")
const index = (who, f) => { const at = `${tmp}/${who}-data`, db = new DatabaseSync(`${at}/${readdirSync(at).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); try { return f(db) } finally { db.close() } }
const own = (who, name) => index(who, db => db.prepare("select value from own where name = ?").get(name)?.value)
// Changes one bit, and makes it look as if nobody wrote to the file. That's what a disk going bad looks like.
const rot = (who, name, byte) => {
  const at = file(who, name), b = readFileSync(at); b[byte] ^= 1; writeFileSync(at, b); const s = statSync(at, { bigint: true })
  index(who, db => db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, `${name}.cbz`))
}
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

tomorrow("ben"); await share("ben"); const mine = zip(pages()); writeFileSync(file("ben", "Paper Fox"), mine); await until(() => own("ben", "round") && !own("ben", "round").startsWith("0 "))
T("a file you changed yourself is never put back", readFileSync(file("ben", "Paper Fox")).equals(mine) && (await ferry("ben", "state")).is.troubles.length === 0); await stop("ben")

// A note beside the pages goes bad with one of them. Mending would leave the note out, so that waits for you.
const credits = picture(), noted = zip([...pages(), ["credits.png", credits], ["note.txt", Buffer.from("from my sister ".repeat(50))]]); writeFileSync(file("ben", "Noted"), noted); writeFileSync(file("ben", "Other"), zip([["1.png", credits]])); await ferry("ben", "look")
rot("ben", "Noted", noted.indexOf("from my sister") + 20); rot("ben", "Noted", noted.indexOf(credits) + 500); const torn = print(file("ben", "Noted")); tomorrow("ben"); await share("ben"); await until(() => own("ben", "mended"))
await nap(500); T("nothing is left out while nobody's looking", print(file("ben", "Noted")) === torn); await stop("ben")
const asked = await ferry("ben", "repair"); T("and it's mended when you ask, and says what it left out", asked.is.mended?.join() === "Noted.cbz" && asked.is.notes_lost.join() === "note.txt")
T("nothing half-finished is left behind", readdirSync(`${tmp}/ben`).every(f => !f.includes(".part")))
process.exit(bad ? 1 : 0)
