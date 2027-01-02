// What the app passes on about a recovery code, and which folders are pointed out because they may be lost with the phone.
import assert from "node:assert/strict"
import { registerHooks } from "node:module"

let chosen = "", said = {}
export async function carried() { return chosen }
export async function ask({ name }) {
  assert.equal(name, "recovery")
  return JSON.stringify({ state: "none", waiting: false, pending: false, asks: false, at: null, older: [], others: [], invited: false, hosts: false, ...said })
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
  const { recoveryNow, checkCode, getEverythingBack } = await import("../app.ts").finally(() => hook.deregister())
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
  said = { state: "late", why: "your notes haven't arrived", older: ["/away"], others: ["Desk"], invited: true, hosts: true }
  const { why, older, paired, invited, hosts } = await recoveryNow(0)
  assert.deepEqual([why, older, paired, invited, hosts], ["Your notes haven't arrived", true, true, true, true])
  for (const key of [false, true]) {
    said = { state: "works", stolen: true, key, left: false, older: ["/away"], others: ["Desk"] }
    const typed = await checkCode("AAAA")
    assert.deepEqual([typed.works, typed.stolen, typed.key, typed.older, typed.paired], [true, true, key, true, true])
  }
  console.log("ok   what a shut-out didn't do is passed on")
  said = { back: false, others: [], replaces: true }
  assert.deepEqual(await getEverythingBack("AAAA", false), { back: false, here: false, left: false, others: [], replaces: true, shut: false })
  console.log("ok   a name that would be replaced is asked about")
}
check()
