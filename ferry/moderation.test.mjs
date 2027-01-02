// Each command starts a fresh process. Only the owner has the comic.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { zip } from "../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-moderation-"))
process.on("exit", () => rmSync(root, { recursive: true, force: true }))
const talk = join(root, "talk")
for (const d of ["owner", "reader", "helper", "new", "talk"]) mkdirSync(join(root, d))
const check = (message, condition) => { assert.ok(condition, message); console.log("ok  " + message) }
function invoke(who, ...args) {
  const r = spawnSync(ferry, [...args, join(root, who), "--json", "--data", join(root, who + "-data")], { encoding: "utf8" })
  if (r.error) throw r.error
  assert.ok([0, 2].includes(r.status), r.stderr)
  return r
}
function run(who, ...args) {
  const r = invoke(who, ...args)
  assert.equal(r.status, 0, [who, args[0], r.stderr].join(" "))
  return JSON.parse(r.stdout)
}
const refused = (...args) => invoke(...args).status === 2
const jpg = readFileSync(new URL("./page.jpg", import.meta.url))
writeFileSync(join(root, "owner", "Chapter.cbz"), zip([["1.jpg", jpg], ["2.jpg", jpg]]))
run("owner", "look")
const release = run("owner", "shelf").works[0].release
const group = run("owner", "group", "Dawn").group
check("a named group survives restart", group && run("owner", "group", "Dawn").group === group)
check("the same name in another home gives no ownership", run("helper", "group", "Dawn").group !== group)
check("the owner can keep separate groups", run("owner", "group", "Dusk").group !== group)
const rules = (...args) => run("owner", "rules", group, talk, ...args)
const policy = (preset, ...args) => rules("--preset", preset, ...args)
const post = (who, text, ...args) => run(who, "comment", group, talk, release, who, text, ...args)
const comments = (who, ...args) => run(who, "comments", group, talk, release, ...args).comments
const visible = id => comments("new", "--reveal").some(c => c.id === id)
const state = (id, who = "owner") => comments(who, "--review", "--reveal").find(c => c.id === id)?.state
const replies = (...args) => run("owner", "replies", group, talk, ...args).replies
const decide = (who, action, target, ...args) => run(who, "moderate", group, talk, action, target, ...args)
const on = ["--release", release]
const files = () => readdirSync(talk).sort().join()

policy("normal")
const parent = post("owner", "At the dock", "--page", "2")
check("the owner signs as the group", parent.by === group && visible(parent.id))
const reply = post("reader", "A spoiler", "--reply", parent.id)
const helper = post("helper", "Welcome")
check("normal holds the first reply", state(reply.id) === "waiting" && !visible(reply.id))
check("reveal cannot release an unapproved reply into the inbox", !replies("--reveal").length)
check("waiting posts receive neither votes nor replies", refused("new", "respond", group, talk, release, reply.id, "vote") &&
  refused("new", "comment", group, talk, release, "new", "Hello", "--reply", reply.id))
const before = files()
check("invalid rules cannot replace the current policy", refused("owner", "rules", group, talk, "--preset", "wrong") &&
  rules().preset === "normal")
check("readers cannot see the queue", refused("reader", "comments", group, talk, release, "--review"))
check("readers cannot change the policy", refused("reader", "rules", group, talk, "--preset", "lively"))
check("a reader cannot approve their own post", refused("reader", "moderate", group, talk, "approve", reply.id, ...on))
check("refused decisions write nothing to the shared folder", files() === before)

decide("owner", "grant", helper.by)
check("the moderator can see pending replies", state(reply.id, "helper") === "waiting")
check("moderators cannot replace group rules", refused("helper", "rules", group, talk, "--preset", "lively"))
check("the moderator cannot appoint another moderator or ban the owner",
  refused("helper", "moderate", group, talk, "grant", reply.by) &&
  refused("helper", "moderate", group, talk, "ban", group))
check("approval needs the correct chapter",
  refused("helper", "moderate", group, talk, "approve", reply.id) &&
  refused("helper", "moderate", group, talk, "approve", reply.id, "--release", "9".repeat(64)))
decide("helper", "approve", reply.id, ...on)
check("approval persists and keeps spoilers covered", state(reply.id) === "shown" && visible(reply.id) && !replies().length)
check("an approved reply reaches the inbox after reading", run("owner", "read", release, "--page", "2") && replies()[0]?.id === reply.id)
const next = post("reader", "Thanks")
check("an approved writer can post directly in normal", visible(next.id))
decide("helper", "hide", reply.id, ...on)
check("hiding removes a reply from view and notifications", state(reply.id) === "hidden" && !visible(reply.id) && !replies("--reveal").length)
check("a hidden reply cannot be marked read", refused("owner", "replies", group, talk, "--seen", reply.id, "--reveal"))

policy("quiet")
check("quiet waits even for an approved reader", state(post("reader", "Another thought").id) === "waiting")
check("quiet lets a moderator speak", visible(post("helper", "Welcome back").id))
decide("owner", "revoke", helper.by)
check("revocation removes review and approval privileges", refused("helper", "comments", group, talk, release, "--review") &&
  refused("helper", "moderate", group, talk, "approve", reply.id, ...on))
policy("lively", "--blocked", "ending\nplot twist")
check("lively shows newcomers immediately", visible(post("new", "Good morning").id))
check("each blocked phrase waits in lively", state(post("new", "The ending").id) === "waiting" &&
  state(post("reader", "A plot twist").id) === "waiting")
