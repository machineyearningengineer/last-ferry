// What you keep is yours: it reaches your own devices, and nobody you share with can find any of it. node ferry/keep.test.mjs
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync, readdirSync, readFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited, near } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-keep-"), stops = []
const { check: T, exit } = reporter()
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const picture = png(2000), ferry = command(FERRY, tmp, true), SECRET = "a heron at the window", QUOTE = "nobody saw the boat"
// As each is written down, so a page's random letters can't spell one by chance.
const KEPT = [SECRET, QUOTE, "[1111,2222]", '"jot"', '"jotted"'], found = text => KEPT.filter(one => text.includes(one))
for (const who of ["desk", "tablet", "guest"]) mkdirSync(`${tmp}/${who}/Low Tide`, { recursive: true })
writeFileSync(`${tmp}/desk/Low Tide/Chapter 1.cbz`, zip([1, 2, 3].map(n => [`${n}.png`, picture()])))
await ferry("desk", "look")
const release = (await ferry("desk", "shelf")).is.works[0].release
await ferry("desk", "note", release, "--page", "2", "--note", SECRET)
await ferry("desk", "note", release, "--page", "3", "--quote", QUOTE, "--boxes", "100 100 900 200")
await ferry("desk", "note", release, "--page", "3", "--line", "1111 2222 3333 4444")
await ferry("desk", "mark", release, "--whole")

{ // A file with all of it in, so the search below is known to find each one.
  await ferry("desk", "export", `${tmp}/all.json`)
  T("the search finds each one where it's written down", found(readFileSync(`${tmp}/all.json`, "utf8")).length === KEPT.length, found(readFileSync(`${tmp}/all.json`, "utf8")).join(", ")) }

const p = spawn(FERRY, ["share", `${tmp}/desk`, "--network", "--port", "0", "--data", `${tmp}/desk-data`])
stops.push(() => p.kill("SIGKILL"))
const link = await invited(FERRY, p, `${tmp}/desk`, `${tmp}/desk-data`)
{ // Everything a guest can reach, by going wherever each answer points.
  const base = near(link).replace(/\/$/, ""), seen = new Map(), next = ["/", "/key", "/works", "/about", `/f/${release}`, "/notes", "/api/notes", "/marks"]
  while (next.length && seen.size < 200) {
    const path = next.shift()
    if (seen.has(path)) continue
    const r = await fetch(base + path).catch(() => null), body = r ? Buffer.from(await r.arrayBuffer()).toString("latin1") : ""
    seen.set(path, { status: r?.status, body })
    for (const print of body.match(/\b[0-9a-f]{64}\b/g) ?? []) next.push(`/f/${print}`)
    for (const [, at] of body.matchAll(/(?:href|src)="(\/?[\w./-]+)"/g)) next.push("/" + at.replace(/^\//, ""))
  }
  const good = [...seen].filter(([, r]) => r.status === 200), all = good.map(([, r]) => r.body).join("\n")
  T("a guest can read the comic", good.some(([at]) => at === `/f/${release}`), [...seen].map(([at, r]) => `${r.status} ${at.slice(0, 20)}`).join(", "))
  T("and finds no note, highlight, drawing or star", !found(all).length, found(all).join(", "))
}
{ await ferry("guest", "copy", link)
  const notes = (await ferry("guest", "notes")).is.notes, marks = (await ferry("guest", "marks")).is.marks
  T("somebody who copies your shelf gets none of it either", (await ferry("guest", "shelf")).is.works.length === 1 && notes.length === 0 && marks.length === 0) }
{ writeFileSync(`${tmp}/tablet/Low Tide/Chapter 1.cbz`, readFileSync(`${tmp}/desk/Low Tide/Chapter 1.cbz`)); await ferry("tablet", "look")
  await ferry("tablet", "join", (await ferry("desk", "pair")).is.link); await ferry("tablet", "sync")
  const { notes } = (await ferry("tablet", "notes")).is
  T("your own tablet has all three, and the star", notes.length === 3 && notes.some(n => n.note === SECRET) && notes.some(n => n.quote === QUOTE) && (await ferry("tablet", "marks")).is.marks[0]?.page === null, JSON.stringify(notes))
  const mine = notes.find(n => n.note === SECRET)
  await ferry("tablet", "note", mine.release, "--id", mine.id, "--off"); await ferry("tablet", "sync")
  T("and what you take away there is gone here", (await ferry("desk", "notes")).is.notes.length === 2) }
exit()
