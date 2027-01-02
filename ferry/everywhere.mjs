// Real ferries that are one person's devices, for the suites that check what goes from one to the other by itself.
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"
import { DatabaseSync } from "node:sqlite"

export const devices = called => {
  const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
  const tmp = mkdtempSync(tmpdir() + `/ferry-${called}-`), stops = new Map()
  const { check: T, exit } = reporter()
  process.on("exit", () => { for (const stop of stops.values()) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
  const wait = ms => new Promise(ok => setTimeout(ok, ms))
  const until = async (yes, most = 30000) => { for (const end = Date.now() + most; Date.now() < end; await wait(100)) { const is = await yes(); if (is) return is } return null }
  const ferry = command(FERRY, tmp, true)
  const share = (who, port = 0) => new Promise(ok => {
    const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", `${port}`, "--data", `${tmp}/${who}-data`]); p.stderr.on("data", d => process.env.LOUD && console.log(who, String(d)))
    stops.set(who, () => new Promise(gone => { if (p.exitCode !== null || p.signalCode) return gone(); p.on("exit", gone); p.kill("SIGKILL") }))
    invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
  })
  const files = who => readdirSync(`${tmp}/${who}`).filter(d => !d.startsWith(".")).flatMap(d => readdirSync(`${tmp}/${who}/${d}`).filter(f => f.endsWith(".cbz")).map(f => `${d}/${f}`)).sort()
  const has = (who, name) => existsSync(`${tmp}/${who}/${name}.cbz`)
  const book = (pages = 4, size = 20000) => { const one = png(size); return zip(Array.from({ length: pages }, (_, n) => [`${n + 1}.png`, one()])) }
  const add = (who, name, what = book()) => { mkdirSync(`${tmp}/${who}/${name.split("/")[0]}`, { recursive: true }); writeFileSync(`${tmp}/${who}/${name}.cbz`, what) }
  const works = async who => (await ferry(who, "series")).is.series.reduce(async (all, s) => [...await all, ...(await ferry(who, "shelf", "--series", s.id)).is.works.map(w => ({ ...w, series: s.title }))], [])
  const work = async (who, label) => (await works(who)).find(w => w.label === label)
  const own = (who, sql, ...args) => { const home = `${tmp}/${who}-data`, db = new DatabaseSync(`${home}/${readdirSync(home).find(f => /^[0-9a-f]+-.*\.db$/.test(f))}`, { timeout: 5000 }); try { return db.prepare(sql).all(...args) } finally { db.close() } }
  const slowly = async to => { let sent = 0; const s = createServer(a => {
    const b = connect(to, "127.0.0.1"); let free = 0
    for (const s of [a, b]) { s.on("error", () => {}); s.on("close", () => { a.destroy(); b.destroy() }) }
    a.pipe(b)
    // About 1.5 MB a second for each line, and only as much read ahead as that takes.
    b.on("data", d => { sent += d.length; a.write(d); b.pause(); free = Math.max(free, Date.now()) + d.length / 1500; setTimeout(() => b.resume(), free - Date.now()) })
  }); await new Promise(ok => s.listen(0, "127.0.0.1", ok)); return { port: s.address().port, close: () => s.close(), sent: () => sent } }
  // `who` is told that it found `other` again, and it's the slow line.
  const through = async (who, other, slow) => {
    const said = own(other, "select value from own where name = 'door'")[0].value, id = (await ferry(who, "sync")).is.devices[0].id
    own(who, "insert or replace into own (name, value) values (?, ?)", `near ${id}`, `${said} http://127.0.0.1:${slow.port}/#${said.split("#")[1]}`)
  }
  return { tmp, stops, T, exit, wait, until, ferry, share, files, has, book, add, works, work, own, slowly, through }
}
