// Moving house, checked from outside: a shelf goes into one file, comes out on a computer that has never seen it, and nothing is lost or changed. node ferry/pack.test.mjs
import { fileURLToPath } from "node:url"
import { spawnSync } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, truncateSync, utimesSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { onefile, zip } from "../prototype/onefile.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-pack-"), at = n => `${tmp}/${n}`
let bad = 0
process.on("exit", () => rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }))
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const ferry = (who, name, ...a) => { const r = spawnSync(FERRY, [name, ...a, at(who), "--json", "--data", at(who + "-data")], { encoding: "utf8" }); let is = {}; try { is = JSON.parse(r.stdout) } catch {} return { code: r.status, is, said: r.stdout + r.stderr } }
const files = who => readdirSync(at(who), { recursive: true, withFileTypes: true }).filter(e => e.isFile() && !e.name.startsWith(".")).map(e => `${e.parentPath}/${e.name}`.slice(at(who).length + 1)).sort()
const sha = b => createHash("sha256").update(b).digest("hex"), prints = who => files(who).map(f => `${f} ${sha(readFileSync(`${at(who)}/${f}`))}`).join("\n")
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)]), photo = readFileSync(new URL("./page.jpg", import.meta.url))
const book = (...pages) => zip(pages.map((p, n) => [`${n + 1}.${p[0] === 0xff ? "jpg" : "png"}`, p]))

mkdirSync(`${at("old")}/夜の庭`, { recursive: true }); mkdirSync(`${at("old")}/Loose/Chapter 1`, { recursive: true })
for (const n of [1, 2, 3]) writeFileSync(`${at("old")}/夜の庭/Chapter ${n}.cbz`, book(photo, picture(), Buffer.concat([photo, randomBytes(n)]), photo.subarray(0, 30000)))
for (const n of [1, 2]) writeFileSync(`${at("old")}/Loose/Chapter 1/${n}.png`, picture())
writeFileSync(`${at("old")}/broken.cbz`, randomBytes(3000)); writeFileSync(`${at("old")}/empty.jpg`, ""); writeFileSync(`${at("old")}/later.pdf`, Buffer.concat([Buffer.from("%PDF-1.7\nstream\n"), photo, Buffer.from("\nendstream\n"), photo, randomBytes(400)])); writeFileSync(`${at("old")}/diary.txt`, "private"); writeFileSync(`${at("old")}/.hidden.cbz`, "x")
const old = new Date(Date.now() - 1e7); for (const f of files("old")) utimesSync(`${at("old")}/${f}`, old, old)
ferry("old", "look"); const night = who => ferry(who, "series").is.series.find(s => s.title === "夜の庭"), of = who => ferry(who, "shelf", "--series", night(who).id).is.works
const [one, two] = of("old"); ferry("old", "read", one.release); ferry("old", "read", two.release, "--page", "3"); ferry("old", "mark", two.release, "--page", "2"); ferry("old", "turn", night("old").id, "rtl"); ferry("old", "restyle", "--shelf", "list"); ferry("old", "limit", "--gigabytes", "7"); ferry("old", "allow", "https://reader.example")
const before = prints("old"), kept = before.split("\n").filter(l => !l.startsWith("diary")).join("\n")

