// A beacon's news feed. It says "this publisher has a new release" and nothing else. Listeners check the seal themselves.
import { createServer } from "node:http"; import { newer, signed } from "./ferry.js"
export function beacon() {
  const newest = new Map, ears = new Set; let at = 0
  const line = e => `id: ${e.at}\nevent: release\ndata: ${e.raw}\n\n`
  const hear = async raw => { const by = JSON.parse(JSON.parse(raw).body).by, it = await signed(Buffer.from(raw), by); if (it.kind !== "latest" || newer(it, newest.get(by) ?? { lock: 0, number: 0 }) <= 0) return 409
    const e = { at: ++at, by, lock: it.lock, number: it.number, raw }; newest.set(by, e); for (const x of ears) if (!x.want || x.want.has(by)) x.res.write(line(e)); return 202 }
  const server = createServer((q, a) => { const u = new URL(q.url, "http://x")
    if (q.method === "POST") { let b = ""; q.on("data", d => { if ((b += d).length > 8192) q.destroy() }).on("end", () => hear(b).then(c => a.writeHead(c).end(), () => a.writeHead(400).end())); return }
    const want = u.searchParams.has("follow") ? new Set(u.searchParams.get("follow").split(",")) : null, since = +(q.headers["last-event-id"] ?? 0), x = { res: a, want }
    a.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store", "access-control-allow-origin": "*" }); a.flushHeaders()
    for (const e of [...newest.values()].sort((m, n) => m.at - n.at)) if (e.at > since && (!want || want.has(e.by))) a.write(line(e)) // only the newest per publisher, so catching up is short
    ears.add(x); q.on("close", () => ears.delete(x)) })
  return { server, ears }
}
/** Listen. Reconnects from the last thing heard. `on` gets only notes the publisher really signed. */
export function listen(url, on, { stop, wait = 200 } = {}) { let last = 0; (async () => { while (!stop?.aborted) { try { const r = await fetch(url, { signal: stop, headers: { "last-event-id": String(last) } }), read = r.body.pipeThrough(new TextDecoderStream).getReader(); let b = ""
  for (;;) { const { done, value } = await read.read(); if (done) break; b += value; for (let i; (i = b.indexOf("\n\n")) >= 0; b = b.slice(i + 2)) { const f = Object.fromEntries(b.slice(0, i).split("\n").map(l => [l.slice(0, l.indexOf(":")), l.slice(l.indexOf(":") + 2)])); last = +f.id; try { const by = JSON.parse(JSON.parse(f.data).body).by; await on(await signed(Buffer.from(f.data), by), last) } catch {} } if (b.length > 65536) throw Error("too long") } } catch {} if (!stop?.aborted) await new Promise(r => setTimeout(r, wait)) } })() }
