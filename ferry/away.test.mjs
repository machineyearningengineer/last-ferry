// A drive or a network share that isn't there, checked from outside: nothing is taken off the shelf, sharing carries on, and when it's back there's nothing to repair. node ferry/away.test.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"
import { randomBytes } from "node:crypto"
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { zip } from "../prototype/onefile.mjs"
import { own as page } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-away-"), up = []
let bad = 0
process.on("exit", () => { for (const p of up) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const nap = ms => new Promise(ok => setTimeout(ok, ms))
const until = async (ok, ms = 25000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(150)) try { if (await ok()) return true } catch {} return false }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20000)])
const chapter = () => zip(Array.from({ length: 3 }, (_, i) => [`${i + 1}.png`, picture()]))
const run = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", code => { let is = {}; try { is = JSON.parse(said) } catch {} ok({ code, is, said: said + wrong }) })
})
// Whatever it says, and its own page if it got that far.
const share = (who, program = FERRY) => new Promise(ok => {
  const p = spawn(program, ["share", `${tmp}/${who}`, "--port", "0", "--data", `${tmp}/${who}-data`]), it = { p, said: "", moaned: "" }; up.push(p)
  p.stdout.on("data", d => { it.said += d; it.door ??= page(it.said); if (it.door) ok(it) }); p.stderr.on("data", d => it.moaned += d); p.on("exit", () => ok(it))
})
const asked = async (it, path) => { try { const r = await fetch(`${it.door}/${path}`); return r.ok ? await r.json() : null } catch { return null } }
const has = async (it, release) => { try { const r = await fetch(`${it.door}/have/${release}`); return r.ok && Buffer.from(await r.arrayBuffer()).some(Boolean) } catch { return null } }
// Read from the index itself, because asking Ferry to look would be cheating.
const index = who => { const at = `${tmp}/${who}-data`; return `${at}/${readdirSync(at).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}` }
const own = (who, name) => { const db = new DatabaseSync(index(who), { readOnly: true }); try { return db.prepare("select value from own where name = ?").get(name)?.value } finally { db.close() } }
const told = who => JSON.parse(JSON.parse(own(who, "library")).body).items
const titles = who => told(who).map(i => i.title).sort().join(), releases = who => told(who).map(i => i.release).sort().join()
const home = async (who, ...names) => { mkdirSync(`${tmp}/${who}`); for (const n of names) writeFileSync(`${tmp}/${who}/${n}.cbz`, chapter()); return run(who, "look") }
// Some computers leave an empty folder where the drive was, some leave nothing, and a share can stop answering.
const ways = {
  empty: [who => { renameSync(`${tmp}/${who}`, `${tmp}/${who}-away`); mkdirSync(`${tmp}/${who}`); writeFileSync(`${tmp}/${who}/.DS_Store`, "") }, who => { rmSync(`${tmp}/${who}`, { recursive: true }); renameSync(`${tmp}/${who}-away`, `${tmp}/${who}`) }],
  gone: [who => renameSync(`${tmp}/${who}`, `${tmp}/${who}-away`), who => renameSync(`${tmp}/${who}-away`, `${tmp}/${who}`)],
  unreadable: [who => chmodSync(`${tmp}/${who}`, 0), who => chmodSync(`${tmp}/${who}`, 0o755)],
}

