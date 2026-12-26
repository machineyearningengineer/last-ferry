// node research/community-scale.mjs > research/community-scale.results.txt
// Each size gets a fresh process. Only the reader uses HTTP, bound to loopback.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { once } from "node:events"
import { cpus } from "node:os"
import { community, speaker } from "../prototype/community.mjs"
import { thread } from "../prototype/comments.js"
import { newKey } from "../prototype/pack.mjs"

const sizes = [1000, 10000]
if (!process.argv[2]) {
  console.log([process.version, process.platform, process.arch, cpus()[0].model].join(" / "))
  for (const size of sizes) {
    const child = spawnSync(process.execPath, [import.meta.filename, size], { stdio: "inherit", timeout: 300000 })
    assert.equal(child.status, 0, "Community run failed at " + size)
  }
} else {
  const size = Number(process.argv[2])
  assert(sizes.includes(size))
  await run(size)
}

async function run(size) {
  const owner = newKey(), release = "7".repeat(64)
  const time = 1e12
  const site = community(owner, { now: () => time }), admin = speaker(owner, owner.id)
  const post = [], bans = []
  let first
  console.log("\n" + size + " invited readers, plus the owner")
  const start = performance.now()
  for (let i = 0; i < size; i++) {
    const key = newKey(), say = speaker(key, owner.id)
    await site.hear(admin("invite", { who: key.id }))
    if (i < 20) bans.push(key.id)
    if (i === 0) first = say
    // No client key material needs to stay in the community after signing.
    const comment = say("comment", { name: "Reader " + i, about: release, say: "I liked page " + (i % 10 + 1) })
    const before = performance.now()
    await site.hear(comment)
    post.push(performance.now() - before)
  }
  assert.equal(site.people.size, size + 1)
  assert.equal(site.waiting().length, 0)
  console.log("Create identities, invite and comment (s): " + ((performance.now() - start) / 1000).toFixed(2))
  report("Accept one signed comment", post)
  const all = site.about(release).comments
  assert.equal(all.length, size)
  assert(all.every(c => c.state === "shown"))
  console.log("Full thread JSON (bytes): " + Buffer.byteLength(JSON.stringify(site.about(release))))
  console.log("Process RSS before HTTP (MiB): " + (process.memoryUsage.rss() / 1048576).toFixed(1))
  const server = site.server
  server.listen(0, "127.0.0.1")
  try {
    await once(server, "listening")
    const at = "http://127.0.0.1:" + server.address().port
    const seen = [], pages = []
    let start = 0
    do {
      const before = performance.now()
      const read = await thread(at, release, undefined, start, 100)
      pages.push(performance.now() - before)
      assert(read.comments.length > 0 && read.comments.every(c => c.state === "shown"))
      seen.push(...read.comments.map(c => c.id))
      if (read.next === undefined) break // Earlier versions returned the entire thread without a cursor.
      assert(read.comments.length <= 100)
      assert(read.next === null || (read.next > start && read.next < size))
      start = read.next
    } while (start !== null)
    assert.deepEqual(seen, all.slice(0, seen.length).map(c => c.id))
    if (start === null) {
      assert.equal(seen.length, size)
      assert.equal(pages.length, Math.ceil(size / 100))
      const response = await fetch(at + "/about/" + release + "?start=0&limit=100")
      assert(response.ok)
      console.log("First page JSON (bytes): " + (await response.arrayBuffer()).byteLength)
    }
    console.log("First page " + pages[0].toFixed(1) + " ms, last page " + pages.at(-1).toFixed(1) + " ms")
    console.log("Reader returned " + seen.length + "/" + size + " in " + pages.reduce((a, b) => a + b).toFixed(1) + " ms")
    console.log("Latest comment returned: " + (seen.at(-1) === all.at(-1).id))
    report("Read one page", pages)
  } finally {
    server.close()
    server.closeAllConnections()
  }
  const times = []
  for (const who of bans) {
    const ban = admin("ban", { who, why: "Fictional test" })
    const before = performance.now()
    await site.hear(ban)
    times.push(performance.now() - before)
  }
  report("Ban one member", times)
  assert.equal(site.people.size, size + 1 - bans.length)
  assert.deepEqual(site.about(release).comments.map(c => c.id), all.slice(bans.length).map(c => c.id))
  await assert.rejects(site.hear(first("comment", { name: "Reader 0", about: release, say: "Again" })), /Banned here/)
  console.log("20 banned authors hidden, new post from banned author refused")
  console.log("Peak process RSS (MiB): " + (process.resourceUsage().maxRSS / 1024).toFixed(1))
}

function report(name, samples) {
  samples.sort((a, b) => a - b)
  const at = p => samples[Math.ceil(samples.length * p) - 1].toFixed(3)
  console.log(name + " (" + samples.length + " samples), median " + at(0.5) + " ms, p95 " + at(0.95) + " ms")
}
