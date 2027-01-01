// A page is fixed after people have the chapter, checked from outside: what opens, on which page, what it says, and that only the new page was sent. node ferry/fix.test.mjs
import { fileURLToPath } from "node:url"
import { png, reporter } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-fix-"), up = []
const { check: T, exit } = reporter()
process.on("exit", () => { for (const p of up) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const picture = png(20000)
const chapter = pages => zip(pages.map((b, i) => [`${String(i + 1).padStart(2, "0")}.png`, b])), some = () => Array.from({ length: 12 }, picture)
const says = (who, ...a) => new Promise(ok => { const p = spawn(FERRY, [...a, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", () => { try { ok(JSON.parse(said)) } catch { ok({ wrong: said + wrong }) } }) })
/** The same, for a step that has to work before anything can be checked. */
const must = async (...a) => { const r = await says(...a); if (r.wrong) throw Error(`${a.join(" ")}: ${r.wrong}`); return r }
const share = who => { const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", "0", "--data", `${tmp}/${who}-data`]); up.push(p); return invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`) }
const put = (who, name, pages) => { mkdirSync(`${tmp}/${who}/Low Tide`, { recursive: true }); writeFileSync(`${tmp}/${who}/Low Tide/Low Tide ${name}.cbz`, chapter(pages)) }
const copy = (who, link, ...a) => must(who, "copy", link, `${tmp}/${who}`, ...a, "--keep-free", "0")
/** The chapters somebody has, by their number: what opens, and the editions beside it. */
const list = async who => { const s = (await says(who, "series", `${tmp}/${who}`)).series.find(s => s.title === "Low Tide"); return Object.fromEntries((await says(who, "shelf", `${tmp}/${who}`, "--series", s.id)).works.map(w => [w.number, w])) }
const pages = (who, release) => says(who, "pages", release, `${tmp}/${who}`)
const read = (who, release, page) => must(who, "read", release, `${tmp}/${who}`, "--page", `${page}`), mark = (who, release, page) => must(who, "mark", release, `${tmp}/${who}`, "--page", `${page}`)

const [ann, eve] = ["ann", "eve"], books = Object.fromEntries([1, 2, 3, 4, 5, 6, 7].map(n => [n, some()]))
for (const n in books) put(ann, n, books[n])
let link = await share(ann); await Promise.all([copy("ben", link), copy("cat", link, "--opened")])
const old = await list("ben"), listed = await list("cat")
for (const n of [2, 5, 7]) { for (const page of [3, 9]) await mark("ben", old[n].release, page); await read("ben", old[n].release, 9) }
for (const n of [3, 6]) { await mark("ben", old[n].release, 9); await read("ben", old[n].release, 12) }
// Cat only has the lists. One chapter is whole, and of another only the place is known.
await must("cat", "resume", `${tmp}/cat`, "--id", listed[2].release, "--keep-free", "0"); for (const n of [2, 5]) await read("cat", listed[n].release, 9)

// Ann stops sharing first, as the guide says to. A share that's still going can sign the fix before the note is written.
{ const p = up.pop(); p.kill("SIGKILL"); await new Promise(ok => p.on("exit", ok)) }
for (const n of [1, 2, 3, 4, 5, 6]) { books[n][8] = picture(); put(ann, n < 4 ? n : `${n}v2`, books[n]) }
books[7].splice(1, 0, picture()); put(ann, 7, books[7])
const note = "Fixed a typo on page 9", noted = await must(ann, "look", `${tmp}/ann`, "--note", note)
T("the signed correction note is attached", noted.noted > 0); link = await share(ann)
const sent = await copy("ben", link), now = await list("ben")
T("only the pages that changed are sent", sent.bytes_fetched === 7 * picture().length, `${sent.bytes_fetched} bytes, ${sent.bytes_reused} were here`)
const other = [undefined, "the same name", "the same name", "the same name", "v2", "v2", "v2"]
for (const n of [1, 2, 3, 4, 5, 6]) {
  const was = ["never opened", "halfway", "finished"][(n - 1) % 3], w = now[n], at = await pages("ben", w.release), before = w.others.find(o => o.release === old[n].release), how = `${was}, ${other[n]}`
  T(`${how}: the fixed one opens`, w.release !== old[n].release, `version ${w.revision}`)
  T(`${how}: the old one is beside it, and says so`, w.others.length === 1 && at.newer === null && before?.newer === w.release)
  T(`${how}: on the right page, with your marks`, w.release === old[n].release ? false : was === "never opened" ? w.page === null && !w.done : was === "halfway" ? w.page === 9 && !w.done && `${at.marks}` === "3,9" : w.page === 12 && w.done && `${at.marks}` === "9", `page ${w.page}, done ${w.done}, marks ${at.marks}`)
  T(`${how}: it says what was fixed`, was === "finished" ? `${at.fixed}` === "9" && at.note === note : at.fixed === null, `${JSON.stringify(at.fixed)} ${at.note}`)
}
T("a page put in before yours moves you along", now[7].page === 10 && `${(await pages("ben", now[7].release)).marks}` === "4,10", `page ${now[7].page}`)
{ const all = (await says("ben", "marks", `${tmp}/ben`)).marks, fixed = new Set(Object.values(now).map(w => w.release)); T("each mark is listed once, in the one that opens", all.length === 8 && all.every(m => fixed.has(m.release) && !Object.values(old).some(o => o.release === m.release)), all.length) }
{ await read("ben", now[3].release, 12); T("once you've opened it, it stops saying so", (await pages("ben", now[3].release)).fixed === null) }
{ await read("ben", now[6].release, 9); const at = await pages("ben", now[6].release); T("opening a finished one at the fixed page keeps it finished", at.done && at.page === 9 && at.fixed === null, `page ${at.page}, done ${at.done}`) }
{ const r = await says("ben", "reading", `${tmp}/ben`), w = r.series[0].now; T("carrying on goes to a fixed one", Object.values(now).some(n => n.release === w.release) && !Object.values(old).some(o => o.release === w.release), w.title) }

{ // Somebody else's version of the same chapter is another edition, whatever it's called.
  const theirs = [...books[2]]; theirs[8] = picture(); put(eve, "2v9", theirs); await copy("ben", await share(eve)); const w = (await list("ben"))[2]
  T("a stranger's version doesn't take its place", w.release === now[2].release && w.release !== old[2].release && w.others.length === 2 && w.page === 9, `${w.others.length} others`) }
{ const r = await says("ben", "remove", old[2].release, `${tmp}/ben`, "--everywhere"), w = (await list("ben"))[2]; T("one button removes the old one, and nothing else", !r.wrong && w.release === now[2].release && w.release !== old[2].release && !w.others.some(o => o.release === old[2].release) && w.page === 9, r.wrong ?? "") }

{ await copy("cat", link, "--opened"); const all = await list("cat"), whole = all[2], asleep = all[5]
  T("a whole chapter still opens while its fix is only listed, and says so", whole.release === listed[2].release && whole.away === "" && whole.newer === now[2].release && whole.page === 9, `newer ${whole.newer?.slice(0, 8)}`)
  T("one that was only listed becomes the fixed one, on your page", asleep.release === now[5].release && asleep.release !== old[5].release && asleep.page === 9, `page ${asleep.page}`)
  await must("cat", "resume", `${tmp}/cat`, "--id", now[2].release, "--keep-free", "0"); const w = (await list("cat"))[2]; T("and when it's here, it opens there", w.release === now[2].release && w.release !== old[2].release && w.page === 9 && w.away === "", `page ${w.page}`) }
{ const index = readdirSync(`${tmp}/ann-data`).filter(f => /^[0-9a-f]+-/.test(f)), was = await list(ann); for (const p of up.splice(0)) { p.kill("SIGKILL"); await new Promise(ok => p.on("exit", ok)) }
  for (const f of index) rmSync(`${tmp}/ann-data/${f}`); await says(ann, "look", `${tmp}/ann`); const is = await list(ann), all = l => Object.values(l).map(w => w.release).join()
  T("making the index again publishes nothing new", all(is) === all(was)) }
exit()
