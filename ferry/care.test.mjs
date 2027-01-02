// A community that survives a flood, false reports in bulk, and a moderator's mistake. One host and several hostile members.
// node ferry/care.test.mjs
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, sha } from "../prototype/pack.mjs"
import { T, answers, body, done, no, note, people, prove, run, send, share, sit as sits, tell, tmp, words } from "./talked.mjs"

const jpg = readFileSync(new URL("./page.jpg", import.meta.url))
people("ann", "ben", "cat")
writeFileSync(`${tmp}/ann/Night Garden - Chapter 1.cbz`, zip([["1.jpg", jpg]]))
await run("ann", "look"); const { release } = (await run("ann", "shelf")).works[0]
let ann = await share("ann"); const port = ann.port, at = `127.0.0.1:${port}`
const key = (await run("ann", "community", "Night Garden")).community
const invited = async name => (await run("ann", "community-invite", key, name, "--at", at)).link
const sit = (...who) => sits(at, ...who), write = (who, more = {}) => words(who, key, release, more)
const moderate = (action, target, ...more) => run("ann", "moderate", key, action, target, ...more)
const comments = async (who, ...more) => (await run(who, "comments", key, release, "--reveal", ...more)).comments
const sync = async who => (await run(who, "community-sync")).synced?.[0], mine = async who => (await run(who, "communities")).communities[0]
const log = async who => await run(who, "community-log", key), reports = async who => await run(who, "community-reports", key)
const pace = (to, ...more) => run("ann", "community-pace", key, to, ...more), members = async () => (await run("ann", "community-members", key)).members
const says = async (who, say) => (await run(who, "comment", key, release, "", say)).id
await run("ben", "community-join", await invited("Ben"), "Ben"); await run("cat", "community-join", await invited("Cat"), "Cat")

// A flood from five people who were let in this week.
{ const raid = []
  for (let n = 0; n < 6; n++) { const who = newKey(), link = await invited(`Raid ${n}`); raid.push([who, await sit(link, who), link]) }
  const went = await Promise.all(raid.slice(0, 5).map(async ([who, l]) => { const all = []; for (let n = 0; n < 25; n++) all.push(await tell(l, write(who, { say: `Flood ${n}` }))); return all }))
  T("a flood stops at twenty comments each", went.every(all => all.filter(one => one.kept).length === 20 && all.slice(20).every(one => one.no === "slow")), went.map(all => all.filter(one => one.kept).length))
  raid[5][1].end(); const last = raid[5][1] = await sit(raid[5][2], raid[5][0]), sixth = await tell(last, write(raid[5][0])); T("and at a hundred from everybody new", sixth.no === "slow", sixth)
  const mild = await says("ben", "I'm new, and I only have one thing to say"); const first = await sync("ben"), row = (await comments("ben")).find(c => c.id === mild)
  T("somebody else who's new waits their turn, and can see it", first.state === "ok" && first.sent === 0 && first.refused === 0 && (await mine("ben")).waiting === 1 && row.sent === false && /waiting its turn/.test(row.refused) && row.later, [first, row])
  const ben = (await members()).find(m => m.name === "Ben"); await moderate("trust", ben.by)
  const next = await sync("ben"), after = (await members()).find(m => m.name === "Ben")
  T("the host lets them speak, and it goes at once", ben.new && !ben.trusted && next.sent === 1 && !after.new && after.trusted && (await comments("ann")).some(c => c.id === mild), [ben, next, after])
  for (const [who, l] of raid) { l.end(); await run("ann", "community-remove", key, who.id, "--why", "A raid") }
  T("removing them takes the flood away", !(await comments("ann")).some(c => c.say.startsWith("Flood"))) }
await moderate("trust", (await members()).find(m => m.name === "Cat").by)

