// A community between real ferries, each with a home and a shelf of its own. Ann keeps it, and the others have a link.
// node ferry/communities.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, createHmac } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { zip } from "../prototype/onefile.mjs"
import { newKey, seal, sha } from "../prototype/pack.mjs"
import { guest, invite, own } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-communities-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more) => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${!ok && more !== undefined ? ` (${JSON.stringify(more).slice(0, 600)})` : ""}`) }

/** One command in somebody's Ferry. What went wrong comes back as `error`. */
const run = (who, ...args) => new Promise(ok => {
  const p = spawn(FERRY, [...args, `${tmp}/${who}`, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  stops.push(() => p.kill("SIGKILL")); p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d)
  p.on("close", code => ok(code ? { error: wrong || said } : JSON.parse(said)))
})
const share = (who, port = "0", ...more) => new Promise((ok, no) => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", port, "--data", `${tmp}/${who}-data`, ...more]); let said = ""
  const off = () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") }); stops.push(() => p.kill("SIGKILL"))
  p.on("exit", () => no(Error(said)))
  for (const out of [p.stdout, p.stderr]) out.on("data", d => { said += d; const page = own(said), port = page && new URL(page).port; if (port) ok({ port, page, off }) })
})
const jpg = readFileSync(new URL("./page.jpg", import.meta.url))
for (const who of ["ann", "ben", "cat", "dan"]) mkdirSync(`${tmp}/${who}`)
writeFileSync(`${tmp}/ann/Night Garden - Chapter 1.cbz`, zip([["1.jpg", jpg], ["2.jpg", jpg]]))
// As long as a file name can be. Written down, each of these letters takes six bytes.
writeFileSync(`${tmp}/ann/Long${"\u0001".repeat(100)}${"word ".repeat(20)}.cbz`, zip([["1.jpg", jpg]]))
await run("ann", "look")
const works = (await run("ann", "shelf")).works, long = works.find(w => w.title.startsWith("Long"))?.release, release = works.find(w => w.release !== long).release

let ann = await share("ann"); const port = ann.port, at = `127.0.0.1:${port}`
const made = await run("ann", "community", "Night Garden", "--about", "Night Garden"), key = made.community
T("starting a community gives its key, name and series", key?.length === 43 && made.name === "Night Garden" && made.about === "Night Garden", made)
T("its rules are signed in the same step", (await run("ann", "rules", key)).preset === "lively", await run("ann", "rules", key))
T("a second one with the same name is refused", /already/.test((await run("ann", "community", "Night Garden")).error))
T("so is one with no name", /name/.test((await run("ann", "community", " ")).error))
const plain = await run("ann", "community", "Plain", "--about", ""); T("a blank series is no series", plain.about === null, plain)
await run("ann", "community-end", plain.community)
T("nobody is invited without a name", /who/.test((await run("ann", "community-invite", key, " ", "--at", at)).error))
const group = await run("ann", "group", "Night Garden")
T("a group somebody made by hand never shares its key", group.group && group.group !== key)
const annsPost = await run("ann", "comment", key, release, "Ann", "Welcome in")
T("the host can write in it", annsPost.id, annsPost)

const ben = (await run("ann", "community-invite", key, "Ben", "--at", at)).link
T("an invitation is a ferry link that isn't for a shelf", ben?.startsWith(`ferry://${at}/`) && !ben.includes("invite="), ben)
T("a second link for the same name is refused", /already/.test((await run("ann", "community-invite", key, "Ben", "--at", at)).error))
T("only what's made from the secret is kept", !readFileSync(`${tmp}/ann-data/members.json`, "utf8").includes(/member=([0-9a-f]{64})/.exec(ben)[1]))
T("and it's never in the list of guests", !existsSync(`${tmp}/ann-data/guests.json`))
T("`copy` says what the link is for", /community/.test((await run("ben", "copy", ben)).error))

