// A community that treats people fairly: removing one never hurts another, and what isn't kept says why.
// node ferry/fair.test.mjs
import { readFileSync, readdirSync, writeFileSync } from "node:fs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, sha } from "../prototype/pack.mjs"
import { T, body, done, no, people, prove, run, send, share, sit as sits, tell, tmp, words } from "./talked.mjs"

const jpg = readFileSync(new URL("./page.jpg", import.meta.url))
people("ann", "ben", "pat")
writeFileSync(`${tmp}/ann/Night Garden - Chapter 1.cbz`, zip([["1.jpg", jpg]]))
await run("ann", "look"); const { release } = (await run("ann", "shelf")).works[0]
let ann = await share("ann"); const port = ann.port, at = `127.0.0.1:${port}`
const key = (await run("ann", "community", "Night Garden")).community, two = (await run("ann", "community", "Two")).community
const invited = async (name, community = key) => (await run("ann", "community-invite", community, name, "--at", at)).link
const sit = (...who) => sits(at, ...who), write = (who, more = {}, to = key) => words(who, to, release, more)
const members = async () => (await run("ann", "community-members", key)).members, remove = who => run("ann", "community-remove", key, who)
const moderate = (action, target, ...more) => run("ann", "moderate", key, action, target, ...more)
const comments = async (who, ...more) => (await run(who, "comments", key, release, "--reveal", ...more)).comments, sync = async who => (await run(who, "community-sync")).synced?.[0]
const talk = `${tmp}/ann-data/communities/${sha(key)}/talk`, kept = () => readdirSync(talk).filter(n => n.endsWith(".comment"))

// Somebody who was let back in, and somebody else with the name they used to have.
{ const first = newKey(), second = newKey(), ends = async l => (await l).end()
  await ends(sit(await invited("Ned"), first)); await remove("Ned"); await moderate("unban", first.id)
  const back = await invited("Ned B"); await ends(sit(back, first)); const said = write(first, { say: "I'm back" }), l = await sit(back, first); await send(l, said); l.end()
  await ends(sit(await invited("Ned"), second)); await remove("Ned"); await remove("Ned")
  T("removing somebody twice never removes whoever had that name before", (await members()).some(m => m.name === "Ned B" && m.joined) && (await comments("ann")).some(c => c.id === said[0]), await members()) }

// Somebody else uses Pat's link first.
const thief = newKey(), link = await invited("Pat"), stolen = await sit(link, thief), lie = write(thief, { say: "I'm Pat" }); await send(stolen, lie)
T("the real person hears that it's used", /used/.test((await run("pat", "community-join", link, "Pat")).error))
const real = await run("pat", "community-join", await invited("Pat"), "Pat"), pats = await run("pat", "comment", key, release, "", "I'm the real one"); await sync("pat")
T("and another link lets them in", real.community === key && (await comments("ann")).some(c => c.id === pats.id), real)
const both = (await members()).filter(m => m.name === "Pat"), bad = both.find(m => m.by === thief.id), good = both.find(m => m.by !== thief.id)
T("the host sees two people with one name", both.length === 2 && both.every(m => m.twice && m.joined && m.id && m.since > 1e9) && bad?.id !== good?.id, both)
T("nothing in the list lets anybody in", !both.some(m => JSON.stringify(m).includes(JSON.parse(readFileSync(`${tmp}/ann-data/members.json`, "utf8")).members?.[0]?.key ?? "no key")))
{ const which = await remove("Pat"); T("the name alone asks which one", /which/.test(which.error) && (await members()).filter(m => m.name === "Pat").length === 2, which)
  T("so does another link", /which/.test((await run("ann", "community-invite", key, "Pat", "--at", at)).error)) }
{ const own = await run("ann", "community-invite", key, good?.id ?? "", "--at", at), l = await sit(own.link ?? link, thief); T("a link for one member's id fits nobody else", own.name === "Pat" && /"in":false/.test(l.seat), [own, l.seat]); l.end() }
const went = await remove(bad?.id ?? "")
T("the id removes only the thief", went.removed === "Pat" && went.by === thief.id && went.unused === 0 && no(await stolen.ask(`/talk/${pats.id}`)), went); stolen.end()
{ const seen = await comments("ann"), left = (await members()).filter(m => m.name === "Pat")
  T("and hides only what they said", !seen.some(c => c.id === lie[0]) && seen.some(c => c.id === pats.id), seen)
  T("then the name is enough again", left.length === 1 && left[0].joined && !left[0].twice && (await sync("pat")).state === "ok", left) }

