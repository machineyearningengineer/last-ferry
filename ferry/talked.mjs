// What a test of communities needs: a Ferry for each person, and a line of its own for somebody who isn't using Ferry.
// Written from spec/README.md, not from our Rust.
import { spawn } from "node:child_process"
import { createHash, createHmac } from "node:crypto"
import { mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { fileURLToPath } from "node:url"
import { seal, sha } from "../prototype/pack.mjs"
import { keyOf, own } from "./invited.mjs"

export const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
export const tmp = mkdtempSync(tmpdir() + "/ferry-communities-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
export const T = (name, ok, more) => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${!ok && more !== undefined ? ` (${JSON.stringify(more).slice(0, 600)})` : ""}`) }
export const done = () => process.exit(bad ? 1 : 0)
export const people = (...all) => { for (const who of all) mkdirSync(`${tmp}/${who}`) }

/** One command in somebody's Ferry. What went wrong comes back as `error`. */
export const run = (who, ...args) => new Promise(ok => {
  const p = spawn(FERRY, [...args, `${tmp}/${who}`, "--json", "--data", `${tmp}/${who}-data`]); let said = "", wrong = ""
  stops.push(() => p.kill("SIGKILL")); p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d)
  p.on("close", code => ok(code ? { error: wrong || said } : JSON.parse(said)))
})
/** Somebody's Ferry, open. `said` is everything it has printed. */
export const share = (who, port = "0", ...more) => new Promise((ok, no) => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", port, "--data", `${tmp}/${who}-data`, ...more]); let said = ""
  const off = () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") }); stops.push(() => p.kill("SIGKILL"))
  p.on("exit", () => no(Error(said)))
  for (const out of [p.stdout, p.stderr]) out.on("data", d => { said += d; const page = own(said), port = page && new URL(page).port; if (port) ok({ port, page, off, said: () => said }) })
})

const hash = b => createHash("sha256").update(b).digest()
const proof = (link, line) => createHmac("sha256", hash(Buffer.from(/member=([0-9a-f]{64})/.exec(link)[1], "hex"))).update(`ferry line 1 member ${keyOf(link)} ${line}`).digest("hex")
/** A raw line, the way somebody would write one who isn't using Ferry. */
export const line = async (at, link) => {
  const [host, port] = at.split(":"), s = await new Promise((ok, no) => { const s = secure({ port, host, rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
  s.on("error", () => {})
  const ask = (path, method = "GET", body, size = body?.length) => new Promise(ok => {
    if (s.destroyed) return ok("closed")
    let got = Buffer.alloc(0)
    const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
    const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1]) over() }
    s.on("data", more); s.on("close", over); s.write(`${method} ${path} HTTP/1.1\r\nhost: ${at}\r\n${size === undefined ? "" : `content-length: ${size}\r\n`}\r\n`); if (body) s.write(body)
  })
  const mark = hash(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))).toString("hex"), show = link => ask(`/line/${proof(link, mark)}`)
  return { ask, mark, show, inside: link ? await show(link) : "", end: () => s.destroy() }
}
/** Shows a line which writer this is. */
export const prove = (l, who, mark = l.mark) => l.ask("/talk", "PUT", seal(who, { kind: "line", by: who.id, line: mark })).then(body)
export const sit = async (at, link, who, mark) => { const l = await line(at, link); l.seat = await prove(l, who, mark); return l }
export const no = said => /^(HTTP\/1.1 404|closed|$)/.test(said), body = said => said.slice(said.indexOf("\r\n\r\n") + 4)

let number = 0
const signed = (who, kind, it, hint) => [sha(JSON.stringify(it)), Buffer.from(`${hint}\n${seal(who, { kind, ...it })}`)]
/** Something signed for one community, the way it's sent, and its id. */
export const words = (who, to, about, more = {}) => signed(who, "comment", { by: who.id, to, number: ++number, about, name: "E\u202eve", say: "Hi", ...more }, `{"series":"Night\u202e Garden","label":"1"}`)
export const answers = (who, to, about, comment, action) => signed(who, "response", { by: who.id, to, number: ++number, about, comment, action }, "{}")
/** A report or an appeal. */
export const note = (who, to, action, of, say = "Look at this") => signed(who, "note", { by: who.id, to, number: ++number, action, of, say }, "{}")
/** Everything the host answered to one message. */
export const tell = async (l, [id, raw]) => { const said = await l.ask(`/talk/${id}`, "PUT", raw); return said.startsWith("HTTP/1.1 200") ? JSON.parse(body(said)) : { kept: said.slice(0, 12) } }
export const send = async (l, one) => (await tell(l, one)).kept
