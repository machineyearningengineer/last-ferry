// The same library on every device, checked from outside: a whole shelf is listed, and only what you open is fetched. node ferry/shelves.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited, near } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-shelves-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])

const ferry = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("exit", code => { let is = {}; try { is = JSON.parse(said) } catch {} ok({ code, is, said: said + wrong }) })
})
const share = who => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", "0", "--data", `${tmp}/${who}-data`]); let said = ""; stops.push(() => p.kill("SIGKILL"))
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
const PAGES = 4, names = ["Low Tide", "Night Garden"], numbers = [1, 2, 3, 10]
const book = () => zip(Array.from({ length: PAGES }, (_, n) => [`${n + 1}.png`, picture()]))
for (const name of names) { mkdirSync(`${tmp}/desk/${name}`, { recursive: true }); for (const n of numbers) writeFileSync(`${tmp}/desk/${name}/Chapter ${n}.cbz`, book()) }
const about = maker => `<ComicInfo><Title>The Lamplighter</Title><Number>1</Number><Volume>2</Volume><Writer>Ann Lee</Writer><Translator>${maker}</Translator><LanguageISO>pt</LanguageISO><Manga>YesAndRightToLeft</Manga><Tags>Quiet</Tags><Notes>my own note</Notes></ComicInfo>`
const told = (maker, pages) => zip([...pages, ["ComicInfo.xml", Buffer.from(about(maker))]]), first = Array.from({ length: PAGES }, (_, n) => [`${n + 1}.png`, picture()])
writeFileSync(`${tmp}/desk/Night Garden/Chapter 1.cbz`, told("Moth", first))
for (const who of ["tablet", "guest"]) mkdirSync(`${tmp}/${who}`)
const link = await share("desk"), files = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz")).sort()
const series = async (who, n) => (await ferry(who, "series")).is.series.find(s => s.title === names[n]), chapters = async (who, n) => (await ferry(who, "shelf", "--series", (await series(who, n)).id)).is.works
const missing = async (who, w) => (await ferry(who, "pages", w.release)).is.missing.length

{ await ferry("tablet", "join", (await ferry("desk", "pair")).is.link); const plain = await ferry("tablet", "sync"); T("only what you did is swapped, unless you ask for more", plain.code === 0 && (await ferry("tablet", "series")).is.series.length === 0)
  const r = await ferry("tablet", "sync", "--shelves"), all = (await ferry("tablet", "series")).is.series; T("then their whole shelf is on yours", r.is.devices[0].listed === 8 && all.length === 2 && all.every(s => s.chapters === 4), all.map(s => `${s.title} ${s.chapters}`).join(", "))
  T("with none of the files", files("tablet").length === 0 && (await ferry("tablet", "state")).is.works === 0)
  const works = await chapters("tablet", 1); T("in the right order, and nothing has to arrive to know that", works.map(w => w.label).join() === "Chapter 1,Chapter 2,Chapter 3,Chapter 10" && works.every(w => w.away && w.pages === PAGES))
  T("each series has its cover, and no other page", await missing("tablet", works[0]) === PAGES - 1 && await missing("tablet", works[1]) === PAGES); T("you can search it", (await ferry("tablet", "find", "night")).is.series[0].title === "Night Garden") }
const knows = async (who, maker) => { const w = (await chapters(who, 1))[0], p = (await ferry(who, "pages", w.release)).is, tags = (await ferry(who, "find", "Ann Lee")).is.series; return w.maker === maker && w.lang === "pt" && w.name === "The Lamplighter" && p.way === "rtl" && tags.length === 1 }
T("it knows who made it, its language and which way it reads", await knows("tablet", "Moth"), JSON.stringify((await chapters("tablet", 1))[0]))
{ await new Promise(ok => setTimeout(ok, 1100)); writeFileSync(`${tmp}/desk/Night Garden/Chapter 1.cbz`, told("Owl", first)); await ferry("desk", "look"); await ferry("tablet", "sync", "--shelves"); T("putting that right at home puts it right everywhere", await knows("tablet", "Owl") && (await chapters("tablet", 1)).length === 4)
  T("nothing private in the file is signed", !(await fetch(`${near(link)}/f/${(await chapters("desk", 1))[0].release}`).then(r => r.text())).includes("my own note")) }
{ const again = await ferry("tablet", "sync", "--shelves"); T("asking again lists nothing twice", again.is.devices[0].listed === 0 && (await chapters("tablet", 1)).length === 4) }

