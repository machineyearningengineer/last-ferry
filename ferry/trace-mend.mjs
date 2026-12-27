// Watch ferry repair from a dock and from the disk. Give the observations to trace/MendTrace.tla.
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { fromCbz, toCbz } from "../prototype/cbz.mjs"
import { newKey, pack, sha } from "../prototype/pack.mjs"

const out = process.argv[2], FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-trace-mend-"), key = newKey()
const pages = [1, 2, 3].map(n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.alloc(3000, n)]))
const prints = pages.map(b => sha(b)), release = pack(tmp, key, { title: "Story", number: 1, pages: pages.map(bytes => ({ bytes, type: "image/png", alt: "" })), docks: [] })
const cbz = toCbz(readFileSync(`${tmp}/f/${release}`), print => pages[prints.indexOf(print)])

async function tell(n, damage, fault) {
  const folder = `${tmp}/shelf-${n}`, data = folder + "-data", file = folder + "/Story.cbz", steps = []
  mkdirSync(folder); writeFileSync(file, cbz)
  let child
  const run = (...args) => new Promise((ok, no) => {
    child = spawn(FERRY, [...args, folder, "--json", "--data", data], { timeout: 30000 })
    let text = ""
    child.stdout.on("data", b => text += b); child.stderr.pipe(process.stderr, { end: false })
    child.on("error", no); child.on("close", (code, signal) => ok({ code, signal, text }))
  })
  if ((await run("look")).code !== 0) throw Error("couldn't read the new shelf")
  // As in mend.test.mjs, a disk error leaves the stamp alone. This is a fresh throwaway index.
  const broken = Buffer.from(cbz), edited = Buffer.concat([cbz, Buffer.from("edit")])
  for (const p of damage) broken[cbz.indexOf(pages[p - 1]) + 50] ^= 1
  writeFileSync(file, broken)
  const s = statSync(file, { bigint: true }), db = new DatabaseSync(`${data}/${readdirSync(data).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`)
  try { db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino) } finally { db.close() }
  if ((await run("check")).code !== 1) throw Error("the damage wasn't found")

  const server = createServer((q, a) => {
    const page = prints.indexOf(q.url.slice(3)) + 1
    if (!page) return a.writeHead(404, { "content-length": 0 }).end()
    const last = page === damage.at(-1)
    if (last && fault === "kill") { steps.push({ saw: "kill", page }); child.kill("SIGKILL"); return }
    if (last && fault === "edit") { writeFileSync(file, edited); steps.push({ saw: "edit" }) }
    const bytes = last && fault === "bad" ? Buffer.alloc(pages[page - 1].length) : pages[page - 1]
    steps.push({ saw: sha(bytes) === prints[page - 1] ? "good" : "bad", page })
    a.writeHead(200, { "content-length": bytes.length }).end(bytes)
  })
  await new Promise(ok => server.listen(0, "127.0.0.1", ok))
  let done
  try { done = await run("repair", "--from", `http://127.0.0.1:${server.address().port}/?plain#${key.id}`, "--keep-free", "0") }
  finally { server.close(); server.closeAllConnections() }
  if (fault !== "none" && !steps.some(s => s.saw === fault)) throw Error(`story ${n} never reached ${fault}`)
  const after = readFileSync(file), checked = await fromCbz(after).catch(() => null)
  const disk = after.equals(edited) ? "edited" : after.equals(broken) ? "damaged" : checked?.release?.print === release && !checked.missing ? "whole" : "wrong"
  const report = done.signal === "SIGKILL" ? null : JSON.parse(done.text)
  const result = !report ? "killed" : done.code === 0 && report.mended?.[0] === "Story.cbz" ? "mended" : done.code === 1 && report.left?.[0]?.file === "Story.cbz" ? "left" : "wrong"
  steps.push({ saw: "exit", result, disk, fetched: report ? report.pages_fetched : 0 })
  return { damage, steps }
}

try {
  const told = []
  for (const damage of [[1], [2, 3], [1, 2, 3]]) {
    for (const fault of ["none", "bad", "kill", "edit"]) told.push(await tell(told.length, damage, fault))
  }
  // Give a convincing success report for a failed attempt, leave out a reply, or change the disk alone.
  const twisted = told.flatMap(({ damage, steps }) => {
    const exit = steps.at(-1)
    const changed = { ...exit, disk: exit.disk === "whole" ? "damaged" : "whole" }
    const success = { saw: "exit", result: "mended", disk: "whole", fetched: damage.length }
    return [
      { damage, steps: [...steps.slice(0, -1), changed] },
      { damage, steps: [...steps.slice(0, exit.disk === "whole" ? -2 : -1), success] },
    ]
  })
  const step = s => `[${Object.entries(s).map(([k, v]) => `${k} |-> ${JSON.stringify(v)}`)}]`
  const story = s => `[damage |-> {${s.damage}}, steps |-> <<${s.steps.map(step)}>>]`
  writeFileSync(`${out}/Stories.tla`, `---- MODULE Stories ----\nStories == <<${[...told, ...twisted].map(story).join(",\n")}>>\n====\n`)
  writeFileSync(`${out}/right.json`, JSON.stringify([...told.map(() => true), ...twisted.map(() => false)]))
  console.log(`told ${told.length} repairs, including bad replies, crashes and edits during repair`)
} finally { rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) }
