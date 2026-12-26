// Explicit two-build check, separate from the single-binary suites.
// Build v0.1.0-edge.202612250241.g8875c26 and main in separate folders, then run
// node ferry/compatibility.mjs /path/to/old/ferry /path/to/current/ferry
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { fromCbz } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"
import { invite, keyOf, own } from "./invited.mjs"

const [, , old, now] = process.argv
assert(old && now && old !== now, "Pass the December 25 build and a current build")
const tmp = mkdtempSync(tmpdir() + "/ferry-compatibility-")
const pictures = [1, 2, 3].map(n => Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.alloc(8000 + n, n)]))
const files = dir => existsSync(dir) ? readdirSync(dir, { recursive: true }).filter(f => f.endsWith(".cbz")) : []
const args = dir => [dir, "--data", dir + "-data"]
function run(bin, dir, ...command) {
  const p = spawnSync(bin, [...command, ...args(dir)], { timeout: 30000, encoding: "utf8" })
  assert(!p.error && !p.signal, command[0] + " failed to finish")
  return { code: p.status, said: p.stdout + p.stderr }
}
async function copied(bin, name, link) {
  const to = tmp + "/" + name
  const result = run(bin, to, "copy", link, "--keep-free", "0")
  assert.equal(result.code, 0, name + " copy")
  const got = files(to)
  assert.equal(got.length, 1)
  const bytes = readFileSync(to + "/" + got[0])
  const book = await fromCbz(bytes)
  assert(book.release && book.missing === 0)
  assert.deepEqual(book.pages.map(p => p.bytes), pictures)
  console.log("ok  " + name + " verified release and all three pages byte for byte")
  return bytes
}
async function share(bin, name, check) {
  const dir = tmp + "/" + name
  mkdirSync(dir)
  writeFileSync(dir + "/Low Tide.cbz", zip(pictures.map((b, i) => [i + ".png", b])))
  const p = spawn(bin, ["share", "--port", "0", ...args(dir)])
  const done = once(p, "close")
  let timer
  try {
    const address = await new Promise((resolve, reject) => {
      let said = ""
      timer = setTimeout(() => reject(Error(name + " did not start")), 15000)
      done.then(() => reject(Error(name + " stopped")), reject)
      for (const out of [p.stdout, p.stderr]) out.on("data", chunk => {
        said += chunk
        const address = bin === old ? /'(http:\/\/127\.0\.0\.1:\d+\/#[^']+)'/.exec(said)?.[1] : own(said)
        if (address) resolve(address)
      })
    })
    clearTimeout(timer)
    await check(dir, address)
  } finally {
    clearTimeout(timer)
    p.kill("SIGKILL")
    await done
  }
}

try {
  await share(old, "earlier", async (dir, link) => {
    const unsupported = run(old, dir, "invite", "reader")
    assert.equal(unsupported.code, 2)
    assert.match(unsupported.said, /don.t know .*invite/)
    console.log("ok  the earlier CLI reports that it cannot issue invitations")
    await copied(now, "older to newer", link)
  })
  await share(now, "current", async (dir, address) => {
    const host = new URL(address).host
    const link = await invite(now, dir, dir + "-data", host)
    const refused = tmp + "/unsupported"
    const result = run(old, refused, "copy", link, "--keep-free", "0")
    assert.equal(result.code, 2)
    assert(/Links start with http:/.test(result.said), "expected an explanation of supported links")
    assert.deepEqual(files(refused), [])
    console.log("ok  the older build rejects an unsupported invitation without copying")
    const current = await copied(now, "current invitation", link)
    const publicLink = "http://" + host + "/#" + keyOf(link)
    const privateCopy = tmp + "/private"
    assert.equal(run(old, privateCopy, "copy", publicLink, "--keep-free", "0").code, 2)
    assert.deepEqual(files(privateCopy), [])
    console.log("ok  the older client cannot copy a private shelf with a public link")
    assert.equal(run(now, dir, "public").code, 0)
    const earlier = await copied(old, "newer to older", publicLink)
    assert(earlier.equals(current), "the two readers produced different archives")
    console.log("ok  both readers produced the identical signed archive")
  })
} finally { rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) }
