// The folder Ferry keeps its things in: only you can open it, and several programs can start in it at once.
//   cargo build --release -p ferry && node ferry/home.test.mjs
import { fileURLToPath } from "node:url"
import { own } from "./invited.mjs"
import { once } from "node:events"
import { spawn } from "node:child_process"
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs"
import { randomBytes } from "node:crypto"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), tmp = mkdtempSync(tmpdir() + "/ferry-home-"); let bad = 0
process.on("exit", () => rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }))
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(n)])
for (const who of ["ann", "ben"]) { mkdirSync(`${tmp}/${who}`); writeFileSync(`${tmp}/${who}/Low Tide.cbz`, zip([["1.png", picture(2000)]])) }
// Never the real one: `HOME` is a folder of ours, and nothing else says where to look.
const run = (me, ...args) => new Promise(ok => { const p = spawn(FERRY, args, { env: { PATH: process.env.PATH, HOME: me } }); let said = ""; p.stdout.on("data", d => said += d); p.stderr.on("data", d => said += d); p.on("close", code => ok({ code, said })) })
const mode = at => (statSync(at).mode & 0o777).toString(8), usual = me => me + (process.platform === "darwin" ? "/Library/Application Support/ferry" : "/.local/share/ferry")

/* Who can look in it. */
const me = `${tmp}/me`, at = usual(me); mkdirSync(me); const first = await run(me, "series", `${tmp}/ann`)
T("the folder Ferry makes for itself is only yours", first.code === 0 && mode(at) === "700", mode(at))
chmodSync(at, 0o755); await run(me, "series", `${tmp}/ann`); T("one an older version left open is shut", mode(at) === "700", mode(at))
await run(me, "series", `${tmp}/ann`, "--data", `${tmp}/named`); T("one you name is only yours too, if Ferry makes it", mode(`${tmp}/named`) === "700", mode(`${tmp}/named`))
mkdirSync(`${tmp}/shared`); chmodSync(`${tmp}/shared`, 0o755); const shared = await run(me, "series", `${tmp}/ann`, "--data", `${tmp}/shared`)
T("one that was already there is left as you had it", shared.code === 0 && existsSync(`${tmp}/shared/yours.db`) && mode(`${tmp}/shared`) === "755", mode(`${tmp}/shared`))

// Older Mac installations kept the app's choices apart from the command line.
if (process.platform === "darwin") {
  const mac = `${tmp}/mac`, app = `${mac}/Library/Application Support/page.lastferry.app/ferry`, cli = usual(mac)
  const shelf = `${tmp}/ann`, old = ["--data", app]
  mkdirSync(mac)
  await run(mac, "look", shelf, ...old)
  const id = JSON.parse((await run(mac, "series", shelf, "--json", ...old)).said).series[0].id
  const hidden = await run(mac, "private", id, shelf, ...old)
  const shown = JSON.parse((await run(mac, "shown", shelf, "--json")).said)
  T("the command sees the app’s private choice without creating a second home",
    hidden.code === 0 && shown.private.some(s => s.id === id) && !existsSync(cli))
  const server = spawn(FERRY, ["share", shelf, "--port", "0"], { env: { PATH: process.env.PATH, HOME: mac } })
  let output = ""
  server.stdout.on("data", data => output += data)
  try {
    for (let i = 0; i < 100 && !own(output) && server.exitCode === null; i++) await new Promise(ok => setTimeout(ok, 50))
    const url = own(output)
    const status = async () => url && (await fetch(`${url}/who`, { signal: AbortSignal.timeout(5000) })).status
    const before = await status()
    await run(mac, "look", shelf, "--data", cli)
    T("a running local server stops serving when another home appears", before === 200 && await status() === 503)
  } finally {
    if (server.exitCode === null && server.signalCode === null) {
      const closed = once(server, "close")
      server.kill()
      await closed
    }
  }
  const unsafe = await run(mac, "public", shelf)
  const stillPrivate = JSON.parse((await run(mac, "shown", shelf, "--json", ...old)).said)
  const off = await run(mac, "public", "--off", shelf)
  T("separate older homes stop publication, keep choices intact and still allow turning it off",
    unsafe.code === 2 && /two.*data folders/i.test(unsafe.said) && stillPrivate.private.some(s => s.id === id) && off.code === 0)
}

/* Several programs that open a new one at the same moment. Half of them read another folder, because what's yours is in one file for all of them. */
const said = []; for (let round = 0; round < 15; round++) said.push(...await Promise.all(["ann", "ben", "ann", "ben"].map(who => run(me, "look", `${tmp}/${who}`, "--data", `${tmp}/new-${round}`))))
const failed = said.filter(r => r.code !== 0 || !/1 (chapter|work|comic)/.test(r.said)); T("four programs can open a new one at once", failed.length === 0, failed.length ? `${failed.length} of ${said.length} failed: ${failed[0].said.trim()}` : `${said.length} opened`)

console.log(bad ? `${bad} failed` : "all good"); process.exit(bad ? 1 : 0)
