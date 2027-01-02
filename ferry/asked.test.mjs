// A whole shelf on its way to a phone over a slow line: turning it off stops it, and a chapter you open comes first. Real
// ferries, checked from outside. node ferry/asked.test.mjs
import { mkdirSync } from "node:fs"
import { devices } from "./everywhere.mjs"

const { tmp, stops, T, exit, wait, until, ferry, share, files, has, book, add, works, slowly, through } = devices("asked")

for (const who of ["mac", "pad"]) mkdirSync(`${tmp}/${who}`)
const macAt = await share("mac"); const padPort = new URL(await share("pad")).port, macPort = new URL(macAt).port
await ferry("pad", "sync", "--as", "phone"); await ferry("pad", "join", (await ferry("mac", "pair")).is.link); await ferry("pad", "sync", "--shelves"); await ferry("mac", "sync")
const find = async (who, name) => { const [series, label] = name.split("/"); return (await works(who)).find(w => w.series === series && w.label === label) }
// What `ferry sync` chose is heard by the one that's sharing once it starts again, or within a minute.
const all = async () => { await ferry("pad", "sync", "--bring", "all", "--shelves"); await stops.get("pad")(); await share("pad", padPort) }
const MANY = 24, came = () => files("pad").filter(f => f.startsWith("Long/")).length
for (let n = 1; n <= MANY; n++) add("mac", `Long/Chapter ${n}`, book(4, 400_000))
await ferry("mac", "look"); const line = await slowly(macPort); await through("pad", "mac", line)
await all(); await until(() => came() >= 3)
{ await ferry("pad", "sync", "--bring", "none"); await wait(1500); const then = came(); await wait(4000)
  T("turning it off stops what was still coming", then >= 3 && then < MANY / 2 && came() === then, `${then}, then ${came()} of ${MANY}`)
  const one = await find("pad", "Long/Chapter 20"), two = has("pad", "Long/Chapter 20"); await ferry("pad", "resume", "--id", one.release, "--ahead", "0")
  T("one you open still comes", !two && has("pad", "Long/Chapter 20") && came() === then + 1, `${came()} of ${MANY}`) }
{ const before = came(); await all(); await until(() => came() > before)
  const last = await find("pad", "Long/Chapter 24"), then = came(), one = await find("pad", "Long/Chapter 22"); await ferry("pad", "resume", "--id", last.release, "--later")
  const first = await until(() => has("pad", "Long/Chapter 24")) && came(); T("one you open comes next, though everything else was already on its way", then < MANY - 4 && first && first <= then + 3, `${then} here when it was opened, ${first} when it came, of ${MANY}`)
  const from = came()
  const opened = ferry("pad", "resume", "--id", one.release, "--ahead", "1").then(() => came())
  const here = await until(() => has("pad", "Long/Chapter 22")) && came(), both = await until(() => has("pad", "Long/Chapter 23")) && came(), back = await opened
  T("one you open doesn't wait for everything else, and nor does the next", from < MANY - 7 && here && both && here <= from + 4 && both <= from + 6, `${from} here when it was opened, ${here} when it came, ${both} with the next, of ${MANY}`)
  T("and whoever asked isn't kept waiting for the rest", back < MANY, `${back} of ${MANY}`)
  T("turning it on again brings the rest", await until(() => came() === MANY, 60000), `${came()} of ${MANY}`) }
line.close(); exit()