const look = await run("ben", "community-look", ben)
T("looking says which community it is", look.community === key && look.name === "Night Garden" && look.about === "Night Garden" && look.host === at, look)
T("without joining", (await run("ben", "communities")).communities.length === 0 && !(await run("ann", "community-members", key)).members[0].joined)
T("nobody joins without a name", /Choose a name/.test((await run("ben", "community-join", ben, " ")).error))
const joined = await run("ben", "community-join", ben, "Ben B")
T("joining gives the same names", joined.community === key && joined.name === "Night Garden", joined)
T("joining twice on one device is fine", (await run("ben", "community-join", ben, "Ben B")).community === key)
const members = (await run("ann", "community-members", key)).members
T("the host sees who joined", members.length === 1 && members[0].name === "Ben" && members[0].joined && members[0].by.length === 43 && members[0].made > 1e9, members)
const comments = (who, ...more) => run(who, "comments", key, release, "--reveal", ...more)
const sync = async who => (await run(who, "community-sync")).synced?.[0]
const first = (await comments("ben")).comments
T("a member reads what was said before, without the book", first?.length === 1 && first[0].say === "Welcome in" && first[0].mine === false && first[0].sent, first)
T("and hears what it's about, in words", /Night Garden/.test(first?.[0].series) && first[0].label, first)

const bens = await run("ben", "comment", key, release, "Ben B", "Hello Ann")
const wait = (await comments("ben")).comments.find(c => c.id === bens.id)
T("a new comment waits until it's sent", wait?.mine === true && wait.sent === false && (await run("ben", "communities")).communities[0].waiting === 1, [bens, wait])
const went = await sync("ben")
T("syncing sends it", went?.state === "ok" && went.sent === 1, went)
T("and the host has it", (await comments("ann")).comments.some(c => c.id === bens.id && c.say === "Hello Ann" && !c.mine))
T("then nothing is waiting", (await comments("ben")).comments.every(c => c.sent) && (await run("ben", "communities")).communities[0].waiting === 0)
const again = await sync("ben"); T("doing it again sends nothing twice", again.sent === 0 && again.got === 0, again)
await run("ben", "respond", key, release, annsPost.id, "vote"); await sync("ben")
T("a vote arrives", (await comments("ann")).comments.find(c => c.id === annsPost.id)?.votes === 1)
await run("ben", "respond", key, release, bens.id, "retract"); await sync("ben")
T("so does taking something back", !(await comments("ann")).comments.some(c => c.id === bens.id))
T("a member can't decide for everybody", (await run("ben", "moderate", key, "ban", annsPost.by)).error && /started/.test((await run("ben", "community-members", key)).error))

// Ann's computer is off.
await ann.off()
const late = await run("ben", "comment", key, release, "Ben B", "Written while you were away")
const away = await sync("ben")
T("a host that's away is only away", away.state === "away" && away.sent === 0, away)
const list = (await run("ben", "communities")).communities[0]
T("and what was written is kept", list.state === "away" && list.waiting === 1 && list.reached > 1e9 && list.members === 1 && !list.mine, list)
ann = await share("ann", port)
T("it's sent once both are back", (await sync("ben")).sent === 1 && (await comments("ann")).comments.some(c => c.id === late.id))

const answer = await run("ann", "comment", key, release, "Ann", "Glad you wrote", "--reply", late.id); await sync("ben")
const replies = async () => (await run("ben", "replies", key, "--reveal")).replies
T("a reply reaches whoever it's for", (await replies())?.[0]?.id === answer.id, await replies())
await run("ann", "moderate", key, "hide", answer.id, "--release", release); await sync("ben")
T("what the host hides is hidden for everybody", (await replies()).length === 0 && !(await comments("ben")).comments.some(c => c.id === answer.id))

// Titles nobody expected, and words beside a message that something else has damaged.
const wordy = await run("ann", "comment", key, long, "Ann", "A very long title"); let got = await sync("ben")
T("a very long title stops nothing", long && wordy.id && got.state === "ok" && (await run("ben", "comments", key, long, "--reveal")).comments?.some(c => c.id === wordy.id && Buffer.byteLength(c.series) <= 120), got)
const beside = (who, id, about = release) => `${tmp}/${who}-data/communities/${sha(key)}/talk/${about}-${id}.about`, huge = JSON.stringify({ series: "x".repeat(50_000), label: "1" })
const odd = await run("ann", "comment", key, release, "Ann", "Beside something huge"); writeFileSync(beside("ann", odd.id), huge)
const even = await run("ann", "comment", key, release, "Ann", "After it"); got = await sync("ben")
T("nor does one message that's too big here", (await comments("ben")).comments.filter(c => [odd.id, even.id].includes(c.id)).length === 2, got)
const mineOdd = await run("ben", "comment", key, release, "", "Mine is too big"); writeFileSync(beside("ben", mineOdd.id), huge)
const mineEven = await run("ben", "comment", key, release, "", "Mine after it"); got = await sync("ben")
T("nor there", (await comments("ann")).comments.filter(c => [mineOdd.id, mineEven.id].includes(c.id)).length === 2, got)

