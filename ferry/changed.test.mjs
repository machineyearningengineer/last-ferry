// Somebody changes a comic that isn't theirs, checked from outside: whoever copies it hears that it was changed, a seal that got lost comes back, and nobody can put their name on yours. node ferry/changed.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { unzip } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { keyOf, link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), SEAL = "ferry/release.json"
const tmp = mkdtempSync(tmpdir() + "/ferry-changed-"), up = new Map
let bad = 0
process.on("exit", () => { for (const p of up.values()) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(5000)])
const must = (who, ...a) => new Promise((ok, no) => { const p = spawn(FERRY, [...a, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", () => { try { ok(JSON.parse(said)) } catch { no(Error(`${who} ${a.join(" ")}: ${said}${wrong}`)) } }) })
const share = (who, name) => { const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--name", name, "--port", "0", "--data", `${tmp}/${who}-data`]); up.set(who, p); return invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`) }
const stop = who => new Promise(ok => { const p = up.get(who); up.delete(who); p.on("exit", ok); p.kill("SIGKILL") })
const at = (who, n) => `${tmp}/${who}/Low Tide/Low Tide ${n}.cbz`
const about = n => ["ComicInfo.xml", Buffer.from(`<?xml version="1.0"?>\n<ComicInfo><Series>Low Tide</Series><Number>${n}</Number><Translator>Harbour</Translator></ComicInfo>`)]
const copy = (who, link) => must(who, "copy", link, `${tmp}/${who}`, "--keep-free", "0"), look = who => must(who, "look", `${tmp}/${who}`)
/** The chapters somebody has, by their number. */
const list = async who => { const s = (await must(who, "series", `${tmp}/${who}`)).series.find(s => s.title === "Low Tide"); return Object.fromEntries((await must(who, "shelf", `${tmp}/${who}`, "--series", s.id)).works.map(w => [w.number, w])) }
/** Only you see a copy, until you choose to share it. */
const open = async who => { for (const { id } of (await must(who, "shown", `${tmp}/${who}`)).private) await must(who, "private", id, `${tmp}/${who}`, "--off") }
/** Which version of itself one is. The list only counts them once there are several here. */
const version = async (who, w) => (await must(who, "pages", w.release, `${tmp}/${who}`)).revision
/** Rewrites a comic the way another program would. `keep` leaves the publisher's seal in it. */
const edit = (who, n, how, keep = true) => {
  const all = unzip(readFileSync(at(who, n))), isPage = ([name]) => name !== SEAL && !name.endsWith(".xml"), pages = how(all.filter(isPage).map(([, b]) => b))
  writeFileSync(at(who, n), zip([...pages.map((b, i) => [`${String(i + 1).padStart(4, "0")}.png`, b]), ...all.filter(f => !isPage(f) && (keep || f[0] !== SEAL))]))
}
/** Adds files beside the pages, or writes them in another order on the disk. The pages stay the same. */
const beside = (who, n, how) => writeFileSync(at(who, n), zip(how(unzip(readFileSync(at(who, n))))))
const until = async ok => { for (const end = Date.now() + 25000; Date.now() < end; await new Promise(ok => setTimeout(ok, 150))) try { if (await ok()) return true } catch {} return false }
const swap = page => pages => pages.with(page, picture()), same = pages => pages
const index = who => { for (const f of readdirSync(`${tmp}/${who}-data`)) if (/^[0-9a-f]+-/.test(f)) rmSync(`${tmp}/${who}-data/${f}`) }
const signed = (who, n) => { const raw = unzip(readFileSync(at(who, n))).find(([name]) => name === SEAL)[1]; return { print: createHash("sha256").update(raw).digest("hex"), ...JSON.parse(JSON.parse(raw).body) } }

const N = [1, 2, 3, 4, 5, 6, 7, 8, 9]
mkdirSync(`${tmp}/ann/Low Tide`, { recursive: true }); for (const n of N) writeFileSync(at("ann", n), zip([...Array.from({ length: 5 }, (_, i) => [`${i + 1}.png`, picture()]), about(n)]))
const ann = await share("ann", "Ann's comics"), key = keyOf(ann); await copy("ben", ann)
const first = await list("ben"), originals = N.map(n => readFileSync(at("ben", n)))
T("a copy nobody touched says nothing", N.every(n => first[n].changed === null && signed("ben", n).by === key && !("was" in signed("ben", n))))

edit("ben", 1, swap(2))                                             // the seal is still inside
edit("ben", 2, swap(2), false)                                      // it isn't
edit("ben", 3, same, false)                                         // nothing changed but the seal
edit("ben", 4, p => p.toSpliced(2, 0, picture()))                   // one page more
edit("ben", 5, p => [p[1], p[0], ...p.slice(2)])                    // another order
writeFileSync(at("ben", 6), zip([["1.png", picture()], about(6)]))  // another comic with the same name
edit("ben", 7, swap(2), false); await look("ben"); edit("ben", 7, swap(3), false); await look("ben") // twice
edit("ben", 8, swap(2), false); await look("ben"); edit("ben", 8, () => unzip(originals[7]).filter(([n]) => n.endsWith(".png")).map(([, b]) => b), false); await look("ben") // and put back
const now = await list("ben"), words = "Changed from the version by Ann's comics"
for (const [n, what] of [[1, "a page"], [2, "a page, and lost its seal"], [4, "one page more"], [5, "another order"], [7, "two pages, one at a time"]])
  T(`${what}: it isn't Ann's any more, and says it was`, now[n].release !== first[n].release && now[n].changed === words, now[n].changed)
T("only the seal was lost: it's still Ann's", now[3].release === first[3].release && now[3].changed === null)
T("another comic with the same name was never Ann's", now[6].release !== first[6].release && now[6].changed === null, now[6].changed)
T("the old page was put back: it's Ann's again", now[8].release === first[8].release && now[8].changed === null)

{ // Titles and notes are your own, and other programs leave things in a comic. None of it is a page.
  const xml = Buffer.from("<ComicInfo><Series>Low Tide</Series><Number>1</Number><Title>My favourite</Title><Notes>Read it twice</Notes></ComicInfo>"), plain = all => all.filter(([n]) => n !== "ComicInfo.xml")
  const kinds = [["new notes", all => [...plain(all), ["ComicInfo.xml", xml]]], ["no notes", plain], ["what a Mac leaves", all => [...all, [".DS_Store", randomBytes(90)], ["__MACOSX/._0001.png", randomBytes(90)]]], ["what Windows leaves", all => [...all, ["Thumbs.db", randomBytes(90)]]], ["another order on the disk", all => all.toReversed()]]
  mkdirSync(`${tmp}/ivy/Low Tide`, { recursive: true }); kinds.forEach((_, i) => writeFileSync(at("ivy", i + 1), originals[i])); await look("ivy")
  kinds.forEach(([, how], i) => beside("ivy", i + 1, how)); await look("ivy"); const w = await list("ivy")
  kinds.forEach(([what], i) => T(`${what}: still Ann's`, w[i + 1].release === first[i + 1].release && w[i + 1].changed === null, w[i + 1].changed)) }

index("ben"); await look("ben"); const again = await list("ben")
T("making the index again changes none of that", N.every(n => again[n].release === now[n].release && again[n].changed === now[n].changed), N.filter(n => again[n].release !== now[n].release || again[n].changed !== now[n].changed).join())

await open("ben"); const ben = await share("ben", "Ben's comics"); await copy("cat", ben); const cats = await list("cat")
T("whoever copies it from Ben hears it too", [1, 2, 4, 5, 7].every(n => cats[n].changed === "Changed from the publisher’s version") && [3, 6, 8, 9].every(n => cats[n].changed === null), N.map(n => cats[n].changed ? n : "").join(""))
T("and the list says whose it was, and which", [1, 2, 4, 5, 7].every(n => { const s = signed("cat", n); return s.by === keyOf(ben) && s.was.from === key && s.was.release === first[n].release && Object.keys(s.was).length === 2 }))
T("what wasn't changed still has Ann's own seal", [3, 8, 9].every(n => signed("cat", n).by === key && signed("cat", n).print === first[n].release))
await open("cat"); const cat = await share("cat", "Cat's comics"); await copy("dan", cat); const dans = await list("dan")
T("so does whoever copies it from them", [1, 2, 4, 5, 7].every(n => dans[n].changed && dans[n].release === cats[n].release))

await copy("cat", ann); const both = await list("cat")
T("with both here, the one nobody changed opens", N.every(n => both[n].release === first[n].release || n === 6), N.filter(n => both[n].release !== first[n].release).join())
T("and the other is beside it, and says so", [1, 2, 4, 5, 7].every(n => both[n].others.length === 1 && both[n].others[0].release === cats[n].release && both[n].others[0].changed === "Changed from the version by Ann's comics"), both[1].others[0]?.changed)
await must("cat", "read", cats[1].release, `${tmp}/cat`, "--page", "2"); T("unless you're reading it", (await list("cat"))[1].release === cats[1].release)

{ // Ben fixes what he changed. It's a fix of his own, and still says where it came from.
  edit("ben", 1, swap(4), false); await look("ben"); const w = (await list("ben"))[1], v = await version("ben", w); await until(async () => { await copy("dan", ben); return (await list("dan"))[1].release === w.release }); const s = (await list("dan"))[1], list1 = JSON.stringify(s)
  T("a fix of a changed one is a fix, and still says it was changed", w.release !== now[1].release && v === 2 && w.changed === words && s.release === w.release && s.revision === 2 && !!s.changed && list1.includes(now[1].release), `version ${v}, ${w.changed}`) }

{ // Eve takes the seals out before Ferry ever sees them, so they look like hers. That has to stay between her and whoever copies from her.
  mkdirSync(`${tmp}/eve/Low Tide`, { recursive: true }); N.forEach((n, i) => { writeFileSync(at("eve", n), originals[i]); edit("eve", n, same, false) })
  const eve = await share("eve", "Eve's comics"), was = await list("ann"); await copy("ann", eve); await look("ann"); const is = await list("ann")
  T("signing your comic again doesn't put another name on it here", N.every(n => is[n].release === was[n].release && is[n].changed === null && is[n].others.length === 0))
  await copy("fay", ann); await copy("fay", eve); const fays = await list("fay"); T("or on a copy of it somebody has", N.every(n => fays[n].release === was[n].release && signed("fay", n).by === key))
  T("and nothing is kept twice", ["ann", "fay"].every(who => readdirSync(`${tmp}/${who}/Low Tide`).length === 9))
  // Nobody can prove who was first, so whoever you had it from first stays.
  await copy("gil", eve); await copy("gil", ann); T("the other way round, the first one stays too", (await must("gil", "check", `${tmp}/gil`)) && N.every(n => signed("gil", n).by === keyOf(eve)) && readdirSync(`${tmp}/gil/Low Tide`).length === 9)
  // Ann goes away before any pages came. Eve has the same ones, so they come from her, and it's still Ann's comic.
  await must("hal", "copy", ann, `${tmp}/hal`, "--keep-free", "0", "--later"); await must("jo", "copy", ann, `${tmp}/jo`, "--keep-free", "0", "--opened"); await stop("ann")
  for (const [who, what] of [["hal", "still coming"], ["jo", "only listed"]]) {
    const did = await copy(who, eve), has = await list(who); T(`${what} from Ann: Eve sends the pages, under Ann's name`, N.every(n => has[n].release === was[n].release && has[n].away === "" && signed(who, n).by === key) && readdirSync(`${tmp}/${who}/Low Tide`).length === 9, `${did.copied} copied`)
  } }

{ // Ann's own files. A fix of hers is only a fix, even after somebody hands her own seal back to her.
  writeFileSync(at("ann", 9), originals[8]); await look("ann"); edit("ann", 9, swap(1)); await look("ann"); const w = (await list("ann"))[9], v = await version("ann", w)
  T("your own comic changed by you is a fix, not a changed copy", w.release !== first[9].release && w.changed === null && v === 2, `version ${v}, ${w.changed}`) }

console.log(bad ? `${bad} failed` : "all good"); process.exit(bad ? 1 : 0)
