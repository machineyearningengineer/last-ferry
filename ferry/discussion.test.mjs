// Separate homes, one portable discussion folder, and only one reader with the book.
import { spawnSync } from "node:child_process"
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
run("alice","read",release,"--page","2")
check("saved progress uncovers both messages", ask("alice","comments").comments.length === 2)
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