// A second person with Ben's link.
const used = await run("cat", "community-join", ben, "Cat")
T("a used link from somebody else is refused", /used this link/.test(used.error), used)
T("and it tells them nothing", !/Night Garden/.test(used.error) && /used/.test((await run("cat", "community-look", ben)).error))

// A raw line, the way somebody would write one who isn't using Ferry.
const keyOf = link => link.split("#")[1], hash = b => createHash("sha256").update(b).digest()
const proof = (link, line) => createHmac("sha256", hash(Buffer.from(/member=([0-9a-f]{64})/.exec(link)[1], "hex"))).update(`ferry line 1 member ${keyOf(link)} ${line}`).digest("hex")
const line = async link => {
  const s = await new Promise((ok, no) => { const s = secure({ port, host: "127.0.0.1", rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
  s.on("error", () => {})
  const ask = (path, method = "GET", body, size = body?.length) => new Promise(ok => {
    if (s.destroyed) return ok("closed")
    let got = Buffer.alloc(0)
    const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
    const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1]) over() }
    s.on("data", more); s.on("close", over); s.write(`${method} ${path} HTTP/1.1\r\nhost: ${at}\r\n${size === undefined ? "" : `content-length: ${size}\r\n`}\r\n`); if (body) s.write(body)
  })
  const mark = hash(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))).toString("hex")
  const inside = link ? await ask(`/line/${proof(link, mark)}`) : ""
  return { ask, mark, inside, end: () => s.destroy() }
}
const no = said => /^(HTTP\/1.1 404|closed|$)/.test(said), body = said => said.slice(said.indexOf("\r\n\r\n") + 4)
const ids = [annsPost.id, late.id], shelf = ["/", "/who", "/works", "/works?after=x", "/state", "/places", `/work/${release}`, `/by/${keyOf(ben)}.json`, `/f/${release}`, `/have/${release}`, `/pair/${"ab".repeat(32)}`]
for (const path of shelf) { const l = await line(ben); T(`a member asking for ${path.slice(0, 14)} gets nothing`, l.inside.startsWith("HTTP/1.1 200") && no(await l.ask(path))); l.end() }
{ const l = await line(ben), said = body(await l.ask("/talk"))
  T("a used link alone reads nothing", said === '{"used":true}', said)
  T("not even a message it knows", no(await l.ask(`/talk/${ids[0]}`))); l.end() }
{ const l = await line(); T("a stranger hears the same no", no(await l.ask("/talk"))); l.end() }
const shelfLink = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Shelf guest")
{ const g = await guest(at, shelfLink); T("a shelf guest reaches the shelf", (await g.ask(`/by/${keyOf(ben)}.json`)).startsWith("HTTP/1.1 200")); T("and never the talk", no(await g.ask("/talk"))); g.end()
  const h = await guest(at, shelfLink); T("nor a message they know", no(await h.ask(`/talk/${ids[0]}`))); h.end() }

// Eve has a link of her own and a program of her own, so she can send whatever she likes.
const eve = (await run("ann", "community-invite", key, "Eve", "--at", at)).link, evil = newKey(), other = newKey()
{ const l = await line(eve), said = JSON.parse(body(await l.ask("/talk"))); l.end()
  T("a fresh link says what it's for and no more", said.name === "Night Garden" && said.proof && !said.messages && !said.decisions, said) }
