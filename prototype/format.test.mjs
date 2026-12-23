// Do our programs write exactly what the format says, and nothing extra? If somebody adds a field and forgets the docs, this fails.
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { createServer } from "node:http"
import { once } from "node:events"
import { LISTS, REQUESTS, problems } from "./format.mjs"
import { pack, newKey, seal } from "./pack.mjs"
import { share } from "./library.mjs"
import { beacon } from "./news.mjs"
import { community, speaker } from "./community.mjs"
import { signed, sound } from "./ferry.js"
import { layer } from "./words.mjs"
import { claims, ferry } from "./swarm.mjs"

let bad = 0; const T = (name, found) => { bad += !!found.length; console.log((found.length ? "FAIL " : "ok   ") + name + (found.length ? ": " + found.slice(0, 3).join(", ") : "")) }
const dir = mkdtempSync(tmpdir() + "/ferry-"), key = newKey(), body = raw => JSON.parse(JSON.parse(raw).body), png = Buffer.from("\x89PNG\r\n\x1a\n", "latin1")
const print = pack(dir, key, { title: "The Last Ferry", number: 1, docks: ["https://dock.example"], pages: [{ bytes: png, type: "image/png", alt: "A ferry" }] }), release = body(readFileSync(`${dir}/f/${print}`))
const note = readFileSync(`${dir}/by/${key.id}.json`); share(dir, key, { name: "Shelf", number: 1, items: [{ from: key.id, release: print, title: "The Last Ferry", series: "The Last Ferry", label: "1", date: "2026-12-22" }] })
const b = await claims(), f = await ferry({ dir, beacon: b.url })
T("a notice matches the format", problems("latest", body(note))); T("a release matches", problems("release", release)); T("a shelf matches", problems("library", body(readFileSync(`${dir}/f/${body(readFileSync(`${dir}/by/${key.id}.json`)).list}`))))
T("a words layer matches", problems("words", body(seal(key, layer(key.id, print, "ja", "A translator", { [release.pages[0].print]: [] }))))); T("a claim matches", problems("claim", body(f.say("claim", print))))
T("a comment matches", problems("comment", body(speaker(key, key.id)("comment", { about: print, name: "Ana", say: "Hi", page: 1 })))); T("an answer matches", problems("rate", body(speaker(key, key.id)("rate", { about: "story", of: "x", answer: "loved" }))))
const caught = problems("release", { ...release, colour: "red", pages: [{ ...release.pages[0], bytes: "12" }], title: undefined }); T("the checker notices a new, a wrong and a missing field", caught.length === 3 ? [] : caught.concat("expected 3"))
T("every shape named in the format exists", Object.values(LISTS).flatMap(l => Object.values(l.fields)).map(([t]) => Array.isArray(t) ? t[0] : t.replace("?", "")).filter(t => !["text", "count", "key", "print", "web", "any", "picture"].includes(t) && !LISTS[t]))
const cases = JSON.parse(readFileSync(new URL("../spec/cases.json", import.meta.url))), opens = async raw => { try { const r = await signed(Buffer.from(raw), cases.by); return r.kind === "release" && sound(r.pages) } catch { return false } }
for (const [kind, want] of [["accept", true], ["refuse", false]]) T(`the web client agrees with the core on every list to ${kind}`, (await Promise.all(cases[kind].map(async ([why, raw]) => await opens(raw) === want ? [] : [why]))).flat())
// Every documented request, sent to the real program that should answer it.
const up = async s => { s.listen(0); await once(s, "listening"); return "http://localhost:" + s.address().port }, news = beacon(), owner = newKey(), rooms = community(owner)
const files = createServer((q, a) => { try { a.end(readFileSync(dir + q.url)) } catch { a.writeHead(404).end() } }); await f.carry(print, key.id, {})
const at = { dock: await up(files), ferry: f.url, beacon: b.url, news: await up(news.server), community: await up(rooms.server) }
const posts = { "/claim/PRINT": () => f.say("claim", print), "/leave/PRINT": () => f.say("leave", print), news: () => readFileSync(`${dir}/by/${key.id}.json`), community: () => speaker(owner, owner.id)("wish", { work: "Night Garden" }) }, lost = []
for (const [method, path, who] of REQUESTS) for (const w of who.split(", ")) {
  if (w === "private line") continue // ferry/line.test.mjs asks for it, on a real one
  const real = path.replace(/^\/f\/PRINT/, "/f/" + release.pages[0].print).replaceAll("PRINT", print).replaceAll("KEY", key.id), stop = new AbortController
  const r = await fetch(at[w] + real, { method, body: method === "POST" ? (posts[path] ?? posts[w])() : undefined, signal: stop.signal }); if (!r.ok) lost.push(`${method} ${path} on ${w} gave ${r.status}`); stop.abort()
}
T("every documented request is answered by the real programs", lost); for (const s of [files, news.server, rooms.server]) { s.close(); s.closeAllConnections() }
f.stop(); b.stop(); rmSync(dir, { recursive: true }); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
