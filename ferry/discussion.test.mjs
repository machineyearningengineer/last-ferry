// Separate homes, one portable discussion folder, and only one reader with the book.
import { spawn, spawnSync } from "node:child_process"
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import assert from "node:assert/strict"
const root = mkdtempSync(tmpdir() + "/discussion-")
process.on("exit", () => rmSync(root, { recursive: true, force: true }))
const ferry = process.env.FERRY ?? new URL("../target/release/ferry", import.meta.url).pathname
const check = (message, condition) => { assert.ok(condition, message); console.log("ok  " + message) }
const run = (who, ...args) => {
  const r = spawnSync(ferry, [...args, root + "/" + who, "--json", "--data", root + "/" + who + "-data"], { encoding: "utf8" })
  if (r.status === 2) return { error: r.stderr || r.stdout }
  assert.equal(r.status, 0, r.stderr)
  return JSON.parse(r.stdout)
}
for (const dir of ["alice","bob","talk"]) mkdirSync(root + "/" + dir)
const jpg = readFileSync(new URL("./page.jpg", import.meta.url))
writeFileSync(root + "/alice/Chapter.cbz", zip([["1.jpg", jpg], ["2.jpg", jpg]]))
run("alice", "look")
const release = run("alice", "shelf").works[0].release
const group = Buffer.alloc(32, 1).toString("base64url")
const talk = root + "/talk"
const ask = (who, action, ...args) => run(who, action, group, talk, release, ...args)
const post = ask("alice","comment","Blue","The ending", "--page", "2")
check("a reader can sign without an account", post.id && post.by !== group)
const reply = ask("bob","comment","Red","Agreed", "--reply", post.id)
check("a reader without the comic can reply", reply.by && reply.by !== post.by)
const hidden = ask("alice","comments")
check("a reply inherits the spoiler boundary and neither text is returned", hidden.covered === 2 && hidden.comments.length === 0 && !JSON.stringify(hidden).includes("ending"))
const inbox = (who,...args) => run(who,"replies",group,talk,...args)
check("reply alerts respect the same spoiler boundary", inbox("alice").replies.length === 0 && inbox("alice","--seen",reply.id).error)
check("a reader gets no alert for replying to someone else", inbox("bob","--reveal").replies.length === 0)
run("alice","read",release,"--page","2")
check("saved progress uncovers both messages", ask("alice","comments").comments.length === 2)
check("the saved page releases the reply notification", inbox("alice").replies[0].id === reply.id)
const files = readdirSync(talk).sort().join()
check("marking a reply read changes nothing in the discussion folder", inbox("alice","--seen",reply.id).seen === reply.id && files === readdirSync(talk).sort().join())
check("read receipts persist across restarts", inbox("alice").replies.length === 0)
check("another writer cannot retract a comment", ask("bob","respond",post.id,"retract").error)
check("upvoting once succeeds", ask("bob","respond",post.id,"vote").id)
check("a repeat vote is refused", ask("bob","respond",post.id,"vote").error)
const first = ask("bob","comments","--reveal","--top").comments[0]
check("top sorting shows one vote without listing voters", first.id === post.id && first.votes === 1 && !JSON.stringify(first).includes(reply.by))
const other = Buffer.alloc(32, 2).toString("base64url")
const second = run("alice","comment",other,talk,release,"A","Other group")
check("two groups get different identities", second.by && second.by !== post.by)
check("groups cannot replay each other's comments", ask("alice","comments").comments.length === 2)
check("reject 2,001 characters", ask("bob","comment","Red","x".repeat(2001)).error)
check("refuse a folder inside the library", run("alice","comments",group,root+"/alice",release).error)
const original = readFileSync(talk + "/" + readdirSync(talk).find(s => s.includes(post.id)), "utf8")
writeFileSync(talk + "/" + release + "-changed.comment", original.replace("ending","beginning"))
check("altered words never display", ask("alice","comments").comments.length === 2)
check("the original writer can retract after a restart", ask("alice","respond",post.id,"retract").id)
cpSync(talk, root+"/moved", {recursive:true})
const moved = run("bob","comments",group,root+"/moved",release,"--reveal")
check("the thread moves without media and preserves the retraction", moved.comments.length === 1 && moved.comments[0].id === reply.id && !JSON.stringify(moved).includes("ending"))
mkdirSync(root + "/recovered")
cpSync(root + "/bob-data/discussion", root + "/recovered-data/discussion", {recursive:true})
const recovered = ask("recovered","comment","Red","Back again")
check("restoring just the private discussion data recovers the same writer", recovered.by === reply.by && recovered.id !== reply.id)
check("the recovered writer can take back their earlier reply", ask("recovered","respond",reply.id,"retract").id)
const copied = JSON.parse(original)
writeFileSync(talk + "/" + release + "-repacked.comment", JSON.stringify(copied,null,2))
const after = ask("alice","comments","--reveal")
check("copying the original signed message again cannot undo a retraction", after.comments.length === 1 && after.comments[0].id === recovered.id)

const another = "9".repeat(64)
const question = run("alice","comment",group,talk,another,"Blue","Has anyone read this?")
run("alice","comment",group,talk,another,"Blue","One more thought","--reply",question.id)
check("replying to yourself sends no alert", inbox("alice").replies.length === 0)
const watcher = spawn(ferry,["replies",group,talk,root+"/alice","--wait","10","--json","--data",root+"/alice-data"])
let output = ""
watcher.stdout.on("data",chunk => output += chunk)
const ended = new Promise(resolve=>watcher.on("close",resolve))
await new Promise(resolve=>setTimeout(resolve,350))
const newReply = run("bob","comment",group,talk,another,"Red","Yes","--reply",question.id)
check("a waiting reader is notified across chapters", await ended === 0 && JSON.parse(output).replies[0].id === newReply.id)
check("a reply cannot notify a different group", run("alice","replies",other,talk).replies.length === 0)
run("bob","respond",group,talk,another,newReply.id,"retract")
check("a retracted reply leaves the inbox", inbox("alice").replies.length === 0)