const sit = async (link, who, mark) => { const l = await line(link); l.seat = body(await l.ask("/talk", "PUT", seal(who, { kind: "line", by: who.id, line: mark ?? l.mark }))); return l }
{ const old = await line(eve), l = await sit(eve, evil, old.mark); T("a proof from another line doesn't count", /"in":false/.test(l.seat), l.seat); l.end(); old.end() }
{ const l = await sit(eve, evil); T("the first writer with a link gets in", /"in":true/.test(l.seat), l.seat); l.end() }
{ const l = await sit(eve, other); T("the second doesn't", /"in":false/.test(l.seat), l.seat); T("and can't read", body(await l.ask("/talk")) === '{"used":true}' && no(await l.ask(`/talk/${ids[0]}`))); l.end() }
let number = 0
/** Something signed, the way it's sent, and its id. */
const write = (who, more = {}, to = key) => { const it = { by: who.id, to, number: ++number, about: release, name: "E\u202eve", say: "Hi", ...more }; return [sha(JSON.stringify(it)), Buffer.from(`{"series":"Night\u202e Garden","label":"1"}\n${seal(who, { kind: "comment", ...it })}`)] }
const send = async (l, [id, raw]) => { const said = await l.ask(`/talk/${id}`, "PUT", raw); return said.startsWith("HTTP/1.1 200") ? JSON.parse(body(said)).kept : said.slice(0, 12) }
const l = await sit(eve, evil), good = write(evil)
T("she can say something", await send(l, good) === true)
T("sending it again changes nothing", await send(l, good) === true)
const respond = (comment, action) => { const it = { by: evil.id, to: key, number: ++number, about: release, comment, action }; return [sha(JSON.stringify(it)), Buffer.from(`{}\n${seal(evil, { kind: "response", ...it })}`)] }
T("a vote counts", await send(l, respond(annsPost.id, "vote")) === true)
T("a second vote on the same comment isn't kept", await send(l, respond(annsPost.id, "vote")) === false)
T("nor a vote on nothing", await send(l, respond("ab".repeat(32), "vote")) === false)
T("nor taking back what was never said", await send(l, respond("ab".repeat(32), "retract")) === false)
T("nor what somebody else said", await send(l, respond(annsPost.id, "retract")) === false)
{ const slip = write(evil, { say: "A slip" }); await send(l, slip)
  T("taking back a comment works right after it", await send(l, respond(slip[0], "retract")) === true)
  T("once is enough", await send(l, respond(slip[0], "retract")) === false) }
const talk = `${tmp}/ann-data/communities/${sha(key)}/talk`, count = () => readdirSync(talk).filter(n => n.endsWith(".comment")).length, before = count()
T("but not as somebody else", await send(l, write(other)) === false)
T("nor for another community", await send(l, write(evil, {}, other.id)) === false)
T("nor under another name", await send(l, ["ab".repeat(32), write(evil)[1]]) === false)
{ const [id, raw] = write(evil, { say: "Before" }); T("nor with words changed after signing", await send(l, [id, Buffer.from(raw.toString().replace("Before", "Afterr"))]) === false) }
{ const rule = { by: evil.id, to: key, number: 2, action: "ban", target: annsPost.by }; T("nor a decision", await send(l, [sha(JSON.stringify(rule)), Buffer.from(`{}\n${seal(evil, { kind: "decision", ...rule })}`)]) === false) }
T("nor noise", await send(l, ["cd".repeat(32), Buffer.from("noise")]) === false)
T("none of it was kept", count() === before && !readdirSync(talk).some(n => n.includes("abab") || n.includes("cdcd")))
{ const big = await sit(eve, evil), said = await big.ask(`/talk/${"ab".repeat(32)}`, "PUT", undefined, 60_000)
  T("something too big is refused before it's read", no(said), said.slice(0, 40)); T("and that line is over", /^(closed)?$/.test(await big.ask("/talk"))); big.end() }
T("everybody else hears her, with her words cleaned", await (async () => { await sync("ben"); const c = (await comments("ben")).comments.find(c => c.id === good[0]); return c?.say === "Hi" && c.name === "E ve" && c.series === "Night Garden" && !c.mine })())

{ const chapter = sha("another chapter"), kept = []
  for (let n = 0; n < 257; n++) kept.push(await send(l, write(evil, { about: chapter })))
  T("one member can't fill a chapter", kept.slice(0, 256).every(k => k === true) && kept[256] === false, kept.lastIndexOf(true))
  T("and still has room in the next one", await send(l, write(evil, { about: sha("the next chapter") })) === true) }

// Removing her while she's on the line.
T("her line is open", (await l.ask(`/talk/${ids[0]}`)).startsWith("HTTP/1.1 200") || (await l.ask("/talk")).startsWith("HTTP/1.1 200"))
const gone = await run("ann", "community-remove", key, "Eve")
T("the host removes her", gone.removed === "Eve" && gone.by === evil.id, gone)
T("her open line stops at once", await send(l, write(evil)) !== true); l.end()
{ const again = await sit(eve, evil), said = body(await again.ask("/talk")); T("a new one only says it's over", said === '{"ended":true}' && no(await again.ask(`/talk/${ids[0]}`)), said); again.end() }
T("what she said is hidden", !(await comments("ann")).comments.some(c => c.id === good[0]))
await sync("ben"); T("for everybody", !(await comments("ben")).comments.some(c => c.id === good[0]))
T("removing her twice is fine", (await run("ann", "community-remove", key, "Eve")).removed === "Eve")
{ const back = (await run("ann", "community-invite", key, "Eve", "--at", at)).link, l = await sit(back, evil); T("a new link doesn't let her back in", /removed/.test(l.seat), l.seat); l.end() }

