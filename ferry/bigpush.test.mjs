// One-way first sync. Only the receiver listens. Set OLD_FERRY to test a previous receiver.
// Run separately from the small device tests because the wire fixture must exceed 16 MiB.
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { createHash } from "node:crypto"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, rmSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { fileURLToPath } from "node:url"

const sender = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const receiver = process.env.OLD_FERRY ?? sender
const tmp = mkdtempSync(join(tmpdir(), "ferry-push-"))
const shelf = who => join(tmp, who)
const home = who => join(tmp, who + "-data")
const count = 32000
const title = "湾".repeat(156) + ' "north"'
const key = i => createHash("sha256").update(String(i)).digest()
const at = 1700000000000
function run(who, action, ...args) {
  const p = spawnSync(who === "desk" ? receiver : sender, [action, ...args, shelf(who), "--data", home(who), "--json"],
    { encoding:"utf8", timeout:120000 })
  assert.ifError(p.error)
  assert.equal(p.status, 0, action + " failed, exit " + p.status)
  return JSON.parse(p.stdout)
}
function seed(who) {
  mkdirSync(shelf(who))
  run(who,"look")
  const db = new DatabaseSync(join(home(who),"yours.db"))
  try {
    db.exec("begin immediate")
    const add = db.prepare("insert into fact(about,what,spot,value,at) values(?,?,?,?,?)")
    if (who === "phone") {
      for (let i=0; i<count; i++) add.run(key(i),"retitle",0,title + i,at + i)
    }
    // An old bookmark on the desk must not come back after the phone removed it.
    add.run(key(count),"mark",3,who === "desk" ? "1" : "",who === "desk" ? at : at+1)
    db.exec("commit")
  } finally { db.close() }
}
function verify(who) {
  const db = new DatabaseSync(join(home(who),"yours.db"),{readOnly:true})
  try {
    let rows = 0, bytes = 0
    for (const row of db.prepare("select * from fact where what = 'retitle' order by at").iterate()) {
      assert.deepEqual(Buffer.from(row.about),key(rows))
      assert.equal(row.spot,0)
      assert.equal(row.at,at+rows)
      assert.equal(row.value,title + rows)
      bytes += Buffer.byteLength(JSON.stringify([Buffer.from(row.about).toString("hex"),row.what,row.spot,row.value,row.at]))
      rows++
    }
    assert.equal(rows,count)
    assert.ok(bytes > 16 * 1024 * 1024)
    const mark = db.prepare("select value,at from fact where about=? and what='mark' and spot=3").get(key(count))
    assert.equal(mark.value,"")
    assert.equal(mark.at,at+1)
    return bytes
  } finally { db.close() }
}
let server, proxy
try {
  seed("phone")
  seed("desk")
  const bytes = verify("phone")
  server = spawn(receiver,["share",shelf("desk"),"--network","--port","0","--data",home("desk")])
  await new Promise((resolve,reject) => {
    const timer = setTimeout(()=>reject(Error("Desk did not start")),20000)
    const fail = () => { clearTimeout(timer); reject(Error("Desk exited")) }
    server.once("error",fail)
    server.once("exit",fail)
    let said = ""
    for (const output of [server.stdout,server.stderr]) output.on("data",data=>{
      said += data
      if (/http:\/\/127\.0\.0\.1:\d+\//.test(said)) { clearTimeout(timer); resolve() }
    })
  })
  const pair = run("desk","pair")
  assert.ok(pair.link)
  // Count the entire upload, including the handshake and all requests. Neither
  // endpoint needs to reveal the contents of its encrypted connection.
  let uploaded = 0
  proxy = createServer(client => {
    const desk = connect(Number(new URL(pair.link).port), "127.0.0.1")
    client.on("data", chunk => uploaded += chunk.length)
    client.on("error", () => desk.destroy())
    desk.on("error", () => client.destroy())
    client.pipe(desk).pipe(client)
  })
  proxy.listen(0, "127.0.0.1")
  await once(proxy, "listening")
  const link = pair.link.replace(/\/\/[^/]+/, `//127.0.0.1:${proxy.address().port}`)
  const phone = spawn(sender, ["join",link,shelf("phone"),"--data",home("phone"),"--json"],
    {stdio:"ignore", timeout:120000})
  assert.equal((await once(phone,"close"))[0], 0, "join failed")
  assert.ok(uploaded > 0)
  if (!process.env.OLD_FERRY) assert.ok(uploaded < bytes, "private peers should negotiate a smaller upload")
  assert.equal(verify("desk"),bytes)
  assert.equal(verify("phone"),bytes)
  console.log("ok  one-way first sync transferred",count,"titles,",bytes,"JSON row bytes and a bookmark removal in",uploaded,"uploaded bytes")
} finally {
  proxy?.close()
  if (server?.pid && server.exitCode === null && server.signalCode === null) {
    const closed = once(server,"close")
    server.kill("SIGKILL")
    await closed
  }
  rmSync(tmp,{recursive:true,force:true,maxRetries:5})
}
