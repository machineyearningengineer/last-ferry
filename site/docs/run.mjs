// Runs every example in the docs for real and returns what each one printed. A broken example stops the build.
// The code you see is the code that ran. Only stand-in names (KEY, https://dock.example) are swapped for real ones, then swapped back.
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createServer } from "node:http"
import { once } from "node:events"
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { newKey, pack } from "../../prototype/pack.mjs"
import { share } from "../../prototype/library.mjs"

const here = new URL("examples/", import.meta.url), proto = fileURLToPath(new URL("../../prototype", import.meta.url))
/** A small file server that understands Range. `cut` makes it hang up at that byte on each /f/ request. */
const serve = async (dir, cut) => {
  const s = createServer((q, a) => {
    let b; try { b = readFileSync(dir + q.url) } catch { return a.writeHead(404).end() }
    const from = +(/^bytes=(\d+)-$/.exec(q.headers.range ?? "")?.[1] ?? 0)
    a.writeHead(from ? 206 : 200, { "content-length": b.length - from, ...from ? { "content-range": `bytes ${from}-${b.length - 1}/${b.length}` } : {} })
    if (cut && q.url.startsWith("/f/")) return a.write(b.subarray(0, cut), () => setTimeout(() => a.destroy(), 50)); a.end(b.subarray(from))
  }); s.listen(0, "127.0.0.1"); await once(s, "listening"); return { url: `http://127.0.0.1:${s.address().port}`, stop: () => { s.close(); s.closeAllConnections() } }
}
export async function examples() {
  const tmp = mkdtempSync(tmpdir() + "/ferry-docs-"), dock = tmp + "/dock", key = newKey(), owner = newKey(), art = n => ({ bytes: readFileSync(`${proto}/page${n}.webp`), type: "image/webp", alt: `Page ${n}` })
  const chapters = [["1", [1, 2]], ["1.5", [2, 3]], ["Extra", [3, 1]], ["2", [1, 2, 3]]].map(([label, pages], i) => ({ label, print: pack(dock, key, { title: "The Last Ferry", number: i + 1, docks: [], pages: pages.map(art) }) }))
  share(dock, owner, { name: "Harbour shelf", number: 1, items: chapters.map(c => ({ from: key.id, release: c.print, title: "The Last Ferry", series: "The Last Ferry", label: c.label })) })
  const release = chapters.at(-1).print, page = JSON.parse(JSON.parse(readFileSync(`${dock}/f/${release}`)).body).files[0]
  mkdirSync(tmp + "/my-library/f", { recursive: true }); copyFileSync(`${dock}/f/${page.print}`, `${tmp}/my-library/f/${page.print}`) // one page is already here
  symlinkSync(proto, tmp + "/prototype"); writeFileSync(tmp + "/package.json", '{"type":"module"}')
  const good = await serve(dock), gone = await serve(dock, 9000)
  const swaps = [["https://dock.example", good.url], ["https://gone.example", gone.url], ["LIBRARY_KEY", owner.id], ["PAGE_BYTES", String(page.bytes)], ["RELEASE", release], ["PAGE", page.print], ["KEY", key.id]]
  const inward = s => swaps.reduce((t, [a, b]) => t.replaceAll(a, b), s), outward = s => swaps.filter(([a]) => a !== "PAGE_BYTES").reduce((t, [a, b]) => t.replaceAll(b, a).replaceAll(b.slice(0, 8) + "…", a + "…"), s).replaceAll(new URL(good.url).host, "dock.example")
  // Keys and seals are thousands of characters nobody reads. Say how long each one is instead.
  const brief = s => s.replace(/[\w-]{80,}/g, all => `${all.slice(0, 12)}… (${(all.length - 12).toLocaleString("en-GB")} more)`)
  const run = async file => {
    // Links only carry HTTPS addresses, so that example keeps its stand-in address.
    const code = readFileSync(new URL(file, here), "utf8"), real = file === "link.mjs" ? code.replaceAll("KEY", key.id) : inward(code), sh = file.endsWith(".sh"); writeFileSync(`${tmp}/${file}`, real)
    const kid = spawn(sh ? "sh" : process.execPath, [file], { cwd: tmp, timeout: 60000 }); let out = "", err = ""; kid.stdout.on("data", d => out += d); kid.stderr.on("data", d => err += d)
    const [exit, signal] = await once(kid, "close"); if (exit !== 0 || !out.trim()) throw Error(`The docs example ${file} doesn't work\n${signal || err || "It printed nothing"}`)
    if (/127\.0\.0\.1|ferry-docs-|undefined/.test(outward(out))) throw Error(`The docs example ${file} shows something it shouldn't:\n${outward(out)}`)
    const said = brief(outward(out).trim()); if (said.length > 600 || said.split("\n").length > 12) throw Error(`The docs example ${file} prints too much to read:\n${said}`)
    return [file.split(".")[0], { code: code.trim(), out: said, lang: sh ? "sh" : "js" }]
  }
  try { return Object.fromEntries(await Promise.all(readdirSync(here).map(run))) } finally { good.stop(); gone.stop(); rmSync(tmp, { recursive: true }) }
}
if (process.argv[1] === fileURLToPath(new URL(import.meta.url))) for (const [n, e] of Object.entries(await examples())) console.log(`== ${n}\n${e.out}\n`)
