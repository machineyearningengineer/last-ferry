// What a test needs to be let in: a link of its own, and how to show it. Written from spec/README.md, not from our Rust.
import { spawn } from "node:child_process"
import { createHash, createHmac, randomBytes } from "node:crypto"

/** Waits for `ferry share` to be up, then has it invite somebody. The link is what a person would be sent. */
export const link = (ferry, p, folder, data) => new Promise(ok => {
  let said = "", asked = false
  for (const out of [p.stdout, p.stderr]) out?.on("data", d => {
    said += d
    const port = /http:\/\/localhost:(\d+)\//.exec(said)?.[1]
    if (port && !asked) { asked = true; invite(ferry, folder, data, `127.0.0.1:${port}`).then(ok) }
  })
})
export const invite = (ferry, folder, data, at, name = `friend ${randomBytes(6).toString("hex")}`) => new Promise((ok, no) => {
  const p = spawn(ferry, ["invite", name, folder, "--at", at, "--json", "--data", data]); let said = "", wrong = ""
  p.stdout.on("data", d => said += d); p.stderr.on("data", d => wrong += d); p.on("close", code => code ? no(Error(wrong)) : ok(JSON.parse(said).link))
})
/** The same place for a browser on this computer. */
export const near = link => `http://${new URL(link).host}`
export const keyOf = link => link.split("#")[1]
/** What a guest says first. `line` is what only the two ends of this private line know. */
export const proof = (link, line) => createHmac("sha256", createHash("sha256").update(Buffer.from(/invite=([0-9a-f]{64})/.exec(link)[1], "hex")).digest())
  .update(`ferry line 1 guest ${keyOf(link)} ${line}`).digest("hex")
