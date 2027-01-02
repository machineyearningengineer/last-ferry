// A chapter is asked for only where it was listed, checked from outside: two people you've copied from, and only one of them ever
// showed you this chapter. The other mustn't hear that you want it, or that you have it. node ferry/listed.test.mjs
import { fileURLToPath } from "node:url"
import { command } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { link as invited, keyOf } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-listed-"), up = {}
let bad = 0
process.on("exit", () => { for (const p of Object.values(up)) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])
const pages = () => Array.from({ length: 4 }, (_, n) => [`${n + 1}.png`, picture()])
const run = command(FERRY, tmp)
const share = (who, owner = who) => { const p = up[who] = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", "0", "--data", `${tmp}/${owner}-data`]); return invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${owner}-data`) }
const stop = who => new Promise(ok => { up[who].on("exit", ok); up[who].kill("SIGKILL") })
// A chapter you copy gets a folder of its own.
const inside = (who, name) => existsSync(`${tmp}/${who}/${name}`) ? `${name}/${name}.cbz` : `${name}.cbz`, file = (who, name) => `${tmp}/${who}/${inside(who, name)}`, sources = `${tmp}/ben-data/sources.json`
const whole = async name => { const c = await fromCbz(readFileSync(file("ben", name))).catch(() => null); return !!c?.release && c.missing === 0 }
/** One bit of a page goes bad on the disk, and nobody wrote to the file. */
const rot = (name, who = "ben") => {
  const at = file(who, name), b = readFileSync(at); b[3000] ^= 1; writeFileSync(at, b)
  const s = statSync(at, { bigint: true }), data = `${tmp}/${who}-data`, db = new DatabaseSync(`${data}/${readdirSync(data).find(f => /^[0-9a-f]+-.*\.db$/.test(f))}`)
  db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, inside(who, name)); db.close()
}

for (const who of ["ann", "cat", "ben", "dan", "eve"]) mkdirSync(`${tmp}/${who}`)
for (const name of ["Low Tide", "Paper Fox"]) writeFileSync(file("ann", name), zip(pages()))
writeFileSync(file("cat", "Night Garden"), zip(pages()))
const [ann, cat] = await Promise.all([share("ann"), share("cat")])
for (const link of [ann, cat]) {
  const listed = await run("eve", "copy", link, "--opened")
  T("following adds a shelf without copying its chapters", listed.code === 0 && !readdirSync(tmp + "/eve", { recursive: true }).some(f => f.endsWith(".cbz")))
}
await run("ben", "copy", cat, "--keep-free", "0"); await stop("cat")

// From here on, something else answers at Cat's address. It counts who calls, and hangs up.
let calls = 0
const spy = createServer(s => { calls++; s.on("error", () => {}); s.destroy() }); await new Promise(ok => spy.listen(0, "127.0.0.1", ok)); spy.unref()
const moved = () => writeFileSync(sources, JSON.stringify(JSON.parse(readFileSync(sources)).map(s => keyOf(s.link) === keyOf(cat) ? { ...s, link: `http://127.0.0.1:${spy.address().port}/#${keyOf(cat)}` } : s)))
moved()
const copied = await run("ben", "copy", ann, "--keep-free", "0")
T("a chapter arrives, and somebody who never listed it isn't asked", copied.code === 0 && await whole("Low Tide") && calls === 0, `${calls} calls`)

rot("Low Tide"); await run("ben", "check")
const mended = await run("ben", "repair", "--keep-free", "0")
T("it's mended by whoever listed it, and nobody else is asked", mended.code === 0 && await whole("Low Tide") && calls === 0, `${calls} calls`)

// Dan made the same chapter from the same pages, so his list has another name. Ann's still says she has them.
writeFileSync(file("dan", "Mine"), readFileSync(file("ann", "Paper Fox"))); await run("dan", "look"); await run("dan", "copy", ann, "--opened")
rot("Mine", "dan"); await run("dan", "check"); const twin = await run("dan", "repair", "--keep-free", "0")
T("the same pages under somebody else's name are found too", twin.code === 0 && (await run("dan", "check")).code === 0, twin.said.trim().split("\n").at(-1))

await stop("ann")
for (const [query, title] of [["tide", "Low Tide"], ["garden", "Night Garden"]]) {
  const found = await run("eve", "find", query, "--json")
  const hits = JSON.parse(found.said)
  T("offline search finds " + title + " on a followed shelf", found.code === 0 && !hits.guess &&
    hits.series.length === 1 && hits.series[0].title === title && !readdirSync(tmp + "/eve", { recursive: true }).some(f => f.endsWith(".cbz")))
}
rot("Low Tide"); await run("ben", "check")
const alone = await run("ben", "repair", "--keep-free", "0")
T("with them away it stays damaged, and still nobody else is asked", alone.code === 1 && calls === 0, `${calls} calls`)

// The same caller is noticed when it's about something Cat did list. Otherwise the tests above would prove nothing.
rot("Night Garden"); await run("ben", "check"); await run("ben", "repair", "--keep-free", "0")
T("somebody who did list it is asked", calls > 0, `${calls} calls`)
// A publisher can share more than one folder. Both notices use the same key.
for (const who of ["north", "south", "both", "download"]) mkdirSync(`${tmp}/${who}`)
for (const title of ["north", "south"]) writeFileSync(file(title, title), zip(pages()))
const north = await share("north"), south = await share("south", "north")
T("the two shelves have one publisher", keyOf(north) === keyOf(south))
for (const who of ["both", "download"]) {
  const flags = who === "both" ? ["--opened"] : ["--keep-free", "0"]
  for (const source of [north, south, north, south]) {
    const result = await run(who, "copy", source, ...flags)
    T("alternating shelves keeps both histories for " + who, result.code === 0)
  }
  for (const title of ["north", "south"]) {
    const found = await run(who, "find", title, "--json")
    T(who + " still has " + title, found.code === 0 && JSON.parse(found.said).series.length === 1)
  }
}
process.exit(bad ? 1 : 0)
