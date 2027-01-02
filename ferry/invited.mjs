// What a test needs to be let in: a link of its own, and how to show it. Written from spec/README.md, not from our Rust.
import { connect as secure } from "node:tls"
import { spawn } from "node:child_process"
import { createHash, createHmac, hkdfSync, randomBytes } from "node:crypto"

/** Your own page, as `ferry share` prints it, without the last slash. The secret in it is what shows it's you. */
export const own = said => /http:\/\/127\.0\.0\.1:\d+\/[0-9a-f]{32}(?=\/)/.exec(said)?.[0]
const pages = new Map

/** Waits for `ferry share` to be up, then has it invite somebody. The link is what a person would be sent. */
export const link = (ferry, p, folder, data) => new Promise(ok => {
  let said = "", asked = false
  for (const out of [p.stdout, p.stderr]) out?.on("data", d => {
    said += d
    const page = own(said), port = page && new URL(page).port
    if (port && !asked) { asked = true; pages.set(port, page); invite(ferry, folder, data, `127.0.0.1:${port}`).then(ok) }
  })
})
export const invite = (ferry, folder, data, at, name = `friend ${randomBytes(6).toString("hex")}`) => new Promise((ok, no) => {
  const p = spawn(ferry, ["invite", name, folder, "--at", at, "--json", "--data", data]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", code => code ? no(Error(wrong)) : ok(JSON.parse(said).link))
})
/** The same place for its owner, on this computer. */
export const near = link => pages.get(new URL(link).port)
export const keyOf = link => link.split("#")[1]
/** What a guest says first. `line` is what only the two ends of this private line know. */
export const proof = (link, line) => createHmac("sha256", createHash("sha256").update(Buffer.from(/invite=([0-9a-f]{64})/.exec(link)[1], "hex")).digest())
  .update(`ferry line 1 guest ${keyOf(link)} ${line}`).digest("hex")

/** The same from one of your own devices. `secret` is what they all share. */
const device = (secret, key, line) => createHmac("sha256", Buffer.from(hkdfSync("sha512", secret, "ferry devices 1", "way in", 32)))
  .update(`ferry line 1 device ${key} ${line}`).digest("hex")

/** A test guest can also visit before receiving a link. */
export const guest = async (at, link) => {
  const [host, port] = at.split(":"), s = await new Promise((ok, no) => { const s = secure({ port, host, rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
  const ask = (path, method = "GET") => new Promise(ok => {
    if (s.destroyed) throw new Error("The test connection closed before the next request")
    let got = Buffer.alloc(0)
    const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
    const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && (method === "HEAD" || got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1])) over() }
    s.on("data", more); s.on("close", over); s.write(`${method} ${path} HTTP/1.1\r\nhost: ${at}\r\n\r\n`)
  })
  const only = createHash("sha256").update(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))).digest("hex")
  if (link) await ask(`/line/${proof(link, only)}`)
  /** Asks for something and stops reading once it starts. What they're sending stays with them until this line ends. */
  const taste = path => new Promise(ok => { s.once("close", () => ok(0)); s.once("data", d => { s.pause(); ok(+d.toString("latin1").slice(9, 12)) }); s.write(`GET ${path} HTTP/1.1\r\nhost: ${at}\r\n\r\n`) })
  return { ask, taste, device: (secret, key) => ask(`/line/${device(secret, key, only)}`), end: () => s.destroy() }
}
