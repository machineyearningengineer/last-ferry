// What you deleted or changed on one device doesn't come back from another, checked from outside with real ferries.
// node ferry/stays.test.mjs
import { mkdirSync, readdirSync, rmSync } from "node:fs"
import { zip } from "../prototype/onefile.mjs"
import { devices } from "./everywhere.mjs"
import { png } from "./fixtures.mjs"

const { tmp, stops, T, exit, wait, until, ferry, share, files, has, add, works } = devices("stays")

// The phone lists everything and fetches what you open, as it does unless you say so.
for (const who of ["mac", "pad"]) mkdirSync(`${tmp}/${who}`)
for (const name of ["One/Chapter 1", "One/Chapter 2"]) add("mac", name)
const macAt = await share("mac"); await share("pad"); const macPort = new URL(macAt).port
await ferry("pad", "sync", "--as", "phone"); await ferry("pad", "join", (await ferry("mac", "pair")).is.link); await ferry("pad", "sync", "--shelves"); await ferry("mac", "sync")
const find = async (who, name) => { const [series, label] = name.split("/"); return (await works(who)).find(w => w.series === series && w.label === label) }
// Once something added later has come from the phone, whatever else was coming would have too.
let round = 0
const after = async () => { const name = `Later/Chapter ${++round}`; add("pad", name); const came = await until(() => has("mac", name)); await wait(1500); return came }
{ const one = await find("pad", "One/Chapter 1"); await ferry("pad", "resume", "--id", one.release, "--ahead", "0")
  const opened = await until(() => has("pad", "One/Chapter 1")); rmSync(`${tmp}/mac/One/Chapter 1.cbz`); await ferry("mac", "look")
  T("one you deleted here stays deleted, though you opened it on the phone", opened && await after() && !has("mac", "One/Chapter 1"), files("mac").join()) }
{ await ferry("pad", "sync", "--bring", "all", "--shelves"); const came = await until(() => has("pad", "One/Chapter 2"))
  const raw = Array.from({ length: 4 }, png(20000)), pages = raw.map((b, n) => [`${n + 1}.png`, b]); add("mac", "One/Chapter 3", zip(pages)); await ferry("mac", "look")
  const both = await until(() => has("pad", "One/Chapter 3")); add("mac", "One/Chapter 3", zip(pages.slice(0, 3))); await ferry("mac", "look")
  T("the old version of one you changed doesn't come back either", came && both && await after() && !files("mac").some(f => f.includes("(2)")) && files("mac").filter(f => f.startsWith("One/")).join() === "One/Chapter 2.cbz,One/Chapter 3.cbz", files("mac").join()) }
{ await ferry("pad", "sync", "--bring", "none"); const name = `Later/Chapter ${round}`; rmSync(`${tmp}/mac/${name}.cbz`); await ferry("mac", "look"); const stayed = await after() && !has("mac", name)
  await stops.get("mac")(); for (const f of readdirSync(`${tmp}/mac-data`)) if (/^[0-9a-f]{16}-[0-9a-f]{8}\.db/.test(f)) rmSync(`${tmp}/mac-data/${f}`)
  await share("mac", macPort); T("and a new index doesn't forget that", stayed && await after() && !has("mac", name) && !has("mac", "One/Chapter 1"), files("mac").join()) }
exit()