// Slow, and only people the host lets speak.
{ T("only the host sets the pace", /started/.test((await run("ben", "community-pace", key, "slow")).error) && /Choose/.test((await pace("fast")).error))
  T("nothing hidden goes into a reason", /nobody can see/.test((await pace("slow", "--why", "One\u202e at a time")).error))
  const set = await pace("slow", "--why", "One at a time"); await says("cat", "First"); await says("cat", "Second"); const went = await sync("cat")
  T("slow lets one through and the next one waits", set.pace === "slow" && went.sent === 1 && went.refused === 0 && (await mine("cat")).waiting === 1, [set, went])
  await pace("open"); const on = await sync("cat"); T("open again, and it goes", on.sent === 1 && (await mine("cat")).waiting === 0, on)
  const dee = newKey(), l = await sit(await invited("Dee"), dee); await pace("trusted"); const held = await tell(l, write(dee))
  await moderate("trust", dee.id); const let_in = await tell(l, write(dee)); l.end(); const said = await log("ben")
  T("only people the host lets speak are heard", held.no === "paused" && let_in.kept === true, [held, let_in])
  await sync("ben"); const seen = await log("ben"), slow = seen.log.find(d => d.rules?.slow)
  T("everybody can read that, and why", seen.pace === "trusted" && slow?.why === "One at a time" && slow.when > 1e9 && said.log.length < seen.log.length, slow)
  const same = (await log("ann")).log.length; await pace("trusted"); T("choosing the same again decides nothing", (await log("ann")).log.length === same); await pace("open"); await sync("ben"); await sync("cat") }

// Reports: one that's true, and many that aren't.
const nasty = await says("cat", "Something nasty"), fine = await says("ben", "Something nice"); await sync("cat"); await sync("ben"); await sync("cat")
{ const own = await run("ben", "community-report", key, fine, "Mine"), odd = await run("ben", "community-report", key, nasty, "This\u202e is nasty"), sent = await run("ben", "community-report", key, nasty, "This is nasty")
  T("nor into a report", /nobody can see/.test(odd.error), odd)
  T("a member reports somebody else's comment, and not their own", sent.id?.length === 64 && sent.sent === false && /You wrote/.test(own.error) && /already/.test((await run("ben", "community-report", key, nasty, "Again")).error), [sent, own])
  T("it waits for the next sync", (await reports("ben")).mine[0].state === "waiting" && (await reports("ann")).reports.length === 0)
  await sync("ben"); const one = (await reports("ann")).reports[0]
  T("the host sees it with the words and who it's from", one?.comment === nasty && one.say === "Something nasty" && one.name === "Cat" && one.release === release && one.reports.length === 1 && one.reports[0].name === "Ben" && one.reports[0].say === "This is nasty", one)
  T("and its writer doesn't", !JSON.stringify([await reports("cat"), await log("cat"), await comments("cat")]).includes("This is nasty") && (await sync("cat")).got === 0)
  const nosy = newKey(), l = await sit(await invited("Nosy"), nosy), list = await l.ask("/talk")
  T("nobody can ask for a report", !list.includes(sent.id) && no(await l.ask(`/talk/${sent.id}`)) && !(await readdirSync(`${tmp}/cat-data/communities/${sha(key)}`)).includes("notes.json")); l.end()
  const liars = []; for (let n = 0; n < 3; n++) { const who = newKey(), l = await sit(await invited(`Liar ${n}`), who); await send(l, note(who, key, "report", fine, "Hide this!")); liars.push([who, l]) }
  T("three false ones hide nothing", (await comments("cat")).some(c => c.id === fine) && (await reports("ann")).reports.find(r => r.comment === fine).reports.length === 3)
  const gone = await run("ann", "community-dismiss", key, fine), late = newKey(), m = await sit(await invited("Late"), late); await send(m, note(late, key, "report", fine)); m.end()
  const left = (await reports("ann")).reports; T("the host leaves it, and isn't asked about it again", gone.dismissed === 3 && left.length === 1 && left[0].comment === nasty, left)
  // They go on with everything else there is.
  for (const [who, l] of liars) await send(l, note(who, key, "report", nasty)); const all = (await reports("ann")).reports[0].reports
  T("the host sees who was wrong before", all.length === 4 && all.filter(r => r.dismissed === 1).length === 3 && all.find(r => r.name === "Ben").dismissed === 0, all)
  const wrong = await tell(liars[0][1], note(liars[0][0], key, "report", sha("nothing"))), twice = await tell(liars[0][1], note(liars[0][0], key, "report", nasty))
  T("one about nothing, or a second one, isn't kept", wrong.no === "gone" && twice.no === "twice", [wrong, twice])
  const forged = note(nosy, key, "report", fine); T("nor one in somebody else's name", (await tell(liars[0][1], forged)).no === "wrong"); for (const [, l] of liars) l.end() }

