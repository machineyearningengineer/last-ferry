// Limits on what one bar of signal has to carry. A change that makes Ferry heavier fails here, so it's a choice and not a drift.
import { createServer } from "node:http"
import { once } from "node:events"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { gzipSync } from "node:zlib"
import { tmpdir } from "node:os"
import { newKey, pack } from "./pack.mjs"
import { open, page } from "./ferry.js"

let bad = 0; const T = (name, got, most, unit) => { bad += got > most; console.log(`${got > most ? "FAIL" : "ok  "} ${name}: ${got} ${unit}, limit ${most}`) }
const dir = mkdtempSync(tmpdir() + "/ferry-"), key = newKey(), asks = []
pack(dir, key, { title: "The Last Ferry", number: 1, docks: ["https://dock.example"], pages: Array.from({ length: 40 }, (_, i) => ({ bytes: Buffer.alloc(2000, i + 1), type: "image/webp", alt: `Page ${i + 1}` })) })
const s = createServer((q, a) => { const b = readFileSync(dir + q.url); asks.push([q.url, b.length]); a.end(b) }).listen(0); await once(s, "listening")
const release = await open(key.id, ["http://localhost:" + s.address().port]); await page(release, 0)
const client = readFileSync(new URL("ferry.js", import.meta.url)), sent = asks.filter(([u]) => !u.startsWith("/f/")).reduce((n, [, b]) => n + b, 0)
T("requests before the first page shows", asks.length, 3, "requests"); T("lists for a 40-page chapter", sent, 8000, "bytes"); T("the web client, compressed", gzipSync(client).length, 4096, "bytes"); T("nothing is asked for twice", new Set(asks.map(a => a[0])).size === asks.length ? 0 : 1, 0, "repeats")
s.close(); s.closeAllConnections(); rmSync(dir, { recursive: true }); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
