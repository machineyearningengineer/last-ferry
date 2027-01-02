// Losing a device when more goes wrong: a folder that's damaged, planted in, moved or away, and a thief with a name of their own.
// Real ferries again. node ferry/lost-worse.test.mjs
import { execFileSync } from "node:child_process"
import { hkdfSync } from "node:crypto"
import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs"
import { reporter } from "./fixtures.mjs"
import { cloud, every, ferry, home, name, page, read, recovery, release, self, share, shelf, stop, tmp, told } from "./lost.mjs"

const { check: T, exit } = reporter()
const notices = () => every(cloud).filter(f => /^by\/[^/]+\.json$/.test(f)).map(f => `${cloud}/${f}`)
const back = (who, code, ...more) => recovery(who, ["--back", ...more, "--at", cloud], code), follow = who => ferry(who, "sync", "--folder", cloud)
/** Makes a code and types it back. */
const code = async (who, typed, ...more) => { const made = await recovery(who, ["--make", ...more], typed), sure = await recovery(who, [], made.is.code); return { code: made.is.code, made, sure } }
const all = ["mac", "phone"]
const keep = at => { rmSync(at, { recursive: true, force: true }); mkdirSync(at); for (const who of all) cpSync(home(who), `${at}/${who}`, { recursive: true }); cpSync(cloud, `${at}/cloud`, { recursive: true }) }
const reset = at => { for (const [to, from] of [...all.map(who => [home(who), who]), [cloud, "cloud"]]) { rmSync(to, { recursive: true, force: true }); cpSync(`${at}/${from}`, to, { recursive: true }) } }
const fresh = async who => { for (const at of [home(who), `${tmp}/${who}`]) rmSync(at, { recursive: true, force: true }); await shelf(who) }

mkdirSync(cloud); await Promise.all(["mac", "phone", "friend"].map(shelf))
const link = await share("mac"), mac = link.split("#")[1]; await ferry("phone", "join", (await ferry("mac", "pair")).is.link); await ferry("friend", "copy", link)
await ferry("mac", "read", await release("mac"), "--page", "4"); for (const who of ["mac", "phone", "mac"]) await follow(who); await stop("mac")
const M = (await code("mac")).code, P = (await code("phone")).code
{
  const r = await ferry("mac", "spare", `${tmp}/none.txt`), is = await told("mac")
  T("the spare code that moved into the copy isn't just missing", r.code === 2 && /recovery code opens/.test(r.said), r.said.trim())
  T("a copy that's there isn't called a code that works, because only the code can say that", /copy is in the folder/.test(is) && !/works/.test(is), is.trim())
}
const start = `${tmp}/start`; keep(start)
await fresh("new"); const own = (await back("new", P)).is.name; reset(start)

