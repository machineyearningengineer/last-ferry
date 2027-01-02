// A source, a reader and a guest, each with an independent private home. Real copies over loopback only.
// node ferry/consent.test.mjs
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { zip } from "../prototype/onefile.mjs"
import { keyOf, own } from "./invited.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-consent-"))
const services = new Set()
const folder = who => join(root, who)
const paths = who => [folder(who), "--data", join(root, who + "-data")]
const check = (label, condition) => { assert.ok(condition, label); console.log("ok  " + label) }
function run(who, command, ...args) {
  const r = spawnSync(ferry, [command, ...args, ...paths(who), "--json"], { encoding: "utf8", timeout: 15000 })
  assert.equal(r.status, 0, who + " " + command + " failed")
  return JSON.parse(r.stdout)
}
async function share(who) {
  const child = spawn(ferry, ["share", ...paths(who), "--port", "0"])
  services.add(child)
  child.once("exit", () => services.delete(child))
  return new Promise((resolve, reject) => {
    let output = ""
    const timer = setTimeout(() => reject(Error("Local shelf did not start")), 15000)
    child.once("error", reject)
    child.once("exit", () => { clearTimeout(timer); reject(Error("Local shelf stopped before opening")) })
    const read = data => {
      output += data
      const page = own(output)
      if (!page) return
      clearTimeout(timer)
      child.stdout.off("data", read)
      child.stderr.off("data", read)
      resolve(new URL(page).host)
    }
    child.stdout.on("data", read)
    child.stderr.on("data", read)
  })
}
const invite = (who, at, name) => run(who, "invite", name, "--at", at).link
const copy = (who, link) => run(who, "copy", link, "--keep-free", "0")
const shelf = who => run(who, "shelf").works
const guests = () => run("reader", "guests")
const shown = () => run("reader", "shown")
const state = () => run("reader", "state")
const limit = (...args) => run("reader", "limit", ...args)
const nobody = () => !guests().public && guests().guests.length === 0

try {
  for (const who of ["source", "reader", "guest", "visitor", "open", "subscriber", "prior", "late"]) mkdirSync(folder(who))
  const page = readFileSync(new URL("./page.jpg", import.meta.url))
  writeFileSync(join(folder("source"), "Ferry.cbz"), zip([["1.jpg", page], ["2.jpg", page]]))
  const from = await share("source")
  copy("reader", invite("source", from, "Reader"))
  check("copying a chapter does not invite the source or open the reader’s shelf", shelf("reader").length === 1 && nobody())
  const at = await share("reader")
  check("starting a local shelf does not make it public or invite anybody", nobody())
  const [comic] = run("reader", "series").series
  check("a copy is private until its reader shares it", shown().all === 0 && shown().private[0].id === comic.id)
  run("reader", "private", comic.id, "--off")
  check("shown distinguishes titles eligible for guests from the shelf’s public setting", shown().all === 1 && !shown().public && shown().series[0].id === comic.id)
  check("the daily limit is opt-in", limit().limit === null)
  check("a daily limit is kept across commands", limit("--gigabytes", "1").limit === 1_000_000_000 && limit().limit === 1_000_000_000)
  check("a limit never grants access", nobody())
  check("a pause is remembered", run("reader", "pause").paused && state().paused)
  check("removing the cap does not unpause or invite anybody", limit("--off").limit === null && state().paused && nobody())
  check("resuming does not grant access", !run("reader", "pause", "--off").paused && nobody())
  const link = invite("reader", at, "Guest")
  check("inviting a guest leaves the shelf closed to the public", !guests().public && guests().guests.length === 1)
  copy("guest", link)
  check("a shelf invitation includes peer downloads that the reader shares", shelf("guest")[0]?.release === shelf("reader")[0].release)
  check("keeping the download private takes it out of the guest list", run("reader", "private", comic.id).private && shown().all === 0 && shown().private[0].id === comic.id)
  copy("visitor", link)
  check("a later guest copy has no hidden chapter", shelf("visitor").length === 0)
  check("keeping a chapter private leaves the first guest’s copy intact", shelf("guest").length === 1)
  const publicLink = `http://${at}/#${keyOf(link)}`
  check("making a shelf public does not unhide the chapter", run("reader", "public").public && shown().all === 0)
  copy("visitor", publicLink)
  check("a public copy also leaves out private chapters", shelf("visitor").length === 0)
  check("removing an invitation does not close a public shelf", run("reader", "uninvite", "Guest").ended === "Guest" && guests().public && guests().guests.length === 0)
  check("the owner can include the chapter again", !run("reader", "private", comic.id, "--off").private && shown().all === 1)
  copy("visitor", publicLink)
  check("any reader of this public shelf now receives the chapter", shelf("visitor")[0]?.release === shelf("reader")[0].release)
  check("closing the public shelf does not restore the revoked invitation", !run("reader", "public", "--off").public && nobody())

  // Consent is currently at shelf scope. Check what an existing guest receives when the owner downloads later.
  const next = await share("open")
  const before = invite("open", next, "Subscriber")
  run("open", "public")
  copy("open", invite("source", from, "Second reader"))
  run("open", "look")
  copy("subscriber", `http://${next}/#${keyOf(before)}`)
  check("a public shelf leaves out subsequent peer downloads", shelf("subscriber").length === 0)
  run("open", "private", run("open", "shown").private[0].id, "--off")
  copy("subscriber", `http://${next}/#${keyOf(before)}`)
  check("and includes one once its reader shares it", shelf("subscriber")[0]?.release === shelf("reader")[0].release)
  run("open", "public", "--off")
  copy("prior", before)
  check("an existing invitation includes it too", shelf("prior")[0]?.release === shelf("reader")[0].release)
  run("open", "pause")
  run("open", "public")
  const homepage = async () => {
    const response = await fetch(`http://${next}/`, { signal: AbortSignal.timeout(5000) })
    await response.body?.cancel()
    return response.status
  }
  check("making a paused shelf public leaves guest delivery paused", await homepage() === 503)
  check("the owner's downloaded chapter stays readable while paused", shelf("open").length === 1)
  run("open", "pause", "--off")
  check("resuming restores the selected public audience", await homepage() === 200)
  run("open", "public", "--off")
  copy("late", before)
  check("the same invitation works when sharing resumes", shelf("late")[0]?.release === shelf("open")[0].release)
} finally {
  await Promise.all([...services].map(async child => { const done = once(child, "exit"); child.kill(); await done }))
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