// An open line that only reads.
const dan = (await run("ann", "community-invite", key, "Dan", "--at", at)).link, quiet = newKey(), reading = await sit(dan, quiet)
T("a reader's line is open", JSON.parse(body(await reading.ask("/talk"))).messages.length > 1 && (await reading.ask(`/talk/${ids[0]}`)).startsWith("HTTP/1.1 200"))
await run("ann", "community-remove", key, "Dan"); T("removal stops reading too", no(await reading.ask(`/talk/${ids[0]}`))); reading.end()

// On a public shelf anybody is a guest, and a guest still never hears that there's any talk.
await run("ann", "public")
{ const l = await line(), head = said => said.replace(/\r\ndate:[^\r]*/i, "")
  T("a public shelf opens to anybody", (await l.ask(`/by/${keyOf(ben)}.json`)).startsWith("HTTP/1.1 200"))
  const talk = await l.ask("/talk"); l.end(); const m = await line(), nothing = await m.ask("/nothing"); m.end()
  T("but its talk looks like nothing at all", no(talk) && head(talk) === head(nothing), [talk, nothing])
  for (const path of [`/by/${keyOf(ben)}.json`, `/f/${release}`]) { const b = await line(ben); T(`a member still can't ask for ${path.slice(0, 4)} as a member`, no(await b.ask(path))); b.end() } }
await run("ann", "public", "--off")

// Both start again, and nobody types `community-sync`.
await ann.off(); ann = await share("ann", port)
const bensFerry = await share("ben"), own1 = await run("ben", "comment", key, release, "Ben B", "Sent by itself")
let there = false
for (let i = 0; i < 40 && !there; i++) { await new Promise(ok => setTimeout(ok, 500)); there = (await comments("ann")).comments.some(c => c.id === own1.id) }
T("an open Ferry sends by itself after a restart", there); await bensFerry.off()