// A comment is hidden, appealed, and shown again.
{ await moderate("hide", nasty, "--release", release, "--why", "No insults"); await sync("ben"); await sync("cat")
  const told = await mine("cat"), seen = await log("cat"), d = seen.log[0], others = (await log("ben")).log[0]
  T("its writer is told, with the reason", told.hidden === 1 && d.action === "hide" && d.mine && d.why === "No insults" && d.say === "Something nasty" && d.can_appeal && d.appeal === null, [told, d])
  T("everybody else reads that it happened, and never the words", others.id === d.id && others.why === "No insults" && others.who === null && others.say === null && !others.mine && !others.can_appeal && !JSON.stringify(await log("ben")).includes("Something nasty"), others)
  T("whoever reported it hears too", (await reports("ben")).mine[0].state === "hidden" && (await reports("ann")).reports.length === 0)
  T("nobody appeals for somebody else", /isn't about you/.test((await run("ben", "community-appeal", key, d.id, "Let it be")).error))
  const sent = await run("cat", "community-appeal", key, d.id, "It was a joke between us"), again = await run("cat", "community-appeal", key, d.id, "Please"); await sync("cat")
  const heard = (await reports("ann")).appeals[0]; T("they appeal once, in their own words", sent.id && /once/.test(again.error) && heard?.say === "It was a joke between us" && heard.name === "Cat" && heard.decision === d.id && (await log("cat")).log[0].appeal === "sent", [sent, again, heard])
  const back = await moderate("undo", d.id, "--why", "My mistake"); await sync("ben"); await sync("cat")
  T("the host takes it back, and it's there again for everybody", back.undid === "hide" && back.back === null && (await comments("ben")).some(c => c.id === nasty) && (await comments("ann")).some(c => c.id === nasty) && (await mine("cat")).hidden === 0, back)
  const now = (await log("cat")).log; T("the record shows both", now[0].action === "undo" && now[0].of === d.id && now[0].why === "My mistake" && now[1].undone && now[1].appeal === "undone" && !now[1].can_appeal && (await reports("ann")).appeals.length === 0, now.slice(0, 2)) }

// Somebody is removed by mistake.
{ await run("ann", "community-remove", key, "Cat", "--why", "Spam"); await sync("ben"); const first = await sync("cat"), told = await mine("cat")
  T("somebody who was removed is told, and why", first.state === "ended" && told.state === "ended" && told.removed?.why === "Spam" && told.removed.when > 1e9 && told.removed.appeal === null, [first, told])
  T("they can't write or report", /You were removed/.test((await run("cat", "comment", key, release, "", "Hey")).error) && /You were removed/.test((await run("cat", "community-report", key, fine, "Hey")).error))
  const own = (await log("cat")).log[0]; T("they see it in the record", own.id === told.removed.decision && own.mine && own.can_appeal && own.why === "Spam", own)
  T("and everybody's comments are still there to read", (await comments("cat")).some(c => c.id === fine) && !(await comments("ben")).some(c => c.id === nasty))
  await run("cat", "community-appeal", key, told.removed.decision, "That wasn't me"); await sync("cat")
  const heard = (await reports("ann")).appeals; T("their appeal gets through", heard.length === 1 && heard[0].action === "ban" && heard[0].say === "That wasn't me" && (await mine("cat")).removed.appeal === "sent", heard)
  const back = await moderate("undo", told.removed.decision); await sync("ben"); const again = await sync("cat"), here = await mine("cat")
  T("undoing it lets them in with the same link", back.back === true && again.state === "ok" && here.removed === null && (await members()).some(m => m.name === "Cat" && m.joined), [back, again, here])
  T("and everything they said is back, everywhere", (await comments("ben")).some(c => c.id === nasty) && (await comments("ann")).some(c => c.id === nasty))
  const more = await says("cat", "I'm back"); await sync("cat"); await sync("ben"); T("they can talk again", (await comments("ben")).some(c => c.id === more)) }

// Somebody is banned and still has their link.
{ const by = (await members()).find(m => m.name === "Cat").by, ban = (await moderate("ban", by, "--why", "Too loud")).latest; await sync("cat"); const told = await mine("cat"), own = (await log("cat")).log[0]
  T("somebody who was banned is told too, and why", told.state === "ok" && told.removed?.why === "Too loud" && told.removed.decision === ban && own.id === ban && own.can_appeal && /You were removed/.test((await run("cat", "comment", key, release, "", "Hey")).error), [told, own])
  await run("cat", "community-appeal", key, ban, "I'll be quiet"); await sync("cat"); const heard = (await reports("ann")).appeals
  T("they can appeal", heard.length === 1 && heard[0].say === "I'll be quiet" && (await mine("cat")).removed.appeal === "sent", heard)
  await moderate("undo", ban); await sync("cat"); const here = await mine("cat"); T("and undoing it lets them talk again", here.removed === null && here.state === "ok" && Boolean((await says("cat", "Quietly")) && (await sync("cat")).sent === 1), here) }

// Removed, let back in without their link, and then with it.
{ const by = (await members()).find(m => m.name === "Cat").by; await run("ann", "community-remove", key, "Cat"); await sync("cat"); const ban = (await mine("cat")).removed.decision
  // Just after somebody is removed the host says nothing yet, so this happened a while ago.
  const ours = `${tmp}/ann-data/members.json`, ways = JSON.parse(readFileSync(ours)); for (const row of ways) if (row.out) row.out -= 3600; writeFileSync(ours, JSON.stringify(ways), { mode: statSync(ours).mode })
  await moderate("unban", by); await sync("cat"); const shut = await mine("cat"), back = await moderate("undo", ban), at = `${tmp}/cat-data/communities.json`
  const alone = async () => { const open = await share("cat"); let state; for (let n = 0; n < 16 && state !== "ok"; n++) { await new Promise(ok => setTimeout(ok, 500)); state = (await mine("cat")).state } await open.off(); return state }
  const soon = await alone(), rows = JSON.parse(readFileSync(at)), mode = statSync(at).mode; rows.find(row => row.community === key).tried -= 3600; writeFileSync(at, JSON.stringify(rows), { mode })
  const later = await alone(); T("one that ended is asked again each hour, and goes on by itself", shut.state === "ended" && shut.removed === null && back.back === true && soon === "ended" && later === "ok", [shut, back, soon, later]) }

// Somebody who was really removed, without Ferry.
{ const eve = newKey(), link = await invited("Eve"), open = await sit(link, eve); await send(open, write(eve)); await open.ask("/talk")
  T("her line is open", (await open.ask(`/talk/${fine}`)).startsWith("HTTP/1.1 200")); await run("ann", "community-remove", key, "Eve", "--why", "Threats")
  T("her open line stops at once", no(await open.ask(`/talk/${fine}`)) && !/messages/.test(await open.ask("/talk")) && (await send(open, write(eve))) !== true); open.end()
  const l = await sit(link, eve), said = JSON.parse(l.seat), ban = said.removed?.decision
  T("she hears why, and nothing else", said.ended && said.in === false && said.removed.why === "Threats" && body(await l.ask("/talk")) === '{"ended":true}' && no(await l.ask(`/talk/${fine}`)), said)
  const one = await tell(l, note(eve, key, "appeal", ban)), two = await tell(l, note(eve, key, "appeal", ban)), other = await tell(l, note(eve, key, "report", fine)), vote = await tell(l, answers(eve, key, release, fine, "vote"))
  T("one appeal is heard, and nothing more from her", one.kept && two.no === "twice" && !other.kept && !vote.kept, [one, two, other, vote])
  const appeal = (await reports("ann")).appeals[0], closed = await run("ann", "community-dismiss", key, appeal.id); T("the host can leave it at that", closed.dismissed === 1 && (await reports("ann")).appeals.length === 0)
  T("and she hears that", JSON.parse(await prove(l, eve)).settled?.[0] === appeal.id)
  const thief = newKey(), m = await sit(link, thief); T("somebody else with her link only hears it's over", m.seat === '{"ended":true}' && (await tell(m, note(thief, key, "appeal", ban))).kept !== true, m.seat); m.end()
  await moderate("unban", eve.id); const late = await tell(l, note(eve, key, "report", nasty)); T("once she's only unbanned, she still can't report anything", late.no === "removed" && !(await reports("ann")).reports.some(r => r.reports.some(one => one.by === eve.id)), late); l.end() }

// A report that crosses with a hide can be made again.
{ const rude = await says("cat", "Rude"); await sync("cat"); await sync("ben"); await run("ben", "community-report", key, rude, "First"); const hid = (await moderate("hide", rude, "--release", release)).latest
  await sync("ben"); await moderate("undo", hid); await sync("ben"); const lost = (await reports("ben")).mine.find(r => r.of === rude), again = await run("ben", "community-report", key, rude, "Second"); await sync("ben")
  const heard = (await reports("ann")).reports.find(r => r.comment === rude); T("a report that missed can be made again", lost.state === "refused" && Boolean(again.id) && heard?.reports[0].say === "Second" && (await reports("ben")).mine.filter(r => r.of === rude).length === 1, [lost, again, heard])
  T("and one that arrived can't", /already/.test((await run("ben", "community-report", key, rude, "Third")).error)); await run("ann", "community-dismiss", key, rude) }

// The host hasn't read that far.
{ const end = (await run("cat", "comment", key, release, "", "They all leave", "--page", "1")).id; await sync("cat"); await sync("ben"); await run("ben", "community-report", key, end, "Spoiler"); await sync("ben")
  const find = async (...more) => (await run("ann", "community-reports", key, ...more)).reports?.find(r => r.comment === end), shut = await find(), open = await find("--reveal")
  T("a report covers what the host hasn't reached", shut?.covered === true && shut.say === null && shut.page === 1 && shut.place === null && open?.covered === false && open.say === "They all leave", [shut, open])
  await run("ann", "read", release, "--page", "1"); const now = await find(); T("until they've read it", now?.covered === false && now.say === "They all leave", now); await run("ann", "community-dismiss", key, end) }

// The host's list of reports is damaged.
{ const list = `${tmp}/ann-data/communities/${sha(key)}/notes.json`, good = readFileSync(list), mode = statSync(list).mode, on = await says("cat", "Still talking"); writeFileSync(list, "[noise", { mode }); await sync("cat")
  const some = await says("ben", "Me too"); const first = await sync("ben"), went = await sync("cat"); await run("ben", "community-report", key, on, "Hm"); await sync("ben"); const held = (await reports("ben")).mine.find(r => r.of === on)
  T("everybody goes on talking", first.state === "ok" && went.state === "ok" && (await comments("ben")).some(c => c.id === on) && (await comments("cat")).some(c => c.id === some), [first, went])
  T("the host hears about it, and nothing is written over", Boolean((await reports("ann")).error) && readFileSync(list, "utf8") === "[noise" && held.state === "waiting", held)
  writeFileSync(list, good, { mode }); const at = `${tmp}/ben-data/communities/${sha(key)}/notes.json`, rows = JSON.parse(readFileSync(at)), ours = statSync(at).mode; for (const row of rows) if (row.tried) row.tried -= 86400; writeFileSync(at, JSON.stringify(rows), { mode: ours })
  await sync("ben"); T("once it's mended, a report that waited arrives", (await reports("ann")).reports.some(r => r.comment === on)) }
// Everybody has the numbers of everybody's comments, so a report never takes one.
{ const numbers = who => { const at = `${tmp}/${who}-data/communities/${sha(key)}/talk`, all = readdirSync(at).filter(name => name.endsWith(".comment")).map(name => JSON.parse(JSON.parse(readFileSync(`${at}/${name}`)).body)); return Object.values(Object.groupBy(all, c => c.by)).map(some => some.map(c => c.number).sort((a, b) => a - b)) }
  const own = ["ben", "cat"].map(numbers); T("nobody can tell who reported something", (await reports("ben")).mine.length > 0 && (await reports("cat")).mine.length > 2 && own.every(all => all.filter(some => some.length > 1 && some.every((n, i) => n === i + 1)).length >= 2), own) }
// Removed twice over, and one of those is taken back.
{ const ben = (await members()).find(m => m.name === "Ben").by, first = (await moderate("ban", ben, "--why", "Too loud")).latest; await run("ann", "community-remove", key, "Ben", "--why", "Threats")
  const back = await moderate("undo", first); await sync("ben"); const out = await mine("ben"); T("taking back the first leaves the second", back.still === true && back.back === false && out.state === "ended" && out.removed.why === "Threats", [back, out])
  const both = await moderate("undo", out.removed.decision); await sync("ben"); T("and taking back both lets them in", both.still === false && both.back === true && (await mine("ben")).state === "ok", both) }
// The community itself ends, and nobody was removed.
await run("ann", "community-end", key); await sync("ben"); T("an end isn't a removal", (await mine("ben")).state === "ended" && (await mine("ben")).removed === null, await mine("ben"))
await ann.off()
done()
