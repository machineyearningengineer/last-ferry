// Stop the real scanner and publisher between durable batches. Vary the cut points with FERRY_SEED.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawn, spawnSync, execFileSync } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { setTimeout as pause } from "node:timers/promises"
import { visit } from "../prototype/library.mjs"
import { zip } from "../prototype/onefile.mjs"
import { own, keyOf, invite } from "./invited.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const seed = Number(process.env.FERRY_SEED ?? 1367)
assert(Number.isSafeInteger(seed) && seed >= 0)
const tmp = mkdtempSync(tmpdir() + "/ferry-cut-"), folder = tmp + "/books", data = tmp + "/index"
const args = [folder, "--data", data], total = 1200
const run = (...command) => JSON.parse(execFileSync(ferry, [...command, ...args, "--json"], { timeout: 60000 }))
const files = new Map()
function add(i) {
  const series = folder + "/Collection " + (i % 30)
  mkdirSync(series, { recursive: true })
  const path = series + "/Chapter " + i + ".cbz"
  const png = Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.from(String(i))])
  const book = zip([["1.png", png], ["2.png", Buffer.concat([png, Buffer.from("b")])]])
  files.set(path, book)
  writeFileSync(path, book)
}
let active
async function stop() {
  if (!active) return
  const { child, done } = active
  active = null
  child.kill("SIGKILL")
  const [, signal] = await done
  assert.equal(signal, "SIGKILL", "process finished before the intended interruption")
}
function start(...command) {
  const child = spawn(ferry, [...command, ...args], { stdio: ["ignore", "pipe", "pipe"] })
  active = { child, done: once(child, "close") }
  return child
}
async function until(child, check) {
  const end = Date.now() + 60000
  while (child.exitCode === null && child.signalCode === null && Date.now() < end) {
    const value = check()
    if (value) return value
    await pause(3)
  }
  throw Error("Missed checkpoint, FERRY_SEED=" + seed)
}
function inspect(fn) {
  const file = readdirSync(data).find(x => /^[0-9a-f]+-.*\.db$/.test(x))
  const db = new DatabaseSync(data + "/" + file, { readOnly: true, timeout: 1000 })
  try { return fn(db) } finally { db.close() }
}
const published = () => inspect(db => db.prepare("select value from own where name='library'").get().value)
const counts = () => inspect(db => db.prepare("select (select works from total) as indexed, (select count(*) from signed) as signed").get())
try {
  add(0)
  run("look")
  const original = published()
  const first = run("series").series[0].first
  run("read", first, "--page", "1")
  for (let i = 1; i < total; i++) add(i)
  for (const [phase, threshold] of [["indexed", 100 + seed % 450], ["signed", 64 + (seed * 53) % 550]]) {
    const child = start("look")
    await until(child, () => counts()[phase] >= threshold)
    await stop()
    const cut = counts()
    console.log(`seed ${seed}, ${phase} threshold ${threshold}, stopped at ${cut.indexed} indexed, ${cut.signed} signed`)
    assert(cut[phase] >= threshold && cut[phase] < total)
    if (phase === "indexed") {
      renameSync(folder, folder + "-away")
      try {
        const offline = spawnSync(ferry, ["share", "--port", "0", "--json", ...args], { timeout: 10000 })
        assert.equal(offline.status, 2)
        assert.match(offline.stdout + offline.stderr, /didn't finish/)
        console.log("ok  an unplugged restart can't publish interrupted batches")
      } finally { renameSync(folder + "-away", folder) }
    }
    assert.equal(published(), original)
    assert.equal(inspect(db => db.prepare("pragma integrity_check").get().integrity_check), "ok")
    console.log("ok  the previous published list survived interruption during " + (phase === "indexed" ? "indexing" : "publication"))
  }
  assert.equal(run("look").missed, 0)
  assert.equal(counts().signed, total)
  const latest = published()
  assert.notEqual(latest, original)
  run("look")
  assert.equal(published(), latest)
  const resumed = run("reading").series[0].now
  assert.equal(resumed.release, first)
  assert.equal(resumed.page, 1)
  for (const [path, bytes] of files) assert(readFileSync(path).equals(bytes))
  console.log("ok  restart kept the saved page, all source bytes and a stable new list")
  const child = start("share", "--port", "0")
  let out = ""
  for (const stream of [child.stdout, child.stderr]) stream.on("data", b => out += b)
  const address = await until(child, () => own(out))
  const link = await invite(ferry, folder, data, new URL(address).host)
  const shelf = await visit(address, keyOf(link))
  assert.equal(shelf.items.length, total)
  assert.equal(new Set(shelf.items.map(item => item.title)).size, total)
  console.log("ok  an independent reader verified the complete published shelf")
} finally {
  try { await stop() } finally { rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) }
}
