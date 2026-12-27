// Copies a chapter with the real program from three ferries we play ourselves, and writes down what they saw. Lines drop,
// one of them lies, the program is killed and pages rot. research/proofs/trace/check.sh gives it all to TLC.
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { fromCbz } from "../prototype/cbz.mjs"
import { share as shelf } from "../prototype/library.mjs"
import { newKey, pack } from "../prototype/pack.mjs"

const [out, read] = process.argv.slice(2), STORIES = +(process.env.STORIES ?? 24), PAGES = 5, HALF = 10_000
if (read) {
  const right = JSON.parse(readFileSync(`${out}/right.json`)), log = readFileSync(`${out}/log`, "utf8"), found = new Set([...log.matchAll(/<<"explained", (\d+)>>/g)].map(m => +m[1]))
  const lost = right.flatMap((ok, n) => ok && !found.has(n + 1) ? [n + 1] : []), fooled = right.flatMap((ok, n) => !ok && found.has(n + 1) ? [n + 1] : []), real = right.filter(Boolean).length
  console.log(lost.length ? `FAIL the model can't explain what the program did in stories ${lost}` : `ok   the model allows everything the program did, in ${real} stories`)
  console.log(fooled.length ? `FAIL it also allows stories ${fooled}, which never happened` : `ok   and none of the ${right.length - real} that were changed afterwards`)
  process.exit(lost.length || fooled.length ? 1 : 0)
}
const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-trace-"), nap = ms => new Promise(ok => setTimeout(ok, ms))
/** The same dice for the same story, so it can be played again. */
const dice = seed => n => { seed = Math.imul(seed ^ seed >>> 15, 0x2c1b3c6d) + 0x9e3779b9 | 0; return (seed ^ seed >>> 13) >>> 5 & 0xffff ? ((seed ^ seed >>> 13) >>> 5) % n : 0 }
const key = newKey(), dock = tmp + "/dock"
const pages = Array.from({ length: PAGES }, (_, n) => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.alloc(HALF * 2 - 24, n + 1)]))
const prints = pages.map(p => createHash("sha256").update(p).digest("hex"))
const release = pack(dock, key, { title: "Story", number: 1, pages: pages.map(bytes => ({ bytes, type: "image/png", alt: "" })), docks: [] })
shelf(dock, key, { name: "Ann", number: 1, items: [{ from: key.id, title: "Story", release }] })

