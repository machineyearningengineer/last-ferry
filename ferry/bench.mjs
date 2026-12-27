// How fast is it, and how many hands should it use? Makes 2.4 GB of chapters, so it needs about 8 GB free. node ferry/bench.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync, execFileSync } from "node:child_process"; import { randomBytes } from "node:crypto"; import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"; import { cpus, tmpdir } from "node:os"; import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"
const FERRY = fileURLToPath(new URL("../target/release/ferry", import.meta.url)), tmp = mkdtempSync(tmpdir() + "/ferry-bench-"), A = tmp + "/a", GB = 240 * 20 * 500 * 1024 / 1e9
const timed = (cmd, ...a) => {
  const t = performance.now(), r = spawnSync(cmd, a, { encoding: "utf8", maxBuffer: 1e8 })
  if (r.error) throw r.error
  if (r.status !== 0) throw Error(cmd + " failed (" + (r.signal ?? r.status) + ") " + (r.stderr || r.stdout))
  return (performance.now() - t) / 1000
}
try {
  mkdirSync(A); const png = Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"); for (let c = 0; c < 240; c++) writeFileSync(`${A}/Chapter ${c + 1}.cbz`, zip(Array.from({ length: 20 }, (_, i) => { const b = randomBytes(500 * 1024); png.copy(b); return [`${i + 1}.png`, b] })))
  console.log(`${cpus()[0].model}, ${process.platform}. ${GB.toFixed(1)} GB in 240 CBZ files, already in memory`); const say = (n, s) => console.log(`${n}: ${s.toFixed(2)} s, ${(GB / s).toFixed(1)} GB/s`)
  timed(FERRY, "look", A, "--data", tmp + "/d"); for (const n of [1, 2, 4, 8, 16]) say(`fingerprint every page, ${n} at once`, Math.min(...[1, 2, 3].map(() => timed(FERRY, "look", A, "--again", "--hands", n, "--data", tmp + "/d"))))
  await new Promise(r => setTimeout(r, 2500)); timed(FERRY, "look", A, "--data", tmp + "/d"); console.log(`look again when nothing changed: ${(timed(FERRY, "look", A, "--data", tmp + "/d") * 1000).toFixed(0)} ms`)
  mkdirSync(tmp + "/u"); const t = performance.now(); for (let c = 1; c <= 240; c++) execFileSync("unzip", ["-q", "-o", `${A}/Chapter ${c}.cbz`, "-d", `${tmp}/u/${c}`]); say(`the usual way, unpacking to a new ${GB.toFixed(1)} GB (no checking)`, (performance.now() - t) / 1000); rmSync(tmp + "/u", { recursive: true })
  const p = spawn(FERRY, ["share", A, "--port", "0", "--data", tmp + "/d"]), link = await invited(FERRY, p, A, tmp + "/d"); say("copy the whole shelf between two ferries, checked and saved", timed(FERRY, "copy", link, tmp + "/b", "--data", tmp + "/e", "--keep-free", "2"))
  console.log(`memory used while sharing it: ${(+spawnSync("ps", ["-o", "rss=", "-p", p.pid], { encoding: "utf8" }).stdout / 1024).toFixed(0)} MB`); p.kill()
} finally { rmSync(tmp, { recursive: true, force: true }) }
