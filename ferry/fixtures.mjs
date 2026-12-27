// Disposable CLI test folders. Wait for both streams before reading the result.
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"

export const command = (ferry, tmp, json = false) => (who, name, ...args) => new Promise((ok, no) => {
  const p = spawn(ferry, [name, ...args, `${tmp}/${who}`, ...(json ? ["--json"] : []), "--data", `${tmp}/${who}-data`])
  let said = "", wrong = ""
  p.on("error", no)
  p.stdout.on("data", d => said += d)
  p.stderr.on("data", d => { if (json) wrong += d; else said += d })
  p.on("close", code => {
    if (!json) return ok({ code, said })
    let is = {}
    try { is = JSON.parse(said) } catch {}
    ok({ code, is, said: said + wrong })
  })
})

export function reporter() {
  let bad = 0
  const check = (name, ok, more = "") => {
    bad += !ok
    console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`)
  }
  return { check, exit: () => process.exit(bad ? 1 : 0) }
}
export const png = size => () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(size)])
