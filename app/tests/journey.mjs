// Apple Silicon Mac, Xcode and an installed iPhone simulator runtime:
// cargo build --release -p ferry
// cargo build --release -p ferry-door --target aarch64-apple-ios-sim
// node app/tests/journey.mjs
// No UI or existing device. The runner calls the same local C bridge as the app.
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { fileURLToPath } from "node:url"
import { crc32, deflateSync } from "node:zlib"
import { keyOf, own } from "../../ferry/invited.mjs"
import { zip } from "../../prototype/onefile.mjs"
import { link as portable, webLink } from "../../prototype/link.mjs"
import { newKey, sha } from "../../prototype/pack.mjs"

const root = fileURLToPath(new URL("../../", import.meta.url))
const ferry = join(root, "target/release/ferry")
const dir = mkdtempSync(join(tmpdir(), "ferry-journey-"))
const folder = join(dir, "publisher"), data = join(dir, "publisher-data"), runner = join(dir, "runner")
const env = { ...process.env, HOME: dir }
let device, publisher
function check(ok, step) { if (!ok) throw Error(step) }
function run(what, args, options = {}) {
  const r = spawnSync(what, args, { cwd: root, encoding: "utf8", timeout: 120000, ...options })
  // Never print CLI output, private URLs or simulated device logs.
  const progress = r.stdout?.split("\n").filter(line => /^(ok   |FAILED )/.test(line)) ?? []
  for (const line of progress) console.log(line)
  check(r.status === 0, "Failed: " + (what === ferry ? args[0] : args.slice(0, 2).join(" ")))
  return r.stdout.trim()
}
const sim = (...args) => run("xcrun", ["simctl", ...args])
function png(n) {
  const int = v => { const b = Buffer.alloc(4); b.writeUInt32BE(v); return b }
  const chunk = (name, bytes) => {
    const body = Buffer.concat([Buffer.from(name), bytes])
    return Buffer.concat([int(bytes.length), body, int(crc32(body))])
  }
  const pixels = Buffer.alloc(96 * (1 + 64 * 3))
  for (let i = 0; i < pixels.length; i++) if (i % 193) pixels[i] = (i * (n + 1) + 47 * n) % 256
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([int(64), int(96), Buffer.from([8, 2, 0, 0, 0])])),
    chunk("IDAT", deflateSync(pixels)), chunk("IEND", Buffer.alloc(0))])
}
async function share(name) {
  publisher = spawn(ferry, ["share", folder, "--port", "0", "--data", data], { env })
  const port = await new Promise((resolve, reject) => {
    const fail = () => reject(Error("Loopback publisher unavailable"))
    const timer = setTimeout(fail, 30000)
    publisher.once("error", fail).once("exit", () => { clearTimeout(timer); fail() })
    let seen = ""
    for (const out of [publisher.stdout, publisher.stderr]) out.on("data", chunk => {
      if (seen === null) return
      seen += chunk
      const url = own(seen)
      if (url) { seen = null; clearTimeout(timer); resolve(new URL(url).port) }
    })
  })
  const link = JSON.parse(run(ferry, ["invite", name, folder, "--at", "127.0.0.1:" + port, "--json", "--data", data], { env })).link
  check(new URL(link).hostname === "127.0.0.1", "Expected a loopback invitation")
  writeFileSync(join(dir, "invitation"), link, { mode: 0o600 })
  return keyOf(link)
}
async function stopPublisher() {
  if (publisher?.pid && publisher.exitCode === null && publisher.signalCode === null) {
    const stopped = once(publisher, "exit")
    publisher.kill("SIGTERM")
    await stopped
  }
}
function links(key, pages) {
  const release = readFileSync(join(dir, "release"), "utf8")
  const shelf = JSON.parse(run(ferry, ["shelf", folder, "--data", data, "--json"], { env }))
  check(shelf.works.length === 2 && shelf.works.some(w => w.release === release), "Expected a choice of two chapters")
  const names = pages.map(bytes => portable({ key, release, page: sha(bytes) }))
  const fixture = {
    release, chapter: portable({ key, release }), pages: names,
    wrapped: webLink("https://reader.invalid/", { key, release, page: sha(pages[2]) }),
    wrongPage: portable({ key, release, page: sha(png(4)) }),
    wrongSigner: portable({ key: newKey().id, release }),
  }
  writeFileSync(join(dir, "links.json"), JSON.stringify(fixture))
}
function damage(page) {
  // As in ferry/listed.test.mjs, reproduce silent corruption between two runs, preserving
  // the recorded fingerprints. A normal edit with a different stamp must be left alone.
  const shelf = join(dir, "reader"), home = join(dir, "reader-data")
  const books = readdirSync(shelf, { recursive: true }).filter(f => f.endsWith(".cbz"))
  check(books.length === 1, "Expected a single copied book")
  const path = join(shelf, books[0]), bytes = readFileSync(path), offset = bytes.indexOf(page)
  check(offset >= 0 && offset === bytes.lastIndexOf(page), "Expected one unique page")
  bytes[offset + Math.floor(page.length / 2)] ^= 1
  writeFileSync(path, bytes)
  const s = statSync(path, { bigint: true })
  const files = readdirSync(home).filter(f => /^[0-9a-f]+-.*\.db$/.test(f))
  check(files.length === 1, "Expected one reader index")
  const db = new DatabaseSync(join(home, files[0]))
  try {
    const result = db.prepare("update file set size=?, changed=?, touched=?, inode=? where cast(path as text)=?")
      .run(s.size, s.mtimeNs, s.ctimeNs, s.ino, books[0])
    check(result.changes === 1, "Expected one indexed archive")
  } finally { db.close() }
}
function cleanup() {
  if (publisher?.exitCode === null && !publisher.killed) publisher.kill("SIGTERM")
  if (device) {
    spawnSync("xcrun", ["simctl", "shutdown", device], { timeout: 30000 })
    sim("delete", device)
    device = undefined
  }
  rmSync(dir, { recursive: true, force: true, maxRetries: 3 })
}
for (const signal of ["SIGINT", "SIGTERM"]) process.once(signal, () => { cleanup(); process.exit(1) })
try {
  const runtime = JSON.parse(sim("list", "runtimes", "-j")).runtimes
    .filter(r => r.isAvailable && r.identifier.includes(".iOS-"))
    .sort((a, b) => b.version.localeCompare(a.version, "en", { numeric: true }))[0]
  check(runtime, "Install an iOS Simulator runtime")
  run("xcrun", ["--sdk", "iphonesimulator", "swiftc", "-swift-version", "6", "-target",
    "arm64-apple-ios" + runtime.version + "-simulator", "-import-objc-header", "app/door/ferry.h",
    "app/tests/journey.swift", "target/aarch64-apple-ios-sim/release/libferry_door.a",
    "-framework", "Security", "-framework", "SystemConfiguration", "-lz", "-o", runner])
  mkdirSync(folder)
  const pages = [1, 2, 3].map(png)
  pages.forEach((p, i) => writeFileSync(join(dir, "page-" + i + ".png"), p))
  writeFileSync(join(folder, "Crossing.cbz"), zip(pages.map((p, i) => [i + 1 + ".png", p])))
  await share("Reader")
  device = sim("create", "Ferry Journey " + process.pid, "com.apple.CoreSimulator.SimDeviceType.iPhone-17", runtime.identifier)
  console.log("Testing a temporary iPhone 17 simulator on iOS " + runtime.version)
  sim("bootstatus", device, "-b")
  sim("spawn", device, runner, dir, "copy")
  rmSync(join(dir, "invitation"))
  damage(pages[1])
  sim("spawn", device, runner, dir, "repair")
  await stopPublisher()
  writeFileSync(join(folder, "Elsewhere.cbz"), zip([["1.png", png(4)]]))
  links(await share("Linked reader"), pages)
  sim("spawn", device, runner, dir, "linked")
  rmSync(join(dir, "invitation"))
  await stopPublisher()
  sim("spawn", device, runner, dir, "offline")
} catch (error) {
  console.error(error.message.startsWith("Failed:") ? error.message : "Journey fixture or setup failed")
  process.exitCode = 1
} finally {
  await stopPublisher()
  cleanup()
}