// Ben leaves and comes back with the same link.
await run("ben", "community-leave", key)
T("once you've left, it's gone from your list", (await run("ben", "communities")).communities.length === 0 && /aren't in/.test((await run("ben", "comment", key, release, "", "Hi")).error))
const back = await run("ben", "community-join", ben, "Ben B")
T("the same link lets you back in", back.community === key && (await comments("ben")).comments.some(c => c.id === late.id && c.mine && c.sent), back)

// The host's address changed, so Ben asks for another link, as the guide says.
const moved = await run("ann", "community-invite", key, "Ben", "--at", at)
T("somebody who joined can have another link", moved.link && moved.link !== ben, moved)
const unused = await run("ann", "community-invite", key, "Ben", "--at", at)
T("another one replaces the one they never used", unused.link && /ended/.test((await run("cat", "community-look", moved.link ?? "")).error), unused)
const same = await run("ben", "community-join", unused.link ?? "", "Ben B"), bensRows = (await run("ann", "community-members", key)).members.filter(m => m.name === "Ben")
T("they're the same member after it", same.community === key && bensRows.length === 1 && bensRows[0].joined && (await comments("ben")).comments.some(c => c.id === late.id && c.mine), [same, bensRows])

// Dan's line breaks after the host has let them in and before they hear so.
{ const list = `${tmp}/dan-data/communities.json`, ends = []; let cut = true, after = Infinity, lines = Infinity
  const pass = createServer(a => { if (lines-- <= 0) return a.destroy(); let bytes = 0; const b = connect(port, "127.0.0.1"); ends.push(a, b); for (const s of [a, b]) { s.on("error", () => {}); s.on("close", () => { a.destroy(); b.destroy() }) }
    a.pipe(b); b.on("data", d => cut && existsSync(list) || (bytes += d.length) > after ? b.destroy() : a.write(d)) })
  await new Promise(ok => pass.listen(0, "127.0.0.1", ok)); stops.push(() => pass.close())
  const link = (await run("ann", "community-invite", key, "Dot", "--at", `127.0.0.1:${pass.address().port}`)).link, broke = await run("dan", "community-join", link, "Dot")
  const seated = (await run("ann", "community-members", key)).members.find(m => m.name === "Dot")
  T("a join can break halfway", broke.error && seated.joined && (await run("dan", "communities")).communities[0]?.state === "never", [broke, seated])
  cut = false; const joined = await run("dan", "community-join", link, "Dot")
  T("and the same link carries on", joined.community === key && (await run("dan", "communities")).communities[0].state === "ok", joined)
  // A backlog that never gets through, on a line that breaks and then can't be reached.
  for (let n = 0; n < 12; n++) await run("ann", "comment", key, release, "Ann", `Backlog ${n} ${"x".repeat(1500)}`)
  const mine = await run("dan", "comment", key, release, "", "Dot's own words"); after = 60_000; lines = 1
  const broken = await sync("dan"), reached = (await comments("ann")).comments.some(c => c.id === mine.id)
  T("a backlog never holds up what you said", reached && broken.sent === 1, broken)
  T("and it says it isn't finished", broken.state === "partly" && (await run("dan", "communities")).communities[0].state === "partly", broken)
  lines = Infinity; const on = await sync("dan")
  T("a line that breaks is opened again for the rest", on.got > 0 && on.state === "partly", on)
  after = Infinity; const all = await sync("dan"), seen = (await comments("dan")).comments
  T("until everything is here", all.state === "ok" && seen.filter(c => /^Backlog/.test(c.say)).length === 12 && seen.every(c => c.sent), all)
  const wrong = await run("dan", "community-join", ben, "Dot")
  T("somebody else's link never costs you your own", /used/.test(wrong.error) && (await sync("dan")).state === "ok", wrong)
  for (const s of ends) s.destroy(); pass.close() }

// Cat keeps another one, with the same name, and then their computer stops answering without hanging up.
let cats = await share("cat"); const catAt = `127.0.0.1:${cats.port}`, second = (await run("cat", "community", "Night Garden")).community
T("two communities with one name have two keys", second && second !== key)
await run("ben", "community-join", (await run("cat", "community-invite", second, "Ben", "--at", catAt)).link, "Ben")
T("somebody can be in both", (await run("ben", "communities")).communities.length === 2 && /more than one/.test((await run("ben", "community-sync", "--community", "Night Garden")).error))
await cats.off()
const held = [], silent = createServer(s => { held.push(s); s.on("error", () => {}) }); await new Promise(ok => silent.listen(+cats.port, "127.0.0.1", ok)); stops.push(() => silent.close())
const last = await run("ben", "comment", key, release, "", "Nobody waits for Cat"), began = Date.now(), both = run("ben", "community-sync")
let soon = 0
while (!soon && Date.now() - began < 8000) if ((await comments("ann")).comments.some(c => c.id === last.id)) soon = Date.now() - began
const ended = await both, took = Date.now() - began
T("a host that says nothing holds up nobody else", soon > 0 && soon < 5000, soon)
T("and never holds the whole thing", took < 36_000 && ended.synced.find(s => s.community === second).state === "away" && ended.synced.find(s => s.community === key).state === "ok", [took, ended])
for (const s of held) s.destroy(); silent.close()
T("no name given means the one you joined with", (await comments("ann")).comments.find(c => c.id === last.id)?.name === "Ben B")

// Leaving and ending.
T("a member can leave", (await run("ben", "community-leave", second)).left === "Night Garden" && (await run("ben", "communities")).communities.length === 1)
T("whoever started it can't", /End it/.test((await run("ann", "community-leave", key)).error))
T("they can end it", (await run("ann", "community-end", key)).ended === "Night Garden")
const over = await sync("ben"); T("then every invitation is over", over.state === "ended", over)
T("what was said can still be read on both sides", (await comments("ben")).comments.length > 1 && (await comments("ann")).comments.length > 1)
T("but nothing new is written", /ended/.test((await run("ben", "comment", key, release, "", "Too late")).error) && /ended/.test((await run("ann", "comment", key, release, "Ann", "Too late")).error), [await run("ben", "comment", key, release, "", "Too late"), await run("ann", "comment", key, release, "Ann", "Too late")])
await ann.off()
process.exit(bad ? 1 : 0)
