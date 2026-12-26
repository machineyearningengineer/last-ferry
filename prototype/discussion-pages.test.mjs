// A page cursor must survive moderation of earlier comments.
import assert from "node:assert/strict"
import { once } from "node:events"
import { newKey } from "./pack.mjs"
import { community, speaker } from "./community.mjs"
import { thread } from "./comments.js"
const owner = newKey(), room = community(owner, {perMinute: 200}), send = speaker(owner, owner.id)
const about = "5".repeat(64), ids = []
for (let i = 0; i < 102; i++) ids.push(await room.hear(send("comment", { name: "Robin", say: "Comment " + i, about })))
room.server.listen(0, "127.0.0.1")
await once(room.server, "listening")
try {
  const at = "http://127.0.0.1:" + room.server.address().port
  const first = await thread(at, about, "Story")
  assert.deepEqual(first.comments.map(c => c.id), ids.slice(0, 100))
  assert.equal(first.next, 100)
  console.log("ok   the first page verifies one hundred signed comments")
  await room.hear(send("hide", { comment: ids[0] }))
  const last = await thread(at, about, "Story", first.next)
  assert.deepEqual(last.comments.map(c => c.id), ids.slice(100))
  assert.equal(last.next, null)
  console.log("ok   hiding an earlier comment does not skip the next one")
  const short = await thread(at, about, undefined, 0, 2)
  assert.equal(short.next, 3)
  assert.deepEqual(short.comments.map(c => c.id), ids.slice(1, 3))
  console.log("ok   hidden messages take no visible space")
  for (const query of ["limit=101","limit=0","start=-1","start=1.5","start=Infinity"]) {
    assert.equal((await fetch(at + "/about/" + about + "?" + query)).status, 400)
  }
  console.log("ok   invalid page bounds are refused")
} finally { room.server.close(); room.server.closeAllConnections() }
