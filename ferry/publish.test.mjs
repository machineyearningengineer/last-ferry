// Publishing a comic of your own, checked from outside: one person makes the folder, an ordinary web host keeps it under a
// path, and somebody else reads it from the link. node ferry/publish.test.mjs
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { spawn } from "node:child_process"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-publish-"), { check: T, exit } = reporter()
process.on("exit", () => process.env.KEEP || rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }))
const ferry = command(FERRY, tmp, true), picture = png(20000), PAGES = 3
const pages = () => Array.from({ length: PAGES }, (_, n) => [`${n + 1}.png`, picture()])
const put = (who, series, n, book = zip(pages())) => { mkdirSync(`${tmp}/${who}/${series}`, { recursive: true }); writeFileSync(`${tmp}/${who}/${series}/Chapter ${n}.cbz`, book) }
const series = async (who, title) => (await ferry(who, "series")).is.series.find(s => s.title === title)
const books = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz"))
/** Looks, and then publishes exactly what it showed. */
const publish = async (who, title, ...more) => {
  const { id } = await series(who, title), seen = await ferry(who, "publish", id, ...more)
  return seen.is.check ? ferry(who, "publish", id, ...more, "--check", seen.is.check) : seen
}

const add = async (...all) => { put(...all); await ferry(all[0], "look") }

// The host is as plain as they come: files under a path, their length, and nothing of Ferry's.
const host = createServer((q, s) => {
  const at = `${tmp}/site${decodeURIComponent(q.url.split("?")[0])}`
  if (!existsSync(at) || !statSync(at).isFile()) return s.writeHead(404, { "content-length": 0 }).end()
  const body = readFileSync(at); s.writeHead(200, { "content-length": body.length, "content-type": "application/octet-stream" }).end(q.method === "HEAD" ? undefined : body)
})
await new Promise(ok => host.listen(0, "127.0.0.1", ok)); host.unref()
const address = `http://127.0.0.1:${host.address().port}/comics/ann/`, site = `${tmp}/site/comics/ann`
const upload = from => { mkdirSync(site, { recursive: true }); cpSync(from, site, { recursive: true }) }

for (const who of ["ann", "ben", "twin", "site", "out"]) mkdirSync(`${tmp}/${who}`)
put("ann", "Low Tide", 1); put("ann", "Low Tide", 2); put("ann", "Paper Fox", 1); await add("ann", "Secret Draft", 1)
const low = (await series("ann", "Low Tide")).id, out = `${tmp}/out`

// Looking first
const seen = await ferry("ann", "publish", low, "--to", out)
T("looking shows the chapters and what's missing, and writes nothing", seen.is.chapters?.length === 2 && seen.is.chapters.every(c => c.state === "new") && seen.is.name === null && readdirSync(out).length === 0, seen.said)
T("it can't be published without a name", (await ferry("ann", "publish", low, "--to", out, "--check", seen.is.check)).said.includes("Choose the name"))
const me = await ferry("ann", "profile", "--name", "Ann Lee", "--about", "Comics about  the\nsea", "--links", "https://example.org/ann")
T("a name, a line and a link", me.is.name === "Ann Lee" && me.is.about === "Comics about the sea" && me.is.links.length === 1 && me.is.spare && me.is.kept.endsWith("/key"), me.said)
T("a link has to be HTTPS", (await ferry("ann", "profile", "--links", "javascript:alert(1)")).code !== 0 && (await ferry("ann", "profile")).is.links.length === 1)
T("what you looked at before isn't what you'd publish now", (await ferry("ann", "publish", low, "--to", out, "--check", seen.is.check)).said.includes("Something changed"))
T("not inside your own library", (await publish("ann", "Low Tide", "--to", `${tmp}/ann`)).said.includes("outside your library"))

// Publishing
const first = await publish("ann", "Low Tide", "--to", out, "--lang", "en", "--people", "Ann Lee, Bo Park")
T("it's published", first.code === 0 && first.is.added === 2 && first.is.link === null, first.said)
const everything = () => readdirSync(out, { recursive: true }).filter(f => statSync(`${out}/${f}`).isFile()).map(f => readFileSync(`${out}/${f}`, "latin1")).join("\n")
T("nothing else on the shelf is in it", !/Paper Fox|Secret Draft|ann-data/.test(everything()) && everything().includes("Low Tide"))
T("any host can read the files", readdirSync(out, { recursive: true }).every(f => (statSync(`${out}/${f}`).mode & 0o044) === 0o044))
upload(out)
const at = await ferry("ann", "profile", "--at", address, "--try"), link = at.is.link
T("its address makes a link, and it's been tried", link?.startsWith(address.slice(0, -1)) && at.is.tried === "", at.said)