async function tell(n) {
  const roll = dice(n * 7919 + 1), steps = [], passer = prints.flatMap((_, p) => roll(2) ? [p + 1] : []), hangs = { keeper: 2, passer: 2, liar: 1 }
  let frozen = false, life = 0
  const serve = async who => {
    const has = p => who !== "passer" || passer.includes(p), bits = Buffer.from([prints.reduce((b, _, p) => b | (has(p + 1) ? 1 << p : 0), 0)])
    const s = createServer(async (q, a) => {
      if (q.url.startsWith("/have/")) return a.writeHead(200, { "content-length": 1 }).end(bits)
      const page = prints.indexOf(q.url.slice(3)) + 1
      if (!page) { let b; try { b = readFileSync(dock + q.url) } catch { return a.writeHead(404, { "content-length": 0 }).end() } return a.writeHead(200, { "content-length": b.length }).end(b) }
      const from = Number(/bytes=(\d+)-/.exec(q.headers.range ?? "")?.[1] ?? 0), mine = life, see = saw => steps.push({ saw, page, who })
      if (from % HALF) throw Error(`it asked from byte ${from}`)
      steps.push({ saw: "ask", page, who, from: from / HALF })
      const stop = !roll(4) && hangs[who]-- > 0 ? from / HALF + roll(2) : 2
      a.writeHead(from ? 206 : 200, { "content-length": HALF * 2 - from, ...(from && { "content-range": `bytes ${from}-${HALF * 2 - 1}/${HALF * 2}` }) }); a.flushHeaders()
      for (let half = from / HALF; half < 2; half++) {
        await nap(roll(12)); while (frozen) await nap(5)
        if (mine !== life || a.destroyed) return
        if (half >= stop) { see("hung"); return a.socket.end() }
        see("sent"); await new Promise(ok => a.write(who === "liar" ? Buffer.alloc(HALF, 0xee) : pages[page - 1].subarray(half * HALF, (half + 1) * HALF), ok))
      }
      a.end()
    })
    await new Promise(ok => s.listen(0, "127.0.0.1", ok)); return { link: `http://127.0.0.1:${s.address().port}/?plain#${key.id}`, off: () => { s.close(); s.closeAllConnections() } }
  }
  const all = [await serve("keeper"), await serve("passer"), await serve("liar")], folder = `${tmp}/${n}`, data = folder + "-data"; mkdirSync(folder); mkdirSync(data)
  const ferry = (...a) => { const p = spawn(FERRY, [...a, folder, "--data", data, "--keep-free", "0"], { stdio: "ignore" }); p.done = new Promise(ok => p.on("close", ok)); return p }
  await ferry("copy", all[0].link, "--later").done; writeFileSync(`${data}/sources.json`, JSON.stringify(all.map(s => ({ link: s.link }))))
  let kills = roll(3), code = 1
  for (let tries = 0; code !== 0 && tries < 12; tries++) {
    const p = ferry("resume"), kill = kills-- > 0
    if (kill) { await nap(10 + roll(60)); frozen = true; await nap(80); p.kill("SIGKILL") }
    code = await p.done; if (code === 0) break
    life++; frozen = false; steps.push({ saw: "killed" })
    // Only a good page can rot. Changing the same byte twice would mend it.
    const kept = `${folder}/.ferry-coming/pages`, good = f => prints.includes(f) && readFileSync(`${kept}/${f}`).equals(pages[prints.indexOf(f)])
    const here = existsSync(kept) ? readdirSync(kept).filter(good).sort() : []
    if (kill && here.length && !roll(2)) { const f = here[roll(here.length)], b = readFileSync(`${kept}/${f}`); b[HALF] ^= 1; writeFileSync(`${kept}/${f}`, b); steps.push({ saw: "rotted", page: prints.indexOf(f) + 1 }) }
  }
  for (const s of all) s.off()
  const cbz = `${folder}/Story.cbz`, whole = code === 0 && existsSync(cbz) ? await fromCbz(readFileSync(cbz)) : {}
  if (whole.release?.print !== release || whole.missing) throw Error(`story ${n} didn't end well`)
  return { passer, steps: [...steps, { saw: "finished" }] }
}
/** Things the program must never do, made out of things it did. */
const twist = ({ passer, steps }, how) => {
  const at = (test, from = 0) => steps.findIndex((s, i) => i >= from && test(s)), change = (i, more) => i < 0 ? null : { passer, steps: steps.map((s, n) => n === i ? { ...s, ...more } : s) }
  return [
    () => change(at(s => s.saw === "ask" && s.from === 1), { from: 0 }), // forgets what it had
    () => change(at(s => s.saw === "ask" && s.who !== "passer" && !passer.includes(s.page)), { who: "passer" }), // asks somebody who hasn't got it
    () => { const i = at(s => s.saw === "ask"); return { passer, steps: [...steps.slice(0, i + 1), steps[i], ...steps.slice(i + 1)] } }, // asks twice
    () => { const i = steps.findLastIndex(s => s.saw === "sent" && s.who !== "liar"); return { passer, steps: steps.filter((_, n) => n !== i) } }, // finishes without a piece
  ][how]()
}
const told = []; for (let n = 0; n < STORIES; n += 6) told.push(...await Promise.all(Array.from({ length: Math.min(6, STORIES - n) }, (_, i) => tell(n + i)))) // a few at a time
const twisted = told.flatMap((s, n) => twist(s, n % 4) ?? []), tla = v => Array.isArray(v) ? `<<${v.map(tla)}>>` : typeof v === "object" ? `[${Object.entries(v).map(([k, x]) => `${k} |-> ${k === "passer" ? `{${x}}` : tla(x)}`)}]` : JSON.stringify(v)
writeFileSync(`${out}/Stories.tla`, `---- MODULE Stories ----\nStories == ${tla([...told, ...twisted]).replaceAll("],[passer", "],\n[passer")}\n====\n`); writeFileSync(`${out}/right.json`, JSON.stringify([...told.map(() => true), ...twisted.map(() => false)]))
const count = saw => told.flatMap(s => s.steps).filter(s => s.saw === saw).length
console.log(`told ${told.length} stories: ${count("ask")} questions, ${count("hung")} dropped lines, ${count("killed")} times it stopped halfway and ${count("rotted")} rotten pages`)
rmSync(tmp, { recursive: true, force: true })
