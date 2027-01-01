// Losing a device, checked from outside: real ferries, a code on paper, and a folder that's still there. node ferry/lost.test.mjs
import { spawn } from "node:child_process"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { fileURLToPath } from "node:url"
import { zip } from "../prototype/onefile.mjs"
import { png, reporter } from "./fixtures.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-lost-"), stops = new Map(), heard = []
const { check: T, exit } = reporter()
process.on("exit", () => { for (const stop of stops.values()) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const wait = ms => new Promise(ok => setTimeout(ok, ms)), cloud = `${tmp}/cloud`, home = who => `${tmp}/${who}-data`

/** `typed` is what somebody types when they're asked. `until` is asked often, and the program is killed once it says so. */
const run = (who, name, args = [], { typed, until } = {}) => new Promise((ok, no) => {
  const p = spawn(FERRY, [name, ...args, `${tmp}/${who}`, "--json", "--data", home(who)]); let said = "", wrong = "", killed = false
  p.on("error", no); p.stdin.on("error", () => {}); p.stdin.end(typed ? typed + "\n" : "")
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d)
  const watch = until && setInterval(() => { if (!killed && until()) { killed = true; p.kill("SIGKILL") } }, 0)
  p.on("close", (code, signal) => { clearInterval(watch); let is = {}; try { is = JSON.parse(said) } catch {} if (name !== "recovery" || !args.includes("--make")) heard.push(said); heard.push(wrong); ok({ code, is, signal, said: said + wrong }) })
})
const ferry = (who, name, ...args) => run(who, name, args)
const recovery = (who, args, typed, until) => run(who, "recovery", typed ? [...args, "--code"] : args, { typed, until })
const share = (who, port = 0) => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", `${port}`, "--data", home(who)])
  for (const out of [p.stdout, p.stderr]) out.on("data", d => heard.push(String(d)))
  stops.set(who, () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") })); invited(FERRY, p, `${tmp}/${who}`, home(who)).then(ok)
})
const stop = async who => { await stops.get(who)?.(); stops.delete(who) }
const picture = png(2000), book = zip([1, 2, 3, 4, 5].map(n => [`${n}.png`, picture()]))
const shelf = async who => { mkdirSync(`${tmp}/${who}/Night Garden`, { recursive: true }); writeFileSync(`${tmp}/${who}/Night Garden/Chapter 1.cbz`, book); await ferry(who, "look") }
const release = async who => (await ferry(who, "shelf")).is.works[0].release, page = async who => (await ferry(who, "shelf")).is.works[0].page ?? null
const name = async who => (await ferry(who, "recovery")).is, read = (who, at) => readFileSync(`${home(who)}/${at}`)
const every = dir => existsSync(dir) ? readdirSync(dir, { recursive: true }).sort().filter(f => statSync(`${dir}/${f}`).isFile()) : []
/** Everything that says who a device is. An answer that changes nothing leaves all of it as it was. */
const self = who => ["key", "ours", "spare", "recovery"].map(f => existsSync(`${home(who)}/${f}`) ? read(who, f).toString("hex") : "").join(" ")
const copies = () => every(`${cloud}/recovery`).filter(f => statSync(`${cloud}/recovery/${f}`).size > 20)

mkdirSync(cloud); for (const who of ["desk", "phone", "new", "friend"]) await shelf(who)

// A code needs somewhere that's still there without the device.
{ const none = await name("desk"), early = await recovery("desk", ["--make"]); T("there's no code at first, and making one says what it needs", none.state === "none" && early.code === 2 && /choose a folder/.test(early.said)) }
const link = await share("desk"), key = link.split("#")[1]
await ferry("phone", "join", (await ferry("desk", "pair")).is.link)
await ferry("desk", "read", await release("desk"), "--page", "4"); await ferry("desk", "sync", "--folder", cloud); await ferry("phone", "sync", "--folder", cloud)
T("the two are paired, and leave notes in a folder", await page("phone") === 4)

const made = await recovery("desk", ["--make"]), first = made.is.code
T("a code is eight groups of four, and says where its copy is", made.code === 0 && /^([0-9A-HJKMNP-TV-Z]{4}-){7}[0-9A-HJKMNP-TV-Z]{4}$/.test(first) && copies().length === 1)
T("it doesn't count until it's typed back, and the spare code stays until then", (await name("desk")).state === "none" && (await name("desk")).waiting && existsSync(`${home("desk")}/spare`))
{
  const before = self("desk"), swap = first.split("-"); [swap[1], swap[2]] = [swap[2], swap[1]]
  const last = first.at(-1) === "7" ? "8" : "7"
  for (const [what, typed, says] of [["a wrong letter", first.slice(0, -1) + last, /letter in that code is wrong/], ["two swapped groups", swap.join("-"), /swapped/], ["a code cut short", first.slice(0, 20), /has 32 letters.*This has 16/], ["a letter no code has", first.slice(0, -1) + "U", /letter in that code is wrong/]]) {
    const r = await recovery("desk", [], typed); T(`${what} is refused in plain words, and nothing changes`, r.code === 2 && says.test(r.said) && self("desk") === before, r.said.trim().slice(0, 70))
  }
}
{ const r = await recovery("desk", [], first.toLowerCase().replaceAll("-", " ").replaceAll("0", "o").replaceAll("1", "l")); T("typed back in small letters, with o for 0, it counts", r.code === 0 && (await name("desk")).state === "works" && !existsSync(`${home("desk")}/spare`), r.said.slice(0, 90)) }

