// Do wishes, ratings and bans behave, and how fast is a ban? node community.test.mjs
import { once } from "node:events"
import http from "node:http"
import { community, speaker, gather, WISH } from "./community.mjs"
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
T("new members can't rate straight away", (await why(c.hear(crowd[0].say("rate", { about: "story", of: "x", stars: 5 })))).includes("few days")); clock += 4 * DAY
for (const [i, p] of crowd.entries()) await c.hear(p.say("rate", { about: "story", of: "Paper Fox", stars: i < 5 ? 5 : 2 }))
await c.hear(crowd[5].say("rate", { about: "release", of: "b".repeat(64), stars: 1 }))
T("the story and the release are rated apart", c.score("story", "Paper Fox").stars === 4.5 && c.score("release", "b".repeat(64)).votes === 1)
T("fewer than five votes shows no score", c.score("release", "b".repeat(64)).stars === undefined)
await c.hear(crowd[5].say("rate", { about: "story", of: "Paper Fox", stars: 5 })); T("changing your mind replaces your vote", c.score("story", "Paper Fox").votes === 6 && c.score("story", "Paper Fox").stars === 5)

// Bans
await c.hear(boss("role", { who: ana.id, role: "moderator" })); const guest = await person(ana.say), last = crowd[4].say("wish", { work: "Late" })
T("a member can't ban, and a moderator can't ban the owner", !!await why(c.hear(ben.say("ban", { who: cat.id }))) && !!await why(c.hear(ana.say("ban", { who: own.id }))))
await c.hear(ana.say("ban", { who: crowd[4].id, why: "spam" })); T("a message signed before the ban is refused after it", (await why(c.hear(last))) === "Banned here")
T("their votes go with them", c.score("story", "Paper Fox").votes === 5); T("they can't be invited back by a member", (await why(c.hear(ben.say("invite", { who: crowd[4].id })))) === "Banned here")
await c.hear(boss("ban", { who: ana.id })); T("banning a moderator leaves the people they invited", c.people.has(guest.id) && !c.people.has(ana.id))
const again = ben.say("wish", { work: "Tide" }); await c.hear(again); T("the same message can't be played twice", (await why(c.hear(again))) === "Already heard")
T("a message for another community is refused", (await why(c.hear(speaker(own, "elsewhere")("wish", { work: "x" })))).includes("another"))

// Totals between beacons
const other = newKey(), o = community(other), os = speaker(other, other.id); await o.hear(os("wish", { work: "Tide" }))
const fake = newKey(), f = community(fake), all = await gather([c.totals(), o.totals(), f.totals()], new Set([own.id, other.id]))
T("beacons share totals, side by side, from communities they trust", all.get("Tide").length === 2 && !c.totals().includes(ben.id))

// How fast is a ban, with 1,000 apps listening?
c.server.listen(0, "127.0.0.1"); await once(c.server, "listening"); const port = c.server.address().port, agent = new http.Agent({ maxSockets: 2000 }), N = 1000; let heard = 0, done; const allHeard = new Promise(r => done = r)
for (let i = 0; i < N; i += 100) await Promise.all(Array.from({ length: 100 }, () => new Promise(ok => http.get({ port, agent }, r => { r.on("data", d => { if (`${d}`.includes(guest.id) && ++heard === N) done() }); ok() }))))
const t = performance.now(); await c.hear(boss("ban", { who: guest.id, why: "test" })); const local = performance.now() - t; await allHeard; const told = performance.now() - t
T("a ban works at once, and 1,000 listening apps hear about it", heard === N, `${local.toFixed(0)} ms here, ${told.toFixed(0)} ms for all ${N}`)
const votes = Array.from({ length: 5000 }, (_, i) => ben.say("rate", { about: "story", of: "s" + i, stars: 4 })), t2 = performance.now(); for (const v of votes) await c.hear(v); console.log(`rate: ${Math.round(5000 / (performance.now() - t2) * 1000)} signed votes a second, one at a time, on one core. ${Buffer.byteLength(votes[0])} bytes each`)
c.server.close(); c.server.closeAllConnections(); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