writeFileSync(at("list.xml"), "<myanimelist><manga><manga_mangadb_id>12</manga_mangadb_id><manga_title>Only remembered</manga_title><my_read_chapters>3</my_read_chapters></manga></myanimelist>")
ferry("old", "import", "--file", at("list.xml"))
const plain = ferry("old", "pack", at("shelf.ferry")), small = ferry("old", "pack", at("small.ferry"), "--small"), raw = readFileSync(at("shelf.ferry"))
T("a shelf goes into one file, and the folder isn't touched", plain.code === 0 && small.code === 0 && plain.is.files === 8 && prints("old") === before, plain.said.trim())
T("it counts remembered works that need a separate export", plain.is.rememberedOutsidePack === 1, plain.said.trim())
T("it says what it couldn't take", plain.is.other === 1)
T("--small is smaller", statSync(at("small.ferry")).size < statSync(at("shelf.ferry")).size * .95, `${statSync(at("shelf.ferry")).size} to ${statSync(at("small.ferry")).size}`)
{ mkdirSync(at("scans")); copyFileSync(`${at("old")}/later.pdf`, `${at("scans")}/later.pdf`); ferry("scans", "pack", at("scans.ferry"), "--small"); ferry("scanned", "unpack", at("scans.ferry")); const [was, now] = [`${at("scans")}/later.pdf`, at("scans.ferry")].map(f => statSync(f).size); T("pages inside a PDF get smaller too, and come back the same", now < was * .9 && prints("scanned") === prints("scans"), `${was} to ${now}`) }
T("only you can open it, and nothing secret is in it", (statSync(at("shelf.ferry")).mode & 0o777) === 0o600 && !["key", "spare", "device"].some(f => { const at_ = `${at("old-data")}/${f}`; if (!existsSync(at_)) return false; const b = readFileSync(at_), part = b.subarray(0, 32); return raw.includes(part) || raw.includes(part.toString("hex")) }) && !raw.includes("reader.example") && !raw.includes("diary"))
{ mkdirSync(at("unzipped")); const r = spawnSync("unzip", ["-q", at("shelf.ferry"), "-d", at("unzipped")]); if (r.error?.code === "ENOENT") console.log("skip unzip is unavailable"); else T("any unzip tool opens it", !r.error && r.status === 0 && sha(readFileSync(`${at("unzipped")}/comics/broken.cbz`)) === sha(readFileSync(`${at("old")}/broken.cbz`)), r.error?.message) }

for (const [who, from] of [["new", "shelf.ferry"], ["tiny", "small.ferry"]]) {
  const r = ferry(who, "unpack", at(from)), [a, b] = of(who), p = ferry(who, "pages", b.release).is
  T(`${from} opens on a computer that has never seen it, with every byte the same`, r.code === 0 && r.is.files === 8 && prints(who) === kept, r.said.trim())
  T("what you read, marked and chose came along", ferry(who, "about", night(who).id).is.read === 1 && p.page === 3 && p.way === "rtl" && ferry(who, "marks").is.marks.map(m => m.page).join() === "2" && ferry(who, "theme").is.layout.shelf === "list" && ferry(who, "limit").is.limit === 7e9)
  T("but nobody is let in who wasn't", ferry(who, "sites").is.sites.length === 0 && ferry(who, "sync").is.devices.length === 0)
}
{ const r = ferry("new", "unpack", at("shelf.ferry")); T("unpacking it again adds nothing", r.is.files === 0 && r.is.had === 8 && r.is.heard === 0 && prints("new") === kept) }

// Somebody who already has a shelf: theirs wins, and everything is kept.
{ const mine = book(picture()), c1 = "夜の庭/Chapter 1.cbz"; mkdirSync(`${at("both")}/夜の庭`, { recursive: true }); writeFileSync(`${at("both")}/${c1}`, mine); ferry("both", "limit", "--gigabytes", "3"); ferry("both", "restyle", "--covers", "large")
  for (const _ of [1, 2]) ferry("both", "unpack", at("shelf.ferry")); const now = files("both"), get = f => sha(readFileSync(`${at("both")}/${f}`))
  T("a different file with the same name stays, and the other goes beside it once", get(c1) === sha(mine) && get("夜の庭/Chapter 1 (2).cbz") === sha(readFileSync(`${at("old")}/${c1}`)) && now.length === 9, now.join(", "))
  T("and what you chose there stays chosen", ferry("both", "limit").is.limit === 3e9 && ferry("both", "theme").is.layout.covers === "large" && ferry("both", "theme").is.layout.shelf === "grid") }

