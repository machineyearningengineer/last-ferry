// Do wishes, ratings and bans behave, and how fast is a ban? node community.test.mjs
import { once } from "node:events"
import http from "node:http"
import { community, speaker, gather, pass, WISH, COMMENT } from "./community.mjs"
import { newKey } from "./pack.mjs"

let bad = 0, clock = 1e12; const DAY = 864e5
const T = (name, ok, note = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + name + (note ? ` (${note})` : "")) }
const why = p => p.then(() => "", e => e.message)
const own = newKey(), c = community(own, { now: () => clock }), boss = speaker(own, c === null ? "" : own.id)
const person = async (by = boss) => { const k = newKey(); await c.hear(by("invite", { who: k.id })); return { id: k.id, say: speaker(k, own.id) } }
const [ana, ben, cat] = [await person(), await person(), await person()]

await c.hear(ana.say("wish", { work: "Night Garden" })); await c.hear(ben.say("wish", { work: "Night Garden" })); await c.hear(ben.say("wish", { work: "Night Garden" }))
T("asking twice counts once", c.wish("Night Garden").votes.size === 2)
await c.hear(cat.say("claim", { work: "Night Garden" })); T("a claimed wish can't be claimed again", (await why(c.hear(ana.say("claim", { work: "Night Garden" })))).includes("already claimed"))
clock += 31 * DAY; T("an abandoned claim frees itself", c.wish("Night Garden").state === "open")
await c.hear(cat.say("claim", { work: "Night Garden" })); T("nobody else can finish it for them", !!await why(c.hear(ana.say("fill", { work: "Night Garden", release: "a".repeat(64) }))))
await c.hear(cat.say("fill", { work: "Night Garden", release: "a".repeat(64) })); T("a filled wish is finished for good", c.wish("Night Garden").state === "filled" && !!await why(c.hear(ana.say("wish", { work: "Night Garden" }))))
await c.hear(ana.say("wish", { work: "Low Tide" })); clock += 91 * DAY; T("a wish nobody renews runs out", c.wish("Low Tide").state === "expired")
T("every way out of a wish leads to a known state", Object.values(WISH).every(x => Object.values(x).every(s => s in WISH)))

const crowd = []; for (let i = 0; i < 6; i++) crowd.push(await person())
T("new members can't rate straight away", (await why(c.hear(crowd[0].say("rate", { about: "story", of: "x", answer: "loved" })))).includes("few days")); clock += 4 * DAY
for (const [i, p] of crowd.entries()) await c.hear(p.say("rate", { about: "story", of: "Paper Fox", answer: i < 3 ? "loved" : i < 5 ? "liked" : "no" }))
await c.hear(crowd[5].say("rate", { about: "release", of: "b".repeat(64), answer: "missing" }))
T("the story and the release are rated apart", c.score("story", "Paper Fox").liked === 83 && c.score("story", "Paper Fox").loved === 50 && c.score("release", "b".repeat(64)).votes === 1)
T("fewer than five votes shows no score", c.score("release", "b".repeat(64)).good === undefined && !c.score("release", "b".repeat(64)).faults)
await c.hear(crowd[4].say("rate", { about: "release", of: "b".repeat(64), answer: "missing" })); T("two people reporting the same fault is enough to show it", c.score("release", "b".repeat(64)).faults.join() === "missing")
await c.hear(crowd[5].say("rate", { about: "story", of: "Paper Fox", answer: "liked" })); T("changing your mind replaces your vote", c.score("story", "Paper Fox").votes === 6 && c.score("story", "Paper Fox").liked === 100)

// Bans
await c.hear(boss("role", { who: ana.id, role: "moderator" })); const guest = await person(ana.say), last = crowd[4].say("wish", { work: "Late" })
T("a member can't ban, and a moderator can't ban the owner", !!await why(c.hear(ben.say("ban", { who: cat.id }))) && !!await why(c.hear(ana.say("ban", { who: own.id }))))
await c.hear(ana.say("ban", { who: crowd[4].id, why: "spam" })); T("a message signed before the ban is refused after it", (await why(c.hear(last))) === "Banned here")
T("their votes go with them", c.score("story", "Paper Fox").votes === 5); T("they can't be invited back by a member", (await why(c.hear(ben.say("invite", { who: crowd[4].id })))) === "Banned here")
await c.hear(boss("ban", { who: ana.id })); T("banning a moderator leaves the people they invited", c.people.has(guest.id) && !c.people.has(ana.id))
const again = ben.say("wish", { work: "Tide" }); await c.hear(again); T("the same message can't be played twice", (await why(c.hear(again))) === "Already heard")
T("a message for another community is refused", (await why(c.hear(speaker(own, "elsewhere")("wish", { work: "x" })))).includes("another"))

