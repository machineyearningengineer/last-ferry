// A committed decision survives an abrupt exit. A stale process cannot replace a newer decision.
import assert from "node:assert/strict"
import { mkdtempSync, rmSync, statSync, existsSync } from "node:fs"
import { join } from "node:path"
import { tmpdir } from "node:os"
import { spawnSync } from "node:child_process"
import { once } from "node:events"
import { newKey } from "./pack.mjs"
import { speaker } from "./community.mjs"
import { openCommunity } from "./community-store.mjs"

const base = mkdtempSync(join(tmpdir(), "ferry-community-"))
const file = join(base,"private.db"), owner = newKey(), writer = newKey(), mod = newKey()
const boss = speaker(owner,owner.id), reader = speaker(writer,owner.id), judge = speaker(mod,owner.id)
const about = "2".repeat(64), options = {door:"open", perMinute:30}
const post = say => reader("comment",{name:"Reader",about,say})
try {
  await assert.rejects(openCommunity(file,owner,options))
  assert(!existsSync(file))
  const first = await openCommunity(file,owner,options,{create:true})
  assert.equal(statSync(file).mode & 0o077,0)
  await assert.rejects(openCommunity(file,owner,options,{create:true}))
  const room = first.room
  const original = await room.hear(post("Keep this"))
  assert.equal(room.waiting().length,1)
  await room.hear(judge("wish",{work:"Tide"}))
  await room.hear(boss("role",{who:mod.id,role:"moderator"}))
  await room.hear(judge("show",{comment:original}))
  await assert.rejects(room.hear(judge("rules",{policy:{preset:"lively"}})),/owner/)
  await room.hear(boss("rules",{policy:{preset:"quiet"}}))
  const id = await room.hear(post("Erase this"))
  assert.equal(room.waiting()[0].id,id)
  await assert.rejects(room.hear(judge("erase",{comment:id})),/owner/)
  const prior = first.snapshot().content
  await room.hear(boss("erase",{comment:id}))
  await assert.rejects(room.hear(judge("show",{comment:id})))
  assert(!room.backup().includes("Erase this"))
  assert(!room.ledger().includes("Erase this"))
  console.log("ok   only the owner can change policies or erase, and a moderator cannot restore erased words")
  const from = { content: prior, ledger: first.snapshot().ledger }
  const { sha: fingerprintOf } = await import("./pack.mjs")
  assert.equal(fingerprintOf(from.ledger), first.fingerprint)
  const trusted = first.fingerprint, dest = join(base,"moved.db")
  let calls = 0
  await assert.rejects(openCommunity(join(base,"old.db"),owner,options,{create:true,from,expected:()=>++calls === 1 ? trusted : "changed"}), /changed during migration/)
  const moved = await openCommunity(dest,owner,options,{create:true,from,expected:trusted})
  const movedPin = moved.fingerprint
  moved.close()
  const again = await openCommunity(dest,owner,options,{expected:movedPin})
  assert(!again.room.backup().includes("Erase this"))
  assert.equal(again.room.audit().at(-1).action,"erase")
  again.close()
  console.log("ok   migration rechecks the trusted ledger and saves only the surviving words")
  const previous = first.fingerprint
  await room.hear(boss("rules",{policy:{preset:"lively",blocked:["pause here"],pauseNewcomers:true}}))
  const blocked = await room.hear(post("PAUSE HERE"))
  assert.equal(room.waiting()[0].id,blocked)
  const guest = speaker(newKey(),owner.id)
  await assert.rejects(room.hear(guest("comment",{name:"Guest",say:"Hello",about})),/paused/)
  await room.hear(boss("rules",{policy:{comments:false}}))
  await assert.rejects(room.hear(post("Disabled")),/off/)
  await room.hear(reader("takeback",{comment:blocked}))
  const fingerprint = first.fingerprint, audit = room.audit()
  assert.deepEqual(audit.map(a=>a.action),["role","show","rules","erase","rules","rules","takeback"])
  first.close()
  await assert.rejects(openCommunity(file,owner,options,{expected:previous}),/fingerprint/)
  await assert.rejects(openCommunity(file,newKey(),options))
  console.log("ok   pausing newcomers, holding blocked phrases and disabling posts leave retraction available")
  const reopened = await openCommunity(file,owner,options,{expected:fingerprint})
  const stale = await openCommunity(file,owner,options)
  assert.deepEqual(reopened.room.audit(),audit)
  assert.deepEqual(reopened.room.about(about).comments.map(c=>c.state),["shown","gone","gone"])
  assert.equal(reopened.room.policy.comments,false)
  await reopened.room.hear(judge("hide",{comment:original}))
  await assert.rejects(stale.room.hear(boss("rules",{policy:{preset:"lively"}})),/another process/)
  assert.throws(()=>stale.room.about(about),/failed save/)
  assert.throws(()=>stale.snapshot(),/Reopen/)
  stale.close(); reopened.close()
  console.log("ok   restored rules, moderator permissions and log survive restart and a stale writer is refused")
  const final = await openCommunity(file,owner,options)
  assert.equal(final.room.policy.comments,false)
  assert.equal(final.room.audit().at(-1).action,"hide")
  assert.equal(final.room.about(about).comments.length,2)
  final.room.server.listen(0,"127.0.0.1")
  await once(final.room.server,"listening")
  try {
    const response = await fetch("http://127.0.0.1:" + final.room.server.address().port,{method:"POST",body:judge("show",{comment:original})})
    assert.equal(response.status,202)
  } finally { final.room.server.close(); final.room.server.closeAllConnections(); final.close() }
  const after = await openCommunity(file,owner,options)
  assert.equal(after.room.audit().at(-1).action,"show")
  after.close()
  console.log("ok   the HTTP server acknowledges a moderation change after saving it")
  const childFile = join(base,"exit.db")
  const child = spawnSync(process.execPath, ["--input-type=module","-e",`
    import {openCommunity} from "${new URL("./community-store.mjs",import.meta.url)}"
    import {newKey} from "${new URL("./pack.mjs",import.meta.url)}"
    import {speaker} from "${new URL("./community.mjs",import.meta.url)}"
    const key=newKey(), {room}=await openCommunity(process.argv[1],key,{}, {create:true})
    await room.hear(speaker(key,key.id)("wish",{work:"Clouds"}))
    process.kill(process.pid,"SIGKILL")
  `, childFile])
  assert.equal(child.signal,"SIGKILL")
  const {DatabaseSync}=await import("node:sqlite")
  const db=new DatabaseSync(childFile,{readOnly:true})
  const {content,ledger,pin}=db.prepare("SELECT * FROM snapshot").get()
  db.close()
  const {signed,sha}=await import("./ferry.js")
  const by=JSON.parse(JSON.parse(content).body).by
  assert.equal(await sha(Buffer.from(ledger)),pin)
  assert.equal((await signed(Buffer.from(content),by)).wishes[0].work,"Clouds")
  assert.equal((await signed(Buffer.from(ledger),by)).revision,1)
  console.log("ok   abrupt exit leaves the acknowledged wish and its signed ledger together")
} finally { rmSync(base,{recursive:true,force:true}) }