check("the saved policy records both phrases and decisions", rules().preset === "lively" &&
  rules().blocked.length === 2 && rules().history.length >= 5)
const votes = () => comments("new", "--reveal").find(c => c.id === parent.id)?.votes
check("a reader can vote on a visible post", run("reader", "respond", group, talk, release, parent.id, "vote").id && votes() === 1)
decide("owner", "ban", reply.by)
check("a ban suppresses previous votes and prevents new ones", votes() === 0 &&
  refused("reader", "respond", group, talk, release, helper.id, "vote"))
check("a banned writer cannot post", refused("reader", "comment", group, talk, release, "reader", "No"))
check("banning removes earlier public comments", !visible(next.id))
decide("owner", "unban", reply.by)
check("lifting the ban restores the previous vote", votes() === 1)
check("unbanning lets the writer post again", visible(post("reader", "Back again").id))

// A Ferry from before these can't read a group with one of them in it any more.
{ const last = decide("owner", "ban", reply.by).latest, whole = files()
  const all = [["undo", "moderate", group, talk, "undo", last], ["trust", "moderate", group, talk, "trust", reply.by], ["a reason for a person", "moderate", group, talk, "unban", reply.by, "--why", "Sorry"],
    ["a reason for a comment", "moderate", group, talk, "hide", next.id, ...on, "--why", "Rude"], ["a slower pace", "rules", group, talk, "--preset", "lively", "--slow"], ["a reason for the rules", "rules", group, talk, "--preset", "lively", "--why", "Calm"]]
  for (const [what, ...args] of all) { const r = invoke("owner", ...args); check(`${what} is refused in a folder, and says why`, r.status === 2 && /older Ferrys/.test(r.stderr + r.stdout)) }
  check("and nothing was written", files() === whole); decide("owner", "unban", reply.by) }

policy("normal", "--pause")
check("the pause blocks a newcomer and permits the owner", rules().pause === true &&
  refused("new", "comment", group, talk, release, "new", "During a pause") && post("owner", "Still here").id)
policy("normal", "--off")
check("turning comments off refuses a new post", rules().off && refused("reader", "comment", group, talk, release, "reader", "Off"))
check("turning comments off leaves retraction available", run("reader", "respond", group, talk, release, next.id, "retract").id)
policy("lively")
check("reopening cannot restore a retraction", !visible(next.id))

const legacy = Buffer.alloc(32, 3).toString("base64url")
const older = run("reader", "comment", legacy, talk, release, "reader", "Old group")
check("an unmanaged discussion still opens", run("new", "comments", legacy, talk, release).comments[0]?.id === older.id)
check("a local owner cannot take over another group", refused("owner", "rules", legacy, talk, "--preset", "quiet") &&
  refused("owner", "moderate", legacy, talk, "grant", older.by))
check("the shared folder contains only signed public records", readdirSync(talk).every(file => {
  if (!/^[a-f0-9]{64}-[a-f0-9]{64}\.(comment|decision)$/.test(file)) return false
  const envelope = JSON.parse(readFileSync(join(talk, file)))
  return envelope.sig && envelope.key && envelope.body && Object.keys(envelope).sort().join() === "body,key,sig"
}))
const moved = join(root, "moved")
cpSync(talk, moved, { recursive: true })
check("copying the folder preserves policy without transferring authority",
  run("owner", "rules", group, moved).preset === "lively" && refused("new", "rules", group, moved, "--preset", "quiet"))

// Junk at the front, middle or end of a signed history cannot close the group.
const clean = rules()
const prefix = readdirSync(talk).find(s => s.endsWith(".decision")).split("-")[0]
const bad = join(talk, prefix + "-" + "0".repeat(64) + ".decision")
writeFileSync(bad, "?")
const afterJunk = invoke("owner", "rules", group, talk)
rmSync(bad)
const atCapacity = post("reader", "Having second thoughts")
const forReview = post("owner", "For review")
policy("lively", "--off")
const count = readdirSync(talk).filter(n => n.startsWith(release + "-") && n.endsWith(".comment")).length
for (let i = count; i < 4096; i++) writeFileSync(join(talk, release + "-" + i + ".comment"), "")
const retracted = invoke("reader", "respond", group, talk, release, atCapacity.id, "retract")
writeFileSync(join(talk, release + "-more.comment"), "")
const visibleAgain = invoke("new", "comments", group, talk, release, "--reveal")
const hidden = invoke("owner", "moderate", group, talk, "hide", forReview.id, ...on)
assert.deepEqual([afterJunk, retracted, visibleAgain, hidden].map(x => x.status), [0,0,0,0])
const afterRules = JSON.parse(afterJunk.stdout)
check("a malformed decision cannot displace the agreed chain", afterRules.latest === clean.latest && afterRules.ignored === 1)
check("at capacity and after restart, a writer can retract and a moderator can hide",
  !visible(atCapacity.id) && !visible(forReview.id) && state(forReview.id) === "hidden")
const before_these = ["v", "kind", "by", "to", "number", "previous", "action", "target", "author", "preset", "blocked", "pause", "off"]
const decided = readdirSync(talk).filter(name => name.endsWith(".decision")).map(name => JSON.parse(JSON.parse(readFileSync(join(talk, name))).body))
check("every decision in the folder is one an older Ferry knows", decided.length > 10 && decided.every(d => Object.keys(d).every(key => before_these.includes(key)) &&
  ["rules", "grant", "revoke", "ban", "unban", "approve", "hide"].includes(d.action)))