// Comments
const R = "c".repeat(64), open = community(newKey(), { door: "open", now: () => clock }), key2 = newKey(), stranger = speaker(key2, JSON.parse(JSON.parse(open.totals()).body).by), O = JSON.parse(JSON.parse(open.totals()).body).by
const id1 = await open.hear(stranger("comment", { about: R, name: "Ana", say: "That last page!" })); T("anyone can comment with an open door, and the first one waits", open.about(R).comments[0].state === "waiting" && !open.about(R).comments[0].raw)
const keyed = newKey(), room = community(keyed, { door: "open", now: () => clock }), mod = speaker(keyed, keyed.id), p1 = newKey(), v1 = speaker(p1, keyed.id), first = await room.hear(v1("comment", { about: R, name: "Ana", say: "Hello" }))
await room.hear(mod("show", { comment: first })); const second = await room.hear(v1("comment", { about: R, name: "Ana", say: "Hello again", page: 3, reply: first })); T("once one is approved, the next shows at once", room.about(R).comments.every(x => x.state === "shown"))
T("a stranger can't take yours back or hide it", !!await why(room.hear(speaker(newKey(), keyed.id)("takeback", { comment: first }))) && !!await why(room.hear(speaker(newKey(), keyed.id)("hide", { comment: first }))))
await room.hear(v1("takeback", { comment: first })); T("taking a comment back deletes the words and keeps its place", room.about(R).comments[0].state === "gone" && !JSON.stringify(room.about(R)).includes('"Hello\\"') && room.about(R).comments.length === 2)
const flood = []; for (let i = 0; i < 8; i++) flood.push(await why(room.hear(v1("comment", { about: R, name: "Ana", say: "x" + i })))); T("posting too fast is slowed down", flood.filter(x => x.startsWith("Slow")).length >= 2)
await room.hear(mod("ban", { who: p1.id })); T("a ban hides all their comments", room.about(R).comments.every(x => x.state === "gone"))
T("every way out of a comment leads to a known state", Object.values(COMMENT).every(x => Object.values(x).every(s => s in COMMENT)))
// A website that vouches for its own signed-in people
const site = newKey(), club = newKey(), gate = community(club, { door: "pass", sites: new Set([site.id]), now: () => clock }), fan = newKey(), f1 = speaker(fan, club.id), note = { about: R, name: "Fan", say: "Hi" }
T("without a pass you can't get in", (await why(gate.hear(f1("comment", note)))) === "Members only"); T("a pass from a website we don't know is refused", !!await why(gate.hear(f1("comment", { ...note, pass: pass(newKey(), fan.id, club.id, clock + 1000) }))))
T("somebody else's pass, or an old one, is refused", !!await why(gate.hear(f1("comment", { ...note, pass: pass(site, newKey().id, club.id, clock + 1000) }))) && !!await why(gate.hear(f1("comment", { ...note, pass: pass(site, fan.id, club.id, clock - 1) }))))
await gate.hear(f1("comment", { ...note, pass: pass(site, fan.id, club.id, clock + 1000) })); T("the website's own members comment straight away", gate.about(R).comments[0].state === "shown")
{ gate.server.listen(0, "127.0.0.1"); await once(gate.server, "listening"); const at = "http://127.0.0.1:" + gate.server.address().port, { thread } = await import("./comments.js"), t = await thread(at, R), r = await fetch(`${at}/about/${R}`)
  T("another website reads the same thread, and checks who wrote it", t.comments[0].say === "Hi" && t.comments[0].by === fan.id && r.headers.get("access-control-allow-origin") === "*")
  const real = globalThis.fetch; globalThis.fetch = async (...a) => { const x = await (await real(...a)).json(); x.comments[0].raw = x.comments[0].raw.replace("Hi", "No"); return new Response(JSON.stringify(x)) }; T("a comment changed by the server is left out", (await thread(at, R)).comments.length === 0); globalThis.fetch = real; gate.server.close(); gate.server.closeAllConnections() }

// Totals between beacons
const other = newKey(), o = community(other), os = speaker(other, other.id); await o.hear(os("wish", { work: "Tide" }))
const fake = newKey(), f = community(fake), all = await gather([c.totals(), o.totals(), f.totals()], new Set([own.id, other.id]))
T("beacons share totals, side by side, from communities they trust", all.get("Tide").length === 2 && !c.totals().includes(ben.id))

// How fast is a ban, with 1,000 apps listening?
c.server.listen(0, "127.0.0.1"); await once(c.server, "listening"); const port = c.server.address().port, agent = new http.Agent({ maxSockets: 2000 }), N = 1000; let heard = 0, done; const allHeard = new Promise(r => done = r)
for (let i = 0; i < N; i += 100) await Promise.all(Array.from({ length: 100 }, () => new Promise(ok => http.get({ port, agent }, r => { r.on("data", d => { if (`${d}`.includes(guest.id) && ++heard === N) done() }); ok() }))))
const t = performance.now(); await c.hear(boss("ban", { who: guest.id, why: "test" })); const local = performance.now() - t; await allHeard; const told = performance.now() - t
T("a ban works at once, and 1,000 listening apps hear about it", heard === N, `${local.toFixed(0)} ms here, ${told.toFixed(0)} ms for all ${N}`)
const votes = Array.from({ length: 5000 }, (_, i) => ben.say("rate", { about: "story", of: "s" + i, answer: "liked" })), t2 = performance.now(); for (const v of votes) await c.hear(v); console.log(`rate: ${Math.round(5000 / (performance.now() - t2) * 1000)} signed votes a second, one at a time, on one core. ${Buffer.byteLength(votes[0])} bytes each`)
c.server.close(); c.server.closeAllConnections(); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