const [one, two, three] = await chapters("tablet", 1)
{ await ferry("tablet", "read", one.release, "--page", "3"); await ferry("tablet", "mark", two.release, "--page", "2"); const r = await ferry("tablet", "resume", "--id", one.release, "--ahead", "1")
  T("opening one fetches it and the next one, and nothing else", r.code === 0 && files("tablet").join() === "Night Garden/Chapter 1.cbz,Night Garden/Chapter 2.cbz", files("tablet").join())
  const now = await chapters("tablet", 1); T("and it still knows them once it's here", await knows("tablet", "Owl")); T("it's the same chapter it was on the list", now[0].release === one.release && !now[0].away && !now[1].away && now[2].away); T("and your place and your bookmark waited for it", now[0].page === 3 && (await ferry("tablet", "marks")).is.marks[0]?.release === two.release) }
{ const other = await share("tablet"); await ferry("guest", "copy", other); T("somebody who copies the tablet's shelf gets what's really there", files("guest").length === 2, files("guest").join()); T("and knows who made it, from a copy of a copy", await knows("guest", "Owl")) }
{ for (const f of readdirSync(`${tmp}/tablet-data`).filter(f => /^[0-9a-f]{16}-/.test(f))) rmSync(`${tmp}/tablet-data/${f}`); await ferry("tablet", "look"); const now = await chapters("tablet", 1); T("throwing the index away loses none of it", now.length === 4 && now.filter(w => w.away).length === 2 && now[0].page === 3 && now[2].release === three.release) }
{ mkdirSync(`${tmp}/tablet/My scans`); cpSync(`${tmp}/desk/Low Tide/Chapter 1.cbz`, `${tmp}/tablet/My scans/One.cbz`); await ferry("tablet", "look"); const low = await chapters("tablet", 0); T("adding the same pages yourself takes that one off the list", low.length === 3, low.map(w => w.label).join()); await ferry("desk", "read", (await chapters("desk", 0))[1].release); await ferry("tablet", "sync", "--shelves"); T("and it doesn't come back", (await chapters("tablet", 0)).length === 3) }
{ rmSync(`${tmp}/desk/Night Garden/Chapter 10.cbz`); writeFileSync(`${tmp}/desk/Night Garden/Chapter 11.cbz`, book()); rmSync(`${tmp}/desk/Night Garden/Chapter 1.cbz`); await ferry("desk", "look"); await ferry("tablet", "sync", "--shelves"); const now = await chapters("tablet", 1)
  T("what's added there is added here, and what's gone there goes, unless you have it", now.map(w => w.label).join() === "Chapter 1,Chapter 2,Chapter 3,Chapter 11" && existsSync(`${tmp}/tablet/Night Garden/Chapter 1.cbz`), now.map(w => w.label).join()) }
{ const id = (await series("tablet", 1)).id; await ferry("tablet", "resume", "--id", id); T("a whole series can be kept", (await chapters("tablet", 1)).every(w => !w.away) && (await chapters("tablet", 0)).every(w => w.away)); const r = await ferry("tablet", "copy", link); T("and so can all of it", r.code === 0 && (await chapters("tablet", 0)).every(w => !w.away) && !existsSync(`${tmp}/tablet/.ferry-coming`), `${r.is.copied} copied`) }

process.exit(bad ? 1 : 0)