// A failed share must exit on its own, before it announces a port or signs a new list.
for (const width of [3, 40]) {
  const who = "wide-" + width, root = tmp + "/" + who, child = root + "/Series 0"
  const add = n => { const dir = root + "/Series " + n; mkdirSync(dir, { recursive: true }); writeFileSync(dir + "/One.cbz", chapter()) }
  const refuse = reason => {
    const r = spawnSync(FERRY, ["share", root, "--json", "--port", "0", "--data", root + "-data"], { encoding: "utf8", timeout: 10000 })
    return r.status === 2 && reason.test(r.stdout + r.stderr) && !own(who, "port")
  }
  const change = sql => { const db = new DatabaseSync(index(who)); try { db.exec(sql) } finally { db.close() } }
  for (let i = 0; i < width; i++) add(i)
  chmodSync(child, 0)
  try { T(width + ": a first share can't skip a folder", refuse(/Series 0/) && !own(who, "known")) }
  finally { chmodSync(child, 0o755) }
  await run(who, "look")
  await run(who, "public")
  const was = own(who, "library"), old = releases(who).split(",")
  for (const mode of [0, 0o444]) {
    chmodSync(child, mode)
    try { T(width + ": a folder or its entries can't be read, so nothing is forgotten", refuse(/Series 0/) && own(who, "library") === was) }
    finally { chmodSync(child, 0o755) }
  }
  rmSync(child, { recursive: true }); add(width)
  change("create trigger fail before delete on file begin select raise(abort,'test_failure'); end")
  for (const action of ["look", "share"]) {
    const failed = action === "look" ? (await run(who, action)).code === 2 : refuse(/test_failure/)
    ways.gone[0](who)
    try { T(width + ": a failed " + action + " can't publish a batch, even offline", failed && refuse(/didn't finish/) && own(who, "library") === was) }
    finally { ways.gone[1](who) }
  }
  change("drop trigger fail")
  const recovered = await share(who), now = releases(who).split(",")
  T(width + ": a complete share replaces exactly one chapter", !!recovered.door && now.length === width && old.filter(id => now.includes(id)).length === width - 1)
  recovered.p.kill()
}

await Promise.all([
  ...Object.entries(ways).map(async ([way, [leave, back]]) => {
    const who = `ann-${way}`, two = "Low Tide,Paper Fox"; await home(who, "Low Tide", "Paper Fox"); const was = own(who, "library"), first = releases(who)
    leave(who); const look = await run(who, "look"), check = await run(who, "check")
    T(`${way}: look and check say so, and nothing leaves the shelf`, look.code === 2 && check.code === 2 && own(who, "library") === was && titles(who) === two && [look, check].every(r => /drive/.test(r.said)), look.said.trim())
    if (way === "empty") T("and the reason says what to do if you emptied it yourself", [look, check].every(r => r.said.includes("ferry look --again")))
    const it = await share(who), works = it.door && await asked(it, "works"), state = it.door && await asked(it, "state")
    T(`${way}: sharing starts with the shelf as it was, and says why`, works?.works.length === 2 && state?.works === 2 && own(who, "library") === was && /as it was/.test(it.said), it.moaned.trim())
    back(who); writeFileSync(`${tmp}/${who}/Night Garden.cbz`, chapter())
    T(`${way}: when it's back, so is everything, and what's new`, await until(() => titles(who) === "Low Tide,Night Garden,Paper Fox") && first.split(",").every(r => releases(who).includes(r)))
    const one = told(who)[0].release, before = await has(it, one)
    leave(who); await nap(6000); T(`${way}: it goes on when the drive leaves while it's sharing`, it.p.exitCode === null && (await asked(it, "works"))?.works.length === 3 && (await asked(it, "state"))?.works === 3)
    T(`${way}: your other devices can't count on it meanwhile, so they keep theirs`, before && await has(it, one) === false)
    const during = await run(who, "check"); T(`${way}: a check meanwhile takes nothing off`, during.code === 2 && (await asked(it, "works"))?.works.length === 3)
    back(who); const after = await run(who, "check"); T(`${way}: and a check is fine again, with nothing to repair`, after.code === 0 && after.is.gone === 0 && after.is.files === 3, after.said.trim().slice(0, 90))
  }),
  (async () => {
    await home("ben", "Low Tide"); rmSync(`${tmp}/ben/Low Tide.cbz`); const no = await run("ben", "look"), yes = await run("ben", "look", "--again")
    T("a folder you emptied yourself is believed when you say so", no.code === 2 && yes.code === 0 && yes.is.works === 0 && titles("ben") === "" && (await run("ben", "look")).code === 0 && (await run("ben", "check")).code === 0)
    await home("bob", "Low Tide"); rmSync(`${tmp}/bob`, { recursive: true }); const lost = await run("bob", "look", "--again"); mkdirSync(`${tmp}/bob`)
    T("one you deleted yourself too, and the reason says how", lost.code === 2 && /make an empty folder there and run `ferry look --again`/.test(lost.said) && (await run("bob", "look", "--again")).code === 0 && titles("bob") === "", lost.said.trim())
    const never = await run("nobody", "share", "--port", "0"); T("a folder Ferry never saw isn't shared, and leaves nothing behind", never.code === 2 && /can't find/.test(never.said) && !existsSync(`${tmp}/nobody-data`))
  })(),
  (async () => {
    await home("cat", "Low Tide", "Paper Fox"); const id = told("cat")[0].release, was = own("cat", "library"); ways.empty[0]("cat")
    const r = await run("cat", "remove", id, "--everywhere"), u = await run("cat", "undo", "1"), e = await run("cat", "empty"); T("nothing is removed, brought back or deleted while it's away", [r, u, e].every(r => r.code === 2 && /look --again/.test(r.said)) && own("cat", "library") === was && readdirSync(`${tmp}/cat`).join() === ".DS_Store", r.said.trim().slice(0, 90))
    ways.empty[1]("cat"); T("and it can be afterwards", (await run("cat", "remove", id, "--everywhere")).code === 0 && told("cat").length === 1)
  })(),
  (async () => {
    await home("dan", "Low Tide", "Paper Fox"); const was = own("dan", "library"), file = `${tmp}/dan/Low Tide.cbz`; await nap(2100); await run("dan", "look"); chmodSync(file, 0)
    const again = await run("dan", "look", "--again"), check = await run("dan", "check"), state = await run("dan", "state")
    T("a comic that can't be opened stays as it was, and isn't called damaged", again.is.missed === 1 && check.is.missed === 1 && check.code === 1 && !check.is.damaged.length && state.code === 0 && own("dan", "library") === was, again.said.trim().slice(0, 90))
    const it = await share("dan"), tide = told("dan").find(i => i.title === "Low Tide")?.release, other = told("dan").find(i => i.title === "Paper Fox").release
    T("your other devices can't count on it, only on the rest", await has(it, tide) === false && await has(it, other)); chmodSync(file, 0o644); T("and they can once it's been read again", await until(() => has(it, tide))); it.p.kill()
    T("and it's fine when it can be", (await run("dan", "check")).code === 0 && own("dan", "library") === was)
    writeFileSync(`${tmp}/dan/Night Garden.cbz`, chapter()); chmodSync(`${tmp}/dan/Night Garden.cbz`, 0); await run("dan", "look"); await nap(2100); const now = own("dan", "library"); await run("dan", "look"); chmodSync(`${tmp}/dan/Night Garden.cbz`, 0o644)
    T("a new one that couldn't be opened is on the shelf at the next look", own("dan", "library") === now && titles("dan") === "Low Tide,Paper Fox" && (await run("dan", "look")).is.works === 3 && titles("dan") === "Low Tide,Night Garden,Paper Fox")
  })(),
  ...["empty", "gone"].map(async way => {
    const who = `eve-${way}`, me = `${tmp}/${who}-ferry`, [leave, back] = ways[way], swap = make => { make(`${me}-new`); chmodSync(`${me}-new`, 0o755); renameSync(`${me}-new`, me) }
    await home(who, "Low Tide"); swap(at => copyFileSync(FERRY, at)); const it = await share(who, me), times = () => it.said.split("Now ferry").length - 1, said = () => it.moaned.split("there's a new version").length - 1; await nap(1500); leave(who) // it has to be watching its own file first
    // It opens anything, as a version with another index would: to that one, the empty folder is new.
    swap(at => writeFileSync(at, "#!/bin/sh\necho '{}'\n")); await until(() => said() === 1); await nap(6000); T(`${way}: no new version takes over while the drive is away`, it.p.exitCode === null && !!await asked(it, "works"))
    swap(at => copyFileSync(FERRY, at)); await until(() => said() === 2); const early = times(); back(who) // it looks less and less often, so this can take a while
    T(`${way}: an update that came meanwhile is tried again when it's back, and each is mentioned once`, await until(() => times() === 1, 40000) && early === 0 && said() === 2 && (await asked(it, "works"))?.works.length === 1, it.moaned.trim().split("\n").slice(-2).join(" / "))
  }),
])
console.log(bad ? `${bad} failed` : "Every shelf outlasted its drive"); process.exit(bad ? 1 : 0)
