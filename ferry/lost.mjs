// What the checks about losing a device share: homes, real ferries that can be killed, and a folder that's still there.
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { fileURLToPath } from "node:url"
import { zip } from "../prototype/onefile.mjs"
import { png } from "./fixtures.mjs"
import { link as invited } from "./invited.mjs"

export const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
export const tmp = mkdtempSync(tmpdir() + "/ferry-lost-"), stops = new Map(), heard = []
process.on("exit", () => { for (const stop of stops.values()) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
export const wait = ms => new Promise(ok => setTimeout(ok, ms)), cloud = `${tmp}/cloud`, home = who => `${tmp}/${who}-data`

/** `typed` is what somebody types when they're asked. `until` is asked often, and the program is killed once it says so. `plain` is in words. */
export const run = (who, name, args = [], { typed, until, plain } = {}) => new Promise((ok, no) => {
  const p = spawn(FERRY, [name, ...args, `${tmp}/${who}`, ...(plain ? [] : ["--json"]), "--data", home(who)]); let said = "", wrong = "", killed = false
  p.on("error", no); p.stdin.on("error", () => {}); p.stdin.end(typed ? typed + "\n" : "")
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d)
  const watch = until && setInterval(() => { if (!killed && until()) { killed = true; p.kill("SIGKILL") } }, 0)
  p.on("close", (code, signal) => { clearInterval(watch); let is = {}; try { is = JSON.parse(said) } catch {} if (name !== "recovery" || !args.includes("--make")) heard.push(said); heard.push(wrong); ok({ code, is, signal, said: said + wrong }) })
})
export const ferry = (who, name, ...args) => run(who, name, args)
export const recovery = (who, args, typed, until) => run(who, "recovery", typed ? [...args, "--code"] : args, { typed, until })
/** The words a person gets, where the other one gives what a program does. */
export const told = async (who, args = [], typed) => (await run(who, "recovery", typed ? [...args, "--code"] : args, { typed, plain: true })).said
export const share = (who, port = 0) => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", `${port}`, "--data", home(who)])
  for (const out of [p.stdout, p.stderr]) out.on("data", d => heard.push(String(d)))
  stops.set(who, () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") })); invited(FERRY, p, `${tmp}/${who}`, home(who)).then(ok)
})
export const stop = async who => { await stops.get(who)?.(); stops.delete(who) }
export const picture = png(2000), book = zip([1, 2, 3, 4, 5].map(n => [`${n}.png`, picture()]))
export const shelf = async who => { mkdirSync(`${tmp}/${who}/Night Garden`, { recursive: true }); writeFileSync(`${tmp}/${who}/Night Garden/Chapter 1.cbz`, book); await ferry(who, "look") }
export const release = async who => (await ferry(who, "shelf")).is.works[0].release, page = async who => (await ferry(who, "shelf")).is.works[0].page ?? null
export const name = async who => (await ferry(who, "recovery")).is, read = (who, at) => readFileSync(`${home(who)}/${at}`)
export const every = dir => existsSync(dir) ? readdirSync(dir, { recursive: true }).sort().filter(f => statSync(`${dir}/${f}`).isFile()) : []
/** Everything that says who a device is. An answer that changes nothing leaves all of it as it was. */
export const self = who => ["key", "ours", "spare", "recovery"].map(f => existsSync(`${home(who)}/${f}`) ? read(who, f).toString("hex") : "").join(" ")
export const copies = () => every(`${cloud}/recovery`).filter(f => statSync(`${cloud}/recovery/${f}`).size > 20)
