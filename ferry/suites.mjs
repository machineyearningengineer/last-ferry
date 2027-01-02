// Runs every suite that tests the finished program, four at a time. Build it first, or say where it is with FERRY.
// `--at-once 1` runs them one after another. page.test.mjs isn't here, because it needs the website built first.
import { spawn } from "node:child_process"
import { existsSync, readdirSync } from "node:fs"

const here = new URL(".", import.meta.url).pathname, FERRY = process.env.FERRY ?? new URL("../target/release/ferry", import.meta.url).pathname
// Each makes its own folders and lets the system pick its ports, so these can share the computer. The slowest go first.
const together = ["portable.test.mjs", "forget-history.test.mjs", "catalogue.test.mjs", "survival.test.mjs", "consent.test.mjs", "moderation.test.mjs", "discussion.test.mjs", "communities.test.mjs", "fair.test.mjs", "script.test.mjs", "mcp-scope.test.mjs", "fresh.test.mjs", "private.test.mjs", "mend.test.mjs", "line.test.mjs", "guests.test.mjs", "parts.test.mjs", "gone.test.mjs", "fix.test.mjs", "devices.test.mjs", "room.test.mjs", "home.test.mjs", "shelves.test.mjs", "pack.test.mjs", "listed.test.mjs", "changed.test.mjs", "kinds.test.mjs", "servers.test.mjs", "kavita.test.mjs", "mihon.test.mjs", "progress.test.mjs", "rss.test.mjs", "away.test.mjs", "stays.test.mjs"]
together.push("lost.test.mjs", "lost-worse.test.mjs", "shelf-read.test.mjs", "feedback.test.mjs", "keep.test.mjs", "window-privacy.test.mjs", "apps.test.mjs")
// These can't. `update` opens thousands of connections, which could take a port another suite is about to use again.
// `arrive` times its copies, and `test` holds 600 connections open and gives the ferry about a second to cut them.
// The interruption test observes short commit windows between scan and signing batches.
// Recovery starts many short-lived readers around interrupted installs.
// The large first sync creates two full history snapshots. Keep it away from timed tests.
const alone = ["recovery.test.mjs", "bigpush.test.mjs", "interrupt.test.mjs", "update.test.mjs", "test.mjs", "arrive.test.mjs", "everywhere.test.mjs", "asked.test.mjs"]
const LIMIT = 300000, at = process.argv.indexOf("--at-once"), most = at < 0 ? 4 : Number(process.argv[at + 1])

const files = readdirSync(here).filter(f => /(^|\.)test\.mjs$/.test(f) && f !== "page.test.mjs"), listed = [...together, ...alone]
const wrong = [
  ...listed.filter(f => !files.includes(f)).map(f => `${f} is missing`),
  ...files.filter(f => !listed.includes(f)).map(f => `${f} isn't on the list in suites.mjs, so it would never run`),
  ...(existsSync(FERRY) ? [] : [`There's no program at ${FERRY}. Build it with: cargo build --release -p ferry`]),
  ...(Number.isInteger(most) && most > 0 ? [] : ["--at-once needs a number, 1 or more"]),
]
if (wrong.length) { console.log(wrong.join("\n")); process.exit(1) }

// A suite leads its own process group. Stopping only the suite would leave the ferries it started running.
const running = new Map(), began = performance.now(), took = since => `${((performance.now() - since) / 1000).toFixed(1)} s`
const stop = kid => { try { process.kill(-kid.pid, "SIGKILL") } catch { /* Everything in it has already ended */ } }
process.on("exit", () => { for (const kid of running.keys()) stop(kid) })
const quit = (why, code) => { for (const { file, said } of running.values()) console.log(`FAIL ${file}, ${why}\n${said}`); process.exit(code) }
let failed = 0, checks = 0
const run = file => new Promise(done => {
  const from = performance.now(), kid = spawn(process.execPath, [here + file], { detached: true, stdio: ["ignore", "pipe", "pipe"] }), suite = { file, said: "" }; let late = false
  running.set(kid, suite); for (const out of [kid.stdout, kid.stderr]) out.setEncoding("utf8").on("data", d => suite.said += d)
  const limit = setTimeout(() => { late = true; stop(kid) }, LIMIT)
  kid.on("error", e => quit(`stopped, because ${file} couldn't be started: ${e.message}`, 1))
  kid.on("exit", () => stop(kid))
  kid.on("close", (code, signal) => {
    clearTimeout(limit); running.delete(kid); const n = suite.said.match(/^ok/gm)?.length ?? 0, ok = code === 0 && n > 0; checks += n; failed += !ok
    const why = late ? `stopped after ${LIMIT / 1000} s` : signal ? `ended by ${signal}` : code ? `exit ${code}` : "it checked nothing"
    console.log(`${ok ? "ok  " : "FAIL"} ${file}, ${n} checks, ${took(from)}${ok ? "" : `, ${why}`}`); if (!ok) console.log(suite.said); done()
  })
})
for (const [signal, code] of [["SIGINT", 130], ["SIGTERM", 143], ["SIGHUP", 129]]) process.on(signal, () => quit(`stopped by ${signal}`, code))

const queue = [...together]; await Promise.all(Array.from({ length: most }, async () => { while (queue.length) await run(queue.shift()) }))
for (const file of alone) await run(file)
console.log(`${failed ? `${failed} of ${listed.length} suites failed` : `All ${listed.length} suites passed`}, ${checks} checks, ${took(began)}`); process.exitCode = failed ? 1 : 0
