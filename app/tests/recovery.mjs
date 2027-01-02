// Which folders for a recovery code are pointed out, because they may be lost with the phone.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

let chosen = ""
export async function carried() { return chosen }
export async function ask({ name }) {
  assert.equal(name, "recovery")
  return JSON.stringify({ state: "none", waiting: false, pending: false, asks: false, at: null })
}
function unexpected() { throw Error("Unexpected bridge call") }
export { unexpected as pointed, unexpected as steer, unexpected as bare, unexpected as discussion, unexpected as draft, unexpected as fill, unexpected as folder, unexpected as hug, unexpected as letters, unexpected as lingers, unexpected as notebookPlace,
  unexpected as open, unexpected as round, unexpected as save, unexpected as streamPage, unexpected as uncarry, unexpected as unveil }

async function check() {
  const hook = registerHooks({
    resolve(name, context, next) {
      return name === "local/ferry" ? { url: import.meta.url, shortCircuit: true } : next(name, context)
    },
  })
  const { recoveryNow } = await import("../app.ts").finally(() => hook.deregister())
  const files = "/private/var/mobile/Containers/Shared/AppGroup/1A/File Provider Storage"
  for (const [at, folder, near] of [
    ["", "", false],
    [files, "Files", true],
    [`${files}/Ferry`, "Ferry", true],
    ["/private/var/mobile/Containers/Data/Application/2B/Documents/Ferry/", "Ferry", true],
    ["/private/var/mobile/Library/Mobile Documents/com~apple~CloudDocs/Ferry/", "Ferry", false],
    ["/Volumes/Spare/Ferry", "Ferry", false],
  ]) {
    chosen = at
    const now = await recoveryNow(0)
    assert.deepEqual([now.folder, now.near], [folder, near], at)
  }
  console.log("ok   a recovery folder that may be lost with the phone")
}
check()
