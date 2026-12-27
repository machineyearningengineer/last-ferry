// How long does each everyday question take on a big shelf? Makes 10,000 small chapters and asks each one 300 times, the way an agent does. node ferry/speed.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"
import { randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { cpus, tmpdir } from "node:os"
import { createInterface } from "node:readline"
import { zip } from "../prototype/onefile.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-speed-"), shelf = `${tmp}/a`, data = ["--data", `${tmp}/d`]
const head = Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), picture = () => Buffer.concat([head, randomBytes(1500)])
try {
  for (let s = 0; s < 200; s++) {
    const dir = `${shelf}/Story ${s} ${["Night", "Harbour", "Fox", "Lantern"][s % 4]}`; mkdirSync(dir, { recursive: true })
    for (let c = 1; c <= 50; c++) writeFileSync(`${dir}/Chapter ${c}.cbz`, zip([1, 2, 3, 4].map(i => [`${i}.png`, picture()])))
  }
  let began = performance.now(); spawnSync(FERRY, ["look", shelf, ...data])
  console.log(`${cpus()[0].model}, ${process.platform}. 10,000 chapters in 200 series\nread and sign all of it, the first time: ${((performance.now() - began) / 1000).toFixed(1)} s`)
  const p = spawn(FERRY, ["mcp", "--full", shelf, ...data]), waits = []; let id = 0
  createInterface({ input: p.stdout }).on("line", line => waits.shift()(JSON.parse(line)))
  const ask = (name, args) => new Promise((ok, no) => {
    waits.push(r => r.result && !r.result.isError ? ok(r.result.structuredContent) : no(Error(`${name}: ${JSON.stringify(r)}`)))
    p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: ++id, method: "tools/call", params: { name, arguments: args } }) + "\n")
  })
  const time = async (what, name, args) => {
    const all = []
    for (let i = 0; i < 300; i++) { began = performance.now(); await ask(name, args(i)); all.push(performance.now() - began) }
    all.sort((a, b) => a - b); console.log(`${what}: ${all[150].toFixed(2)} ms, and 99 in 100 within ${all[297].toFixed(2)} ms`)
  }
  const { series } = await ask("series", { most: 100 }), one = series[7].id, { works } = await ask("shelf", { series: one, most: 50 }), page = i => ({ release: works[i % 50].release, page: 1 + i % 4 })
  await time("a screen of 50 series", "series", () => ({ most: 50 }))
  await time("20 chapters of a series", "shelf", () => ({ series: one, most: 20 }))
  await time("open a chapter", "pages", i => ({ release: works[i % 50].release }))
  await time("about a series", "about", i => ({ series: series[i % 100].id }))
  await time("find a name", "find", i => ({ words: `story ${i % 200}` }))
  await time("find a misspelt name", "find", i => ({ words: `lantren ${i % 90}` }))
  await time("what to carry on with", "reading", () => ({ most: 20 }))
  await time("remember your page", "read", page)
  await time("bookmark a page", "mark", page)
  await time("how it all is", "state", () => ({}))
  p.stdin.end(); await new Promise(ok => p.on("exit", ok))
} finally { rmSync(tmp, { recursive: true, force: true }) }
