// Run every test. Save the transcripts used by the site and published measurements.
// The sharing tests measure time, so each of those runs alone after the others finish.
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { writeFileSync } from "node:fs"

const here = fileURLToPath(new URL(".", import.meta.url))
const together = [["dock", "test.mjs"], ["library", "library.test.mjs"], ["extras", "extras.test.mjs"], ["open", "open.test.mjs"], ["format", "format.test.mjs"], ["community", "community.test.mjs"], ["community-rules", "community-rules.test.mjs"], ["community-store", "community-store.test.mjs"], ["community-migration", "../research/community-migration.mjs"], ["discussion-pages", "discussion-pages.test.mjs"], ["supporters", "../research/supporters.mjs"], ["line", "line.test.mjs"], ["shelf", "shelf.test.mjs"], ["tree", "tree.mjs"], ["budget", "budget.test.mjs"], ["scale", "scale.mjs"], ["pieces", "../research/shards.test.mjs"]]
const run = (file, ...args) => new Promise(done => {
  let said = ""; const kid = spawn(process.execPath, [here + file, ...args], { timeout: 300000 })
  kid.stdout.on("data", d => said += d); kid.stderr.on("data", d => said += d); kid.on("close", code => done({ said, ok: code === 0 }))
})
let failed = 0, checks = 0
function report(name, { said, ok }) {
  const n = said.match(/^ok/gm)?.length ?? 0; checks += n; failed += !ok
  if (ok && !["community", "dock", "open", "format"].includes(name)) writeFileSync(`${here}results/${name}.txt`, said)
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${n ? `, ${n} checks` : ""}`); if (!ok) console.log(said)
}
await Promise.all(together.map(async ([name, file]) => report(name, await run(file))))
const broken = await run("swarm.test.mjs", "break"), speed = await run("swarm.test.mjs", "speed")
report("swarm", { said: broken.said + speed.said, ok: broken.ok && speed.ok })
console.log(failed ? `${failed} failed` : `All passed, ${checks} checks`); process.exit(failed ? 1 : 0)
