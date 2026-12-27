import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdtempSync, readdirSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { Diagnostics } from "./client.mjs"
import { localReceiver } from "./receiver.mjs"

test("a lost acknowledgement and retry contribute one batch to the denominator", async t => {
  const original = process.env.DO_NOT_TRACK
  delete process.env.DO_NOT_TRACK
  t.after(() => { if (original !== undefined) process.env.DO_NOT_TRACK = original })
  const service = localReceiver()
  t.after(service.manage.close)
  const options = { build:"1.0.1", platform:"mac" }
  for (let i=0;i<5;i++) {
    let first = true
    const client = new Diagnostics({...options, send(batch) {
      const receipt = service.submit.counts(JSON.stringify(batch))
      if (first) {
        first = false
        throw Error("Simulated lost acknowledgement")
      }
      return receipt
    }})
    assert.equal(client.record("open","ok"),false)
    client.setEnabled(true)
    client.record("open","slow")
    client.record("open","ok")
    assert.equal(await client.flush(),"retry")
    assert.equal(await client.flush(),"duplicate")
    assert.deepEqual(client.preview(),[])
  }
  assert.deepEqual(service.summary(),[{
    ...options, action:"open", attempts:10, reports:5, outcomes:{ok:5,slow:5}, issues:5, issueRate:0.5
  }])
  assert.deepEqual(service.review(),[])
})

test("the synthetic service writes no working files, backups or console logs", t => {
  const dir = mkdtempSync(join(tmpdir(),"ferry-no-reports-"))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  const module = new URL("./receiver.mjs",import.meta.url).href
  const result = spawnSync(process.execPath,["--input-type=module","-e", `
    import { localReceiver } from ${JSON.stringify(module)}
    const service = localReceiver()
    const id = crypto.randomUUID()
    const data = { id, build:"1.0.0", category:"bug", observed:"Synthetic private example",
      expected:"", reproduction:"", workaround:"" }
    if (service.submit.feedback(JSON.stringify(data)).status !== "accepted") process.exit(1)
    service.submit.counts(JSON.stringify(data))
    if (!service.manage.deleteFeedback(id) || service.review().length) process.exit(2)
    service.manage.close()
  `],{ cwd:dir, env:{HOME:dir,TMPDIR:dir}, encoding:"utf8" })
  assert.equal(result.status,0)
  assert.equal(result.stdout,"")
  assert.equal(result.stderr,"")
  assert.deepEqual(readdirSync(dir),[])
})
