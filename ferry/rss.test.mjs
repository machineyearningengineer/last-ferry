// Only a local export, even when the address points nowhere. Never start a server.
import { fileURLToPath } from "node:url"
import { strict as assert } from "node:assert"
import { spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"

const bin = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-rss-"), root = tmp + "/shelf", site = "https://comics.example"
function run(...args) {
  return spawnSync(bin, [...args, root, "--data", tmp + "/data", "--json"], { encoding: "utf8", env: { ...process.env, HOME: tmp } })
}
function ok(...args) {
  const result = run(...args)
  assert.equal(result.status, 0, result.stderr + result.stdout)
  return JSON.parse(result.stdout)
}
function put(series, n) {
  mkdirSync(root + "/" + series, { recursive: true })
  const pic = Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.alloc(200), Buffer.from(series + n)])
  writeFileSync(`${root}/${series}/Chapter ${n}.cbz`, zip([["1.png", pic]]))
}
const file = n => `${tmp}/feed-${n}.xml`, read = n => readFileSync(file(n), "utf8")
function refused(address) {
  const result = run("rss", address, file("no"))
  assert.notEqual(result.status, 0)
  assert.ok(!existsSync(file("no")))
  assert.doesNotMatch(result.stderr + result.stdout, /fake-secret/)
}
try {
  put("One & <Two>", 1)
  put("Private", 1)
  ok("look")
  refused(site)
  const hidden = ok("series").series.find(s => s.title === "Private")
  ok("private", String(hidden.id))
  ok("public")
  for (const bad of ["http://comics.example", site + "/?invite=fake-secret", site + "#fake-secret", site + "/fake-secret", "https://fake-secret@comics.example"]) refused(bad)
  assert.equal(ok("rss", site + "/", file(1)).releases, 1)
  const first = read(1)
  assert.match(first, /<rss version="2.0"><channel>/)
  assert.match(first, /One &amp; &lt;Two&gt;/)
  assert.doesNotMatch(first, /Private|invite=|secret|\.cbz/)
  assert.match(first, /<link>https:\/\/comics\.example\/#\/([0-9a-f]{64})<\/link><guid isPermaLink="false">\1<\/guid>/)
  assert.equal(statSync(file(1)).mode & 0o777, 0o600)
  assert.notEqual(run("rss", site, file(1)).status, 0)
  assert.equal(read(1), first)
  ok("rss", site, file(2))
  assert.equal(read(2), first)
  console.log("ok   Only signed public titles, reader links and stable release IDs. Refused invitations and overwrites")
  for (let n = 0; n < 270; n++) put("Long", n)
  ok("look")
  put("Newest", 1)
  ok("look")
  assert.equal(ok("rss", site, file(3)).releases, 100)
  const all = read(3)
  assert.match(all, /<item><title>Newest/)
  assert.equal(new Set(Array.from(all.matchAll(/<guid isPermaLink="false">([^<]+)/g), m => m[1])).size, 100)
  assert.doesNotMatch(all, /Private|One &amp;/)
  const long = ok("series").series.find(s => s.title === "Long")
  ok("private", String(long.id))
  assert.equal(ok("rss", site, file(4)).releases, 2)
  assert.doesNotMatch(read(4), /Private|Long/)
  ok("public", "--off")
  refused(site)
  console.log("ok   The newest 100 distinct releases across a split shelf. Closing the shelf stops export")
} finally {
  rmSync(tmp, { recursive: true, force: true })
}