// A host can have the notice and not the rest, as when names that begin with _ are left out
const prints = readdirSync(`${site}/f`), readable = async () => (await ferry("ann", "profile", "--try")).is.tried
const missed = async f => { const at = `${site}/f/${f}`, was = readFileSync(at); rmSync(at); const said = await readable(); writeFileSync(at, was); return said }
const without = []; for (const f of prints) if (await missed(f)) without.push(f)
T("it isn't readable with the list, a chapter or a page missing", without.length === 3 && await readable() === "", without.length)
T("GitHub Pages is told to keep every name", existsSync(`${out}/.nojekyll`))

// Reading
const copied = await ferry("ben", "copy", link)
T("somebody reads it from the link", copied.code === 0 && books("ben").length === 2, copied.said)
const theirs = await series("ben", "Low Tide"), who = (await ferry("ben", "publisher", "--series", theirs.id)).is
T("they see who made it, and the profile", who.name === "Ann Lee" && who.about === "Comics about the sea" && who.links[0] === "https://example.org/ann" && who.key === me.is.key && !who.yours && who.short === me.is.short, JSON.stringify(who))
const work = (await ferry("ben", "about", theirs.id)).is, read = (await ferry("ben", "pages", (await ferry("ben", "shelf", "--series", theirs.id)).is.works[0].release)).is
T("what was said about it is signed with it", read.lang === "en" && JSON.stringify(work).includes("Bo Park"), JSON.stringify(work).slice(0, 400))
T("it isn't theirs to publish", (await publish("ben", "Low Tide", "--to", `${tmp}/out`)).said.includes("It was published by “Ann Lee”"))

// The next chapter, and another series
await add("ann", "Low Tide", 3)
const next = await publish("ann", "Low Tide")
T("a later chapter needs nothing but a look and a yes", next.code === 0 && next.is.added === 1 && next.is.chapters === 3 && next.is.link === link, next.said)
await ferry("ann", "publish", low).then(r => T("then there's nothing new", r.is.ready === 0 && !r.is.first))
const fox = await publish("ann", "Paper Fox", "--title", "The Paper Fox"); upload(out)
T("another series goes in the same folder", fox.code === 0 && fox.is.chapters === 4, fox.said)
await ferry("ben", "copy", link, "--opened")
const more = (await ferry("ben", "publisher", "--key", who.key)).is
T("a reader sees everything from the same publisher", [...more.here, ...more.more].map(s => s.title).sort().join() === "Low Tide,The Paper Fox" && more.here.length === 2, JSON.stringify(more))

// A profile changes
const said = await ferry("ann", "profile", "--about", "Now about trains"); upload(out); await ferry("ben", "copy", link, "--opened")
T("a new profile is signed into the folder and reaches readers", said.is.signed && (await ferry("ben", "publisher", "--key", who.key)).is.about === "Now about trains", said.said)

// Somebody else with her name
await add("twin", "Other Sea", 1); await ferry("twin", "profile", "--name", "Ann  Lee"); mkdirSync(`${tmp}/twin-out`)
await publish("twin", "Other Sea", "--to", `${tmp}/twin-out`); cpSync(`${tmp}/twin-out`, `${tmp}/site/twin`, { recursive: true })
const twin = (await ferry("twin", "profile", "--at", address.replace("comics/ann/", "twin"))).is
await ferry("ben", "copy", twin.link)
const both = (await ferry("ben", "publisher", "--key", who.key)).is
T("two with one name are told apart by their keys", both.alike.length === 1 && both.alike[0].short === twin.short && twin.short !== both.short, JSON.stringify(both.alike))

// A folder that isn't hers
const other = await publish("twin", "Other Sea", "--to", out)
T("somebody else's folder is never written over", other.code === 0 && other.is.to !== readdirSync(out) && other.is.to.startsWith(out + "/") || other.is.to?.includes("/out/"), other.said)
rmSync(`${out}/Ann Lee`, { recursive: true, force: true })