// One line, and two invitations.
{ const both = newKey(), one = await invited("Mia"), other = await invited("Mia", two), l = await sit(one, both), said = write(both); await send(l, said)
  const s = await sit(other, both); s.end(); await l.ask("/talk"); T("a member reads what they were told about", (await l.ask(`/talk/${said[0]}`)).startsWith("HTTP/1.1 200"))
  await remove("Mia"); await l.show(other); await prove(l, both)
  T("another invitation never opens the last one's talk", no(await l.ask(`/talk/${said[0]}`))); l.end() }

// Banned with `moderate`, and not removed.
{ const ivy = newKey(), way = await invited("Ivy"), l = await sit(way, ivy), said = write(ivy), there = () => kept().some(n => n.includes(said[0])); await send(l, said); await l.ask("/talk")
  await moderate("ban", ivy.id)
  const hears = async l => JSON.parse(body(await l.ask("/talk"))), only = s => s.messages?.join() === said[0] && s.decisions.length > 0, shut = no(await l.ask(`/talk/${pats.id}`)), then = await hears(l)
  T("a ban stops an open line from reading", shut && only(then) && no(await l.ask(`/talk/${pats.id}`)), then); l.end()
  const again = await sit(way, ivy), told = await hears(again)
  T("sitting down again, they only hear what was decided and their own words", only(told) && !no(await again.ask(`/talk/${told.decisions?.at(-1)}`)) && no(await again.ask(`/talk/${pats.id}`)), told)
  T("and nothing more of theirs is kept", (await tell(again, write(ivy))).no === "removed"); again.end()
  await comments("ann"); const zoe = newKey(), room = await sit(await invited("Zoe"), zoe); await send(room, write(zoe)); room.end()
  T("what they said takes up no room", !there() && !(await comments("ann")).some(c => c.id === said[0]))
  T("a reviewer still sees it", (await comments("ann", "--review")).some(c => c.id === said[0] && c.state === "hidden"))
  await moderate("unban", ivy.id); const now = await comments("ann"); T("and it comes back with them", now.some(c => c.id === said[0]) && there(), now) }

// Another link, asked for while the last one is being used.
{ const link = name => run("ann", "community-invite", key, name, "--at", at, "--again"), dee = newKey(), old = await link("Dee"), now = await link(old.id)
  T("asking again ends the link nobody used", now.name === "Dee" && now.id !== old.id && (await members()).filter(m => m.name === "Dee").map(m => m.id).join() === now.id, [old, now])
  const l = await sit(now.link, dee), said = write(dee); await send(l, said); const more = await link(now.id), still = await tell(l, write(dee)); l.end()
  T("whoever joined meanwhile stays, and has another way in", more.id === dee.id && still.kept === true && (await comments("ann")).some(c => c.id === said[0] && c.name === "Eve"), [more, still]) }

// What the app sends: no name, and one text for each draft.
{ const plain = (await run("ann", "communities")).communities.find(c => c.community === key), say = (...more) => run("ann", "comment", key, release, "", "Only once", ...more)
  const all = await Promise.all([1, 2, 3].map(() => say("--once", "none Only once"))), again = await say("--once", "none Only once"), same = (await comments("ann")).filter(c => c.say === "Only once")
  T("a slow send pressed twice is said once", same.length === 1 && [...all, again].every(a => a.id === same[0].id), [all, again])
  T("a host who never chose a name has one", plain.as === "Night Garden" && same[0]?.name === plain.as, plain)
  T("nothing hidden goes in", /nobody can see/.test((await run("ann", "comment", key, release, "", "H\u200bi")).error)) }

