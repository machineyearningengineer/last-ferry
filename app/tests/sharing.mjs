// Run with node app/tests/fixtures.mjs --sharing. A private fixture and loopback only.
// Use a guest URL without the owner's pass. Nothing here needs a guest identity or an invitation.
import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { once } from "node:events"
import { join } from "node:path"
import { setTimeout as wait } from "node:timers/promises"
import { own } from "../../ferry/invited.mjs"

export async function exercise({ app, call, dir, root, ferry, page, print }) {
  const host = spawn(ferry, ["share", root, "--port", "0", "--data", join(dir, "Index")], {
    env: { ...process.env, HOME: dir },
  })
  try {
    const endpoint = await new Promise((resolve, reject) => {
      const fail = () => reject(Error("The loopback publisher didn't start"))
      const timer = setTimeout(fail, 30000)
      host.once("error", fail).once("exit", () => { clearTimeout(timer); fail() })
      let seen = ""
      for (const stream of [host.stdout, host.stderr]) stream.on("data", chunk => {
        if (seen === null) return
        seen += chunk
        const url = own(seen)
        if (url) { seen = null; clearTimeout(timer); resolve(new URL(url).origin) }
      })
    })
    const get = () => fetch(endpoint + "/f/" + print, { signal: AbortSignal.timeout(5000) })
    const guest = async status => {
      const r = await get()
      assert.equal(r.status, status)
      const bytes = Buffer.from(await r.arrayBuffer())
      if (status === 200) assert.deepEqual(bytes, page)
    }
    await guest(404)
    assert.equal((await app.sharing(0)).audience, "none")
    const [book] = (await app.shelf("", "", "name")).series
    const { pile } = JSON.parse(call("pile", { name: "Test pile", series: book.id }))
    const invite = (...args) => execFileSync(ferry, ["invite", ...args, "--at", new URL(endpoint).host,
      root, "--data", join(dir, "Index"), "--json"], {
      env: { ...process.env, HOME: dir }, stdio: "ignore", timeout: 30000,
    })
    invite("Pile guest", "--pile", pile.id)
    assert.equal((await app.sharing(0)).audience, "piles")
    invite("Shelf guest")
    assert.equal((await app.sharing(0)).audience, "shelf")
    await guest(404)
    call("public")
    assert.equal((await app.sharing(0)).audience, "public")
    assert.equal((await app.sharing(0)).enabled, true)
    await guest(200)
    const until = async n => {
      const deadline = Date.now() + 9000
      while ((await app.sharing(0)).recent !== n) {
        assert(Date.now() < deadline, "Guest activity did not settle")
        await wait(250)
      }
    }
    await until(1)
    const active = await app.sharing(0)
    assert(active.sent > 0 && active.today !== "0 bytes")
    assert.equal((await app.shelf("", "", "name")).series[0].sending, true)
    assert.equal(await app.pauseSharing(true), true)
    await guest(503)
    const paused = await app.sharing(0)
    assert.equal(paused.paused, true)
    assert.equal(paused.audience, "public")
    assert.equal(paused.sent, active.sent)
    await until(0)
    assert.equal((await app.shelf("", "", "name")).series[0].sending, false)
    assert.equal(await app.pauseSharing(false), false)
    await guest(200)
    await until(1)
    console.log("Guest activity lights the cover, expires when idle and resumes after a verified pause.")
  } finally {
    if (host.pid && host.exitCode === null && host.signalCode === null) {
      const stopped = once(host, "exit")
      host.kill("SIGTERM")
      await stopped
    }
  }
}