// Things that go wrong.
T("it never writes over a file", ferry("old", "pack", at("shelf.ferry")).code === 2 && sha(readFileSync(at("shelf.ferry"))) === sha(raw)); T("or packs itself", ferry("old", "pack", `${at("old")}/夜の庭/x.ferry`).code === 2)
{ const r = ferry("full", "unpack", at("shelf.ferry"), "--keep-free", "9999999"); T("with no room it says so and adds nothing", r.code === 2 && /Nothing was changed/.test(r.said) && !files("full").length); T("the same for packing", ferry("old", "pack", at("never.ferry"), "--keep-free", "9999999").code === 2 && !readdirSync(tmp).some(f => f.startsWith("never"))) }
{ copyFileSync(at("shelf.ferry"), at("cut.ferry")); truncateSync(at("cut.ferry"), raw.length - 5000); const r = ferry("cut", "unpack", at("cut.ferry")); T("half a pack is refused before anything is written", r.code === 2 && /only part of it/.test(r.said) && !existsSync(at("cut"))) }
for (const name of ["shelf", "small"]) { const b = readFileSync(at(`${name}.ferry`)), key = Buffer.from("Chapter 2.cbz"), spot = b.indexOf(key) + 20000; b[spot] ^= 1; writeFileSync(at(`hurt-${name}.ferry`), b); const r = ferry(`hurt-${name}`, "unpack", at(`hurt-${name}.ferry`)); T(`one wrong bit in ${name}.ferry costs one file, and it says which`, r.code === 1 && r.is.files === 7 && r.is.trouble.length === 1 && r.is.trouble[0].includes("Chapter 2.cbz") && files(`hurt-${name}`).length === 7, r.is.trouble?.join()) }
{ const file = "x", made = (path, more = {}, name = `comics/${path}`) => { writeFileSync(at("evil.ferry"), onefile([[name, Buffer.from(file)], ["ferry.json", Buffer.from(JSON.stringify({ ferry: 1, files: [[path, sha(file), 1, false]], yours: [], chose: [], look: null, ...more }))]])); return ferry("evil", "unpack", at("evil.ferry")) }
  const nasty = ["../out.cbz", "/tmp/ferry-out.cbz", "a/../../out.cbz", ".ferry/out.cbz", "run.command", "a\\..\\out.cbz"].map(p => made(p)); T("a pack can't write outside the folder, or add anything but comics", nasty.every(r => r.code === 2 && /Nothing was unpacked/.test(r.said)) && !existsSync(at("evil")) && !existsSync(at("out.cbz")))
  T("a list that doesn't match what's inside is refused", made("a.cbz", {}, "comics/b.cbz").code === 2 && made("a.cbz", { files: [] }).code === 2 && made("a.cbz", { ferry: 2 }).said.includes("newer Ferry"))
  T("a kind of squeezing we don't know yet asks for a newer Ferry, and the first test version's packs still open", made("a.cbz", { files: [["a.cbz", sha(file), 1, "better"]] }).said.includes("newer Ferry") && made("first.cbz").is.files === 1 && made("now.cbz", { files: [["now.cbz", sha(file), 1, ""]] }).is.files === 1)
  const id = "a".repeat(32), hexed = Buffer.from(id).toString("hex"); const r = made("a.cbz", { yours: [[hexed, "name", 0, "Mallory", 9e15], [hexed, "ferry", 0, "http://evil.example:1/#x", 9e15], ["00".repeat(32), "gone", 0, "x", 9e15]], chose: [["sites", "https://evil.example"], ["number", "99999999999"]] })
  T("and it can't add a device, let a website in or remove anything", r.is.heard === 0 && ferry("evil", "sites").is.sites.length === 0 && ferry("evil", "sync").is.devices.length === 0 && ferry("evil", "removed").said.includes("[]"), r.said.trim())
  mkdirSync(at("elsewhere")); mkdirSync(at("led")); symlinkSync(at("elsewhere"), `${at("led")}/a`); made("a/b.cbz"); const led = ferry("led", "unpack", at("evil.ferry")); T("a link in the folder doesn't lead it away", led.code === 1 && !readdirSync(at("elsewhere")).length) }
T("nothing half-finished is left anywhere", !readdirSync(tmp, { recursive: true }).some(f => /\.part$/.test(f)))
console.log(bad ? `${bad} FAILED` : "all good"); process.exit(bad ? 1 : 0)