// Comments the host doesn't keep.
await run("ben", "community-join", await invited("Ben"), "Ben")
await run("ann", "rules", key, "--preset", "lively", "--off")
const refusals = () => ann.said().match(/wasn't kept/g)?.length ?? 0, before = refusals()
// Ben's Ferry hasn't heard yet that comments are off.
const some = []; for (const say of ["One", "Two", "Three"]) some.push((await run("ben", "comment", key, release, "", say)).id)
const first = await sync("ben"), list = (await run("ben", "communities")).communities[0], rows = (await comments("ben")).filter(c => some.includes(c.id))
T("the state is fine and says three weren't kept", first.state === "ok" && first.sent === 0 && first.refused === 3 && list.waiting === 0 && list.refused === 3, [first, list])
T("each one says why, in words", rows.length === 3 && rows.every(c => c.sent === false && c.refused === "Comments are off in this community just now" && c.later === true), rows)
await sync("ben"); await sync("ben")
T("they aren't sent again each time", refusals() - before === 1, refusals() - before)
await run("ben", "respond", key, release, some[0], "retract"); await sync("ben")
T("the writer can take one back", (await run("ben", "communities")).communities[0].refused === 2 && !(await comments("ben")).some(c => c.id === some[0]))
await run("ann", "rules", key, "--preset", "lively"); const on = await sync("ben")
T("once comments are on again the rest go", on.sent === 2 && on.refused === 0 && (await comments("ben")).filter(c => some.includes(c.id)).every(c => c.sent && c.refused === null), on)
T("and never the one that was taken back", !kept().some(n => n.includes(some[0])) && (await comments("ann")).filter(c => some.includes(c.id)).length === 2)
{ const l = await sit(await invited("Sly"), newKey()); T("the host says why in one word", (await tell(l, write(newKey()))).no === "wrong"); l.end() }

// Banned, and let back in.
{ const ben = (await comments("ann")).find(c => c.id === some[1]).by, late = await run("ben", "comment", key, release, "", "Before I heard"); await moderate("ban", ben)
  const out = await sync("ben"), list = (await run("ben", "communities")).communities[0], tries = await run("ben", "comment", key, release, "", "Let me in")
  T("somebody who's banned hears it, and can't write", out.state === "ok" && list.state === "ok" && /You were removed/.test(tries.error), [out, list, tries])
  await moderate("unban", ben); const news = await run("ann", "comment", key, release, "", "Welcome back")
  // An open Ferry swaps after five seconds, and then each minute. It hears the decision first, and sends what waited the next time.
  const alone = async (who, id) => { const open = await share("ben"); let there = false; for (let n = 0; n < 40 && !there; n++) { await new Promise(ok => setTimeout(ok, 500)); there = (await comments(who)).some(c => c.id === id) } await open.off(); return there }
  const heard = await alone("ben", news.id), sent = await alone("ann", late.id)
  T("once they're let back in it all goes on by itself", heard && sent, [heard, sent]) }

// Taken back before the host ever heard it.
await ann.off()
const slip = await run("ben", "comment", key, release, "", "A slip"), undo = await run("ben", "respond", key, release, slip.id, "retract"), files = kept().length
{ const one = (await run("ben", "communities")).communities[0]; T("a slip that was never sent doesn't wait", one.waiting === 0, one) }
ann = await share("ann", port); const quiet = await sync("ben")
T("the host never hears it, or that it was taken back", quiet.state === "ok" && quiet.sent === 0 && kept().length === files && ![slip.id, undo.id].some(id => kept().some(n => n.includes(id))), quiet)

// A community with no room left. Each line says what a message is, so the files can be empty.
{ const at = `${tmp}/ann-data/communities/${sha(two)}/talk`, who = newKey(), about = sha("somewhere else"); let all = ""
  for (let n = 0; n < 12288; n++) { const id = sha(`filler ${n}`), says = `${id} ${about} ${who.id} ${n + 1} says -`; writeFileSync(`${at}/${about}-${id}.comment`, ""); all += `\n${says} ${sha(says)}\n` }
  writeFileSync(`${at}/kept.txt`, all); const full = await run("ann", "comment", two, release, "Ann", "One more")
  T("the host's own words count, and it says when there's no room", /This community is full/.test(full.error), full) }
await ann.off()
done()