// Her own pages from her own release, private ones, and another computer with the same key
const draft = (await series("ann", "Secret Draft")).id; await ferry("ann", "private", draft)
T("a private comic isn't shared by accident", (await publish("ann", "Secret Draft")).said.includes("private"))
await ferry("ann", "spare", `${tmp}/code`)
mkdirSync(`${tmp}/new`); const back = await ferry("new", "restore", `${tmp}/code`)
await add("new", "Night Boat", 1); await ferry("new", "profile", "--name", "Ann Lee")
const boat = await publish("new", "Night Boat", "--to", out)
T("with her key back, a new computer carries on in the same folder", back.code === 0 && boat.code === 0 && boat.is.chapters === 5 && (await ferry("new", "profile")).is.about === "Now about trains", back.said + boat.said)
upload(out); const kept = await ferry("ben", "copy", link, "--opened")
T("and readers follow it", kept.code === 0 && [...(await ferry("ben", "publisher", "--key", who.key)).is.more].some(s => s.title === "Night Boat") || (await series("ben", "Night Boat")) !== undefined, kept.said)

// Two computers publish to one folder at the same moment
await add("ann", "Low Tide", 4); await add("new", "Night Boat", 2)
const ask = async (who, title) => { const { id } = await series(who, title), seen = (await ferry(who, "publish", id, "--to", out)).is; return () => ferry(who, "publish", id, "--to", out, "--check", seen.check) }
const both2 = await Promise.all([await ask("ann", "Low Tide"), await ask("new", "Night Boat")].map(go => go()))
const now = (await ferry("ann", "publish", low, "--to", out)).is, boats = (await ferry("new", "publish", (await series("new", "Night Boat")).id, "--to", out)).is
T("two that publish at once both get in, and neither loses the other’s", both2.every(r => r.code === 0) && [now, boats].every(s => s.chapters.every(c => c.state === "published")), both2.map(r => r.said).join("\n"))

// Pulled out partway, with a chapter on that's left out the next time
mkdirSync(`${tmp}/sly`); mkdirSync(`${tmp}/sly-out`); await add("sly", "Low Tide", 1); await add("sly", "Low Tide", "Hidden"); await ferry("sly", "profile", "--name", "Sly")
const sly = (await series("sly", "Low Tide")).id, to = ["--to", `${tmp}/sly-out`], kills = { before: 0, after: 0 }
const leaks = () => readdirSync(`${tmp}/sly-out`, { recursive: true }).filter(f => statSync(`${tmp}/sly-out/${f}`).isFile()).some(f => readFileSync(`${tmp}/sly-out/${f}`, "latin1").includes("Hidden"))
let leaked = 0, whole = 0
// The first runs to its end, to know how long it takes. The rest are spread over that.
for (let n = 0; n < 17; n++) {
  rmSync(`${tmp}/sly-out`, { recursive: true }); mkdirSync(`${tmp}/sly-out`); rmSync(`${tmp}/sly-data/published.json`, { force: true })
  const seen = (await ferry("sly", "publish", sly, ...to, "--leave", "")).is
  const one = spawn(FERRY, ["publish", sly, ...to, "--leave", "", "--check", seen.check, `${tmp}/sly`, "--json", "--data", `${tmp}/sly-data`], { stdio: "ignore" })
  const over = new Promise(ok => one.on("exit", ok)), from = Date.now()
  if (n) { await new Promise(ok => setTimeout(ok, whole * n / 14)); one.kill("SIGKILL") }
  await over; whole ||= Date.now() - from
  const row = (await ferry("sly", "publish", sly, ...to)).is.chapters.find(c => c.title.includes("Hidden"))
  if (row.state === "published") { kills.after++; continue }
  kills.before++; await publish("sly", "Low Tide", ...to, "--leave", row.line); leaked += leaks()
}
T("killed at any moment, a chapter that’s then left out isn’t in the folder", leaked === 0 && kills.before > 0 && kills.after > 0, JSON.stringify({ leaked, ...kills }))

// A broken or lying host
writeFileSync(`${site}/by/${readdirSync(`${site}/by`).find(f => f.includes(who.key)) ?? who.key}`, "not it")
T("a host that changes the notice is refused", (await ferry("ben", "copy", link)).code !== 0)
exit()