// Somebody who finds the folder, or changes it.
const copy = copies()[0], whole = readFileSync(`${cloud}/recovery/${copy}`)
T("the copy gives away no key, secret or name", ![read("desk", "key"), read("desk", "ours"), Buffer.from(read("desk", "ours").toString("hex")), Buffer.from(key)].some(s => whole.includes(s)))
{
  const before = self("new"), put = raw => writeFileSync(`${cloud}/recovery/${copy}`, raw), bent = Buffer.from(whole); bent[40] ^= 1
  for (const [what, raw] of [["cut short", whole.subarray(0, 50)], ["empty", Buffer.alloc(0)], ["changed by one bit", bent], ["far too long", Buffer.alloc(5 << 20, 65)]]) {
    put(raw); const r = await recovery("new", ["--back", "--at", cloud], first); T(`a copy that's ${what} is refused, and nothing changes`, r.code === 2 && /damaged/.test(r.said) && self("new") === before)
  }
  put(whole); mkdirSync(`${tmp}/empty`); const r = await recovery("new", ["--back", "--at", `${tmp}/empty`], first); T("the wrong folder says so", r.code === 2 && /nothing in this folder/.test(r.said) && self("new") === before)
  await ferry("friend", "spare", `${tmp}/spare.txt`); const spare = readFileSync(`${tmp}/spare.txt`, "utf8").trim().split("\n").at(-1), s = await recovery("new", ["--back", "--at", cloud], spare); T("a spare code is told apart", s.code === 2 && /That's a spare code/.test(s.said))
  writeFileSync(`${tmp}/paper.txt`, first + "\n"); const back = await ferry("new", "restore", `${tmp}/paper.txt`); T("and so is a recovery code where a spare one belongs", back.code === 2 && /recovery --back/.test(back.said) && self("new") === before); rmSync(`${tmp}/paper.txt`)
}

// Killed while making another. The first code works until the second is sure.
{
  let r, tries = 0
  do r = await recovery("desk", ["--make"], first, () => read("desk", "recovery").includes('"sure":false')); while (r.signal !== "SIGKILL" && ++tries < 20)
  T("killed while making a new code, the old one still works", r.signal === "SIGKILL" && (await recovery("desk", [], first)).code === 0)
  const old = await recovery("desk", ["--make"]); T("another needs the old code, because only its copy has the spare code", old.code === 2 && /--lost/.test(old.said) && (await name("desk")).asks)
}
const again = await recovery("desk", ["--make"], first), second = again.is.code
T("with it, there's a new one, and the one nobody saw is gone", again.code === 0 && second !== first && copies().length === 2)
{
  const r = await recovery("desk", [], second), old = await recovery("new", ["--back", "--at", cloud], first)
  T("once the new one counts, the old one is refused as an old one", r.code === 0 && copies().length === 1 && old.code === 2 && /old code/.test(old.said))
}

// Both devices are gone. All that's left is the folder and the paper.
await ferry("desk", "read", await release("desk"), "--page", "5"); await ferry("desk", "sync"); await stop("desk")
cpSync(home("desk"), `${tmp}/thief-data`, { recursive: true }); cpSync(`${tmp}/desk`, `${tmp}/thief`, { recursive: true })
for (const who of ["desk", "phone"]) { rmSync(home(who), { recursive: true }); rmSync(`${tmp}/${who}`, { recursive: true }) }
{
  const aside = `${tmp}/aside`, notices = every(cloud).filter(f => !f.startsWith("recovery/")); cpSync(cloud, aside, { recursive: true }); for (const f of notices) rmSync(`${cloud}/${f}`)
  const r = await recovery("new", ["--back", "--at", cloud], second); T("with the notes still on their way, you have your name, and it says what's missing", r.code === 1 && r.is.name === key && /haven't arrived/.test(r.is.why) && every(cloud).every(f => f.startsWith("recovery/")))
  await ferry("new", "sync", "--folder", cloud); T("an app that asks again meanwhile leaves the folder alone", (await name("new")).state === "late" && every(cloud).every(f => f.startsWith("recovery/")))
  cpSync(aside, cloud, { recursive: true }); await ferry("new", "sync", "--folder", cloud); T("and once they arrive, what you've read comes by itself", await page("new") === 5 && (await name("new")).state === "works")
  cpSync(aside, cloud, { recursive: true }); let k, tries = 0; rmSync(home("new"), { recursive: true }); rmSync(`${tmp}/new`, { recursive: true }); await shelf("new")
  const old = read("new", "key"); do k = await recovery("new", ["--back", "--at", cloud], second, () => !read("new", "key").equals(old)); while (k.signal !== "SIGKILL" && ++tries < 1)
  const all = await recovery("new", ["--back", "--at", cloud], second); T("killed halfway and run again, everything is back", k.signal === "SIGKILL" && all.code === 0 && all.is.name === key && await page("new") === 5, all.said.slice(0, 120))
  T("the new device counts on the same code, and looks for nobody who's gone under its name", (await name("new")).state === "works" && (await ferry("new", "sync")).code === 0)
}
const reborn = await share("new"); T("it shares under the old name", reborn.split("#")[1] === key)
await shelf("tablet"); await ferry("tablet", "join", (await ferry("new", "pair")).is.link); await ferry("new", "read", await release("new"), "--page", "2"); await ferry("tablet", "sync"); T("and pairs with the next device", await page("tablet") === 2)

// Then it turns out one was stolen. Whoever has it has its whole home, and can see the folder.
await ferry("friend", "copy", reborn); await ferry("thief", "look"); await ferry("thief", "sync", "--folder", cloud); const port = new URL(reborn).port
{ const r = await ferry("thief", "sync"); T("until then it's one of yours, at the door and in the folder", r.code === 0 && r.is.devices.some(d => d.link?.includes(`:${port}/`) && d.heard !== null) && await page("thief") === 2) }
await stop("new"); await shelf("spare")
{
  const warned = await recovery("new", ["--stolen"]); T("shutting out a device goes with a new code", warned.code === 2)
  const r = await recovery("new", ["--make", "--stolen"], second), third = r.is.code, was = read("new", "ours"), lock = read("new", "key")
  T("nobody is shut out until the code is typed back", r.code === 0 && read("new", "ours").equals(was))
  // The same moment, cut off at many places. Each time it's either all still to do or goes on by itself.
  cpSync(home("new"), `${tmp}/was-data`, { recursive: true }); cpSync(cloud, `${tmp}/was-cloud`, { recursive: true })
  const reset = () => { for (const [to, from] of [[home("new"), "was-data"], [cloud, "was-cloud"]]) { rmSync(to, { recursive: true }); cpSync(`${tmp}/${from}`, to, { recursive: true }) } }
  const ends = { early: 0, late: 0 }, bad = []
  for (const ms of [4, 8, 12, 16, 20, 25, 30, 40, 50, 65, 80, 100, 130, 170, 220]) {
    const at = performance.now() + ms, r = await recovery("new", [], third, () => performance.now() > at); await ferry("new", "sync")
    const is = await name("new"), early = is.waiting, opens = await recovery("new", ["--back", "--at", cloud], early ? second : third)
    if (r.signal === "SIGKILL") ends[early ? "early" : "late"]++
    if (opens.code !== 0 || is.state !== "works" || is.pending || early !== read("new", "ours").equals(was) || await page("new") !== 2) bad.push([ms, is, opens.said])
    reset()
  }
  T("killed at any moment, one code always works and nothing is half done", !bad.length && ends.early + ends.late > 3, JSON.stringify(bad.length ? bad : ends))
  const k = await recovery("new", [], third, () => read("new", "recovery").includes('"sure":true')); T("killed right after it's sure", k.signal === "SIGKILL")
  const done = await ferry("new", "sync"); T("the next sync finishes it: a new secret, a new key and the same name", (await name("new")).state === "works" && !read("new", "ours").equals(was) && !read("new", "key").equals(lock) && await page("new") === 2, done.said.slice(0, 120))
  const gone = await recovery("spare", ["--back", "--at", cloud], second); T("the old code opens nothing any more", gone.code === 2 && /old code/.test(gone.said))
  await ferry("new", "read", await release("new"), "--page", "3"); await ferry("new", "sync")
  const link = await share("new", port); T("it's shared under the same name again", link.split("#")[1] === key)
  await ferry("thief", "read", await release("thief"), "--page", "1"); const tried = await ferry("thief", "sync"); T("the stolen device hears nothing new, from the folder or the door", await page("thief") === 1 && tried.is.devices.some(d => d.link?.includes(`:${port}/`) && /doesn't know this device/.test(d.why)), JSON.stringify(tried.is.devices?.map(d => d.why)))
  await ferry("new", "sync"); T("and what it says isn't heard", await page("new") === 3)
  await ferry("friend", "copy", link); await stop("new"); const fake = await share("thief"), fooled = await ferry("friend", "copy", fake)
  T("a reader who heard of the new key refuses the stolen one", fake.split("#")[1] === key && fooled.code !== 0, fooled.said.trim().slice(0, 90)); await stop("thief")
  const back = await recovery("spare", ["--back", "--at", cloud], third); T("the new code gets all of it back too", back.code === 0 && await page("spare") === 3)
  const files = [...["new", "friend", "thief", "spare", "tablet"].flatMap(who => every(home(who)).map(f => `${home(who)}/${f}`)), ...every(cloud).map(f => `${cloud}/${f}`)].map(f => readFileSync(f))
  const kept = [first, second, third].flatMap(code => [code, code.replaceAll("-", "")]).filter(code => files.some(f => f.includes(code)) || heard.some(said => said.includes(code)))
  T("no code is in any home, in the folder, or in anything else that was printed", files.length > 20 && heard.length > 50 && kept.length === 0, `${files.length} files`)
}
exit()