// The notice that leads to what you've read is damaged. Nothing may take its place.
const [notice] = notices(), whole = readFileSync(notice)
const plant = { "cut in half": at => writeFileSync(at, whole.subarray(0, whole.length >> 1)), empty: at => writeFileSync(at, ""), "far too long": at => writeFileSync(at, Buffer.alloc(1 << 20, 65)), "a folder": at => mkdirSync(at), "a pipe": at => execFileSync("mkfifo", [at]) }
for (const [what, how] of Object.entries(plant)) {
  reset(start); await fresh("new"); rmSync(notice); how(notice); const was = every(cloud).map(f => readFileSync(`${cloud}/${f}`).toString("hex")).join()
  const r = await back("new", M), late = await name("new"); await follow("new"); await ferry("new", "sync")
  const same = every(cloud).map(f => readFileSync(`${cloud}/${f}`).toString("hex")).join() === was
  T(`a notice that's ${what}: your name is back, it says so, and nothing is written`, r.code === 1 && r.is.name === mac && /damaged/.test(r.is.why) && late.state === "late" && same, String(r.is.why))
  rmSync(notice, { recursive: true }); writeFileSync(notice, whole); await ferry("new", "sync")
  T(`and once it's whole, what you've read comes by itself`, await page("new") === 4 && (await name("new")).state === "works")
}
{
  reset(start); await fresh("new"); writeFileSync(notice, ""); let killed = 0
  const soon = ms => { const at = performance.now() + ms; return () => performance.now() > at }, was = key => () => existsSync(`${home("new")}/ours`) && (!key || !read("new", "key").equals(key))
  for (const when of [...[4, 12, 20, 30, 45].map(ms => () => soon(ms)), () => was(), () => was(), () => was(read("new", "key")), () => was(read("new", "key"))]) {
    const r = await recovery("new", ["--back", "--at", cloud], M, when()); killed += r.signal === "SIGKILL"
    await follow("new"); await ferry("new", "sync"); if (statSync(notice).size) break
    await fresh("new")
  }
  T("killed at any moment, a damaged notice is still left alone", killed > 2 && statSync(notice).size === 0, `killed ${killed} times`)
}
{
  reset(start); await fresh("new"); writeFileSync(notice, whole.subarray(0, 40)); await back("new", M)
  const make = await recovery("new", ["--make"], M); T("there's no new code while it's missing, and it says how to go on", make.code === 2 && /--lost/.test(make.said), make.said.trim().slice(0, 150))
  renameSync(cloud, `${cloud}-away`); const away = await recovery("new", ["--lost"]); renameSync(`${cloud}-away`, cloud)
  T("a folder that isn't there isn't given up on", away.code === 2 && (await name("new")).state === "late")
  const on = await recovery("new", ["--lost"]), is = await name("new"), aside = every(cloud).find(f => f.endsWith("-old"))
  T("you can go on without one that never comes, and it's kept", on.code === 0 && is.state === "works" && aside && readFileSync(`${cloud}/${aside}`).equals(whole.subarray(0, 40)), on.said.trim().slice(0, 90))
  await ferry("phone", "sync"); await ferry("new", "sync"); T("another device still brings it back", await page("new") === 4)
  const again = await recovery("new", ["--lost"]); T("and there's nothing more to go on without", again.code === 2)
}
{
  reset(start); await fresh("new"); for (const f of every(cloud).filter(f => !/^(by|recovery)\//.test(f))) rmSync(`${cloud}/${f}`)
  const r = await back("new", M), on = await recovery("new", ["--lost"]); T("the same goes for notes that never come after their notice", r.code === 1 && on.code === 0 && (await name("new")).state === "works")
}

// The folder itself: moved, or not there.
{
  reset(start); renameSync(cloud, `${cloud}-moved`); await ferry("mac", "sync", "--folder", `${cloud}-moved`); const right = await recovery("mac", [], M), made = await recovery("mac", ["--make"], M)
  T("a folder that moved takes its code along", right.code === 0 && made.code === 0, (right.said + made.said).trim().slice(0, 400)); rmSync(`${cloud}-moved`, { recursive: true })
}
{
  reset(start); renameSync(cloud, `${cloud}-away`); const was = self("phone"), r = await recovery("phone", ["--make", "--stolen"], P)
  T("with the folder away there's no new code, and no new folder", r.code === 2 && /isn't here/.test(r.said) && !existsSync(cloud) && self("phone") === was, r.said.trim().slice(0, 90)); renameSync(`${cloud}-away`, cloud)
}
{
  reset(start); await fresh("other"); const other = `${tmp}/drive`; mkdirSync(other); await ferry("other", "sync", "--folder", other)
  writeFileSync(`${other}/recovery`, "in the way"); const r = await recovery("other", ["--make"]); T("a code whose copy couldn't be written isn't waiting for anybody", r.code === 2 && !(await name("other")).waiting)
}
{
  reset(start); const other = `${tmp}/second`; mkdirSync(other); await ferry("phone", "sync", "--folder", other)
  const made = await recovery("phone", ["--make"], P); renameSync(cloud, `${cloud}-away`)
  const sure = await recovery("phone", [], made.is.code), is = await name("phone"), says = await told("phone"); renameSync(`${cloud}-away`, cloud)
  T("an old copy that's out of reach is said to still work", made.code === 0 && sure.code === 0 && sure.is.older?.length === 1 && is.older?.length === 1 && /may still work/.test(says), says.trim().slice(0, 300))
  await ferry("phone", "sync"); await fresh("new"); const old = await back("new", P); T("and it's taken away once it can be", old.code === 2 && /old code/.test(old.said) && !(await name("phone")).older?.length)
}

// Being somebody else is asked about.
{
  reset(start); const was = self("phone"), r = await back("phone", M); T("a device that's somebody isn't made somebody else without asking", r.code === 1 && r.is.back === false && r.is.replaces === true && self("phone") === was)
  await fresh("new"); const first = await back("new", M); T("one that's nobody yet isn't asked", first.code === 0 && first.is.back)
  await fresh("host"); await share("host"); await stop("host"); const host = await back("host", M); T("one that invited somebody is", host.code === 1 && host.is.replaces === true)
}

// A thief has the Mac, its whole home and the folder. You have the phone.
const thief = async () => { await fresh("thief"); rmSync(home("thief"), { recursive: true }); cpSync(`${start}/mac`, home("thief"), { recursive: true }); return (await ferry("thief", "look")).code }
for (const [what, how] of Object.entries({ "a file that's far too long": plant["far too long"], "a folder": plant["a folder"] })) {
  reset(start); const made = await recovery("phone", ["--make", "--stolen"], P); rmSync(notice); how(notice)
  const r = await recovery("phone", [], made.is.code); await fresh("new"); const old = await back("new", P), next = await recovery("phone", ["--make"], made.is.code)
  T(`${what} where the old notice was doesn't stop a shut-out`, r.code === 0 && !r.is.pending && old.code === 2 && /old code/.test(old.said) && next.code === 0, r.said.trim().slice(0, 80))
}
// The thief knows what your devices shared, so also what the mark that it was given up is called.
for (const [what, how] of Object.entries({ "a file that's far too long": plant["far too long"], "a folder": plant["a folder"] })) {
  reset(start); const mark = Buffer.from(hkdfSync("sha512", read("phone", "ours"), "ferry recovery 1", "shut", 16)).toString("hex"); how(`${cloud}/recovery/${mark}`)
  const made = await code("phone", P, "--stolen"), next = await recovery("phone", ["--make"], made.code); await fresh("new"); const old = await back("new", M)
  T(`${what} where the mark goes doesn't stop a shut-out, and older codes still bring only a name`, made.sure.code === 0 && !made.sure.is.pending && next.code === 0 && old.is.shut === true, (made.sure.said + next.said + old.said).trim().slice(0, 300))
}
for (const invited of [false, true]) {
  reset(start); if (invited) { await share("phone"); await stop("phone") }
  const made = await told("phone", ["--make", "--stolen"], P), sure = await told("phone", [], /([0-9A-Z]{4}-){7}[0-9A-Z]{4}/.exec(made)[0])
  T(`what shutting out a device doesn't end is said, ${invited ? "with" : "without"} invitations`, [made, sure].every(said => /under its own name/.test(said)) && /ferry uninvite/.test(sure) === invited && (await name("phone")).invited === invited, sure.trim().slice(0, 1200))
}
for (const first of ["the Mac's name first", "the shut-out first"]) {
  reset(start); await thief(); let Q = P
  if (first === "the shut-out first") Q = (await code("phone", P, "--stolen")).code
  const ours = read("phone", "ours"), r = await back("phone", M, "--again"); if (first === "the shut-out first") T("the code of a device you shut out brings its name back, and not the device", r.code === 0 && r.is.shut === true && read("phone", "ours").equals(ours), r.said.trim().slice(0, 90))
  const done = await code("phone", M, "--stolen"), link = await share("phone"); await ferry("friend", "copy", link); await stop("phone")
  const fake = await share("thief"), fooled = await ferry("friend", "copy", fake); await stop("thief")
  T(`${first}: a friend refuses the thief under the Mac's name`, done.sure.code === 0 && done.sure.is.key === true && link.split("#")[1] === mac && fake.split("#")[1] === mac && fooled.code !== 0 && /replaced/.test(fooled.said), fooled.said.trim().slice(0, 80))
  await ferry("thief", "read", await release("thief"), "--page", "1"); await ferry("thief", "sync"); await ferry("phone", "sync"); T("and the phone keeps what you've read", await page("phone") === 4 && Q !== M)
  // A device that never heard of the theft. What an older code led to is what the thief has.
  for (const [whose, typed] of [["the phone's", Q], ["the Mac's", M]]) {
    await fresh("new"); const r = await back("new", typed), with_thief = existsSync(`${home("new")}/ours`) && read("new", "ours").equals(read("thief", "ours"))
    T(`and ${whose} own code never leads a new device to the thief`, !with_thief && (whose === "the phone's" ? r.is.back === true : r.code === 2), r.said.trim().slice(0, 200))
  }
  const mine = await back("phone", Q, "--again"); T("and then the phone can have its own name again", mine.code === 0 && mine.is.name === own && own !== mac, mine.said.trim().slice(0, 200))
}
for (const more of [false, true]) {
  reset(start); await thief(); await code("phone", P, "--stolen"); if (more) { await ferry("thief", "sync"); await ferry("thief", "sync", "--folder", cloud) }
  await fresh("new"); const r = await back("new", M); T(`the Mac's code brings only its name to a new device${more ? ", with the thief still in the folder" : ""}`, r.code === 0 && r.is.shut === true && r.is.name === mac && !(existsSync(`${home("new")}/ours`) && read("new", "ours").equals(read("thief", "ours"))), r.said.trim().slice(0, 200))
}
exit()
