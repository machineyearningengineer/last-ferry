import assert from "node:assert/strict"
import { rules, commentState } from "./community-rules.mjs"

const post = Object.freeze({ name: "Robin", say: "A lovely chapter." })
const newReader = { newcomer: true, moderator: false }
const regular = { newcomer: false, moderator: false }
const moderator = { newcomer: true, moderator: true }
const check = (policy, who, message = post) => commentState(policy, message, who)
for (const [preset, first, later] of [
  ["quiet", "waiting", "waiting"],
  ["normal", "waiting", "shown"],
  ["lively", "shown", "shown"]
]) {
  const policy = rules({ preset })
  assert.equal(check(policy, newReader), first)
  assert.equal(check(policy, regular), later)
  assert.equal(check(policy, moderator), "shown")
  assert.deepEqual(rules(policy), policy)
  console.log("ok   " + preset + " sets the review policy and survives restoration")
}

assert.deepEqual(rules(), rules({ preset: "normal" }))
assert.equal(check(rules({ preset: "quiet", wait: "none" }), regular), "shown")
assert.equal(check(rules({ preset: "lively", wait: "all" }), regular), "waiting")
const paused = rules({ preset: "lively", pauseNewcomers: true })
assert.throws(() => check(paused, newReader), /paused/)
assert.equal(check(paused, regular), "shown")
assert.equal(check(paused, moderator), "shown")
for (const who of [newReader, regular, moderator]) assert.throws(() => check(rules({ comments: false }), who), /off/)
console.log("ok   review overrides, newcomer pause and comments off apply independently")

const blocked = ["  ＣＡＦÉ ", "cafe\u0301", "Free Gifts", ".*", "水色"]
const policy = rules({ ...paused, blocked })
blocked.push("lovely")
assert.deepEqual(policy.blocked, ["café", "free gifts", ".*", "水色"])
assert.equal(check(policy, regular), "shown")
for (const name of ["CaFe\u0301", "FREE    gifts", ".*", "水色の本"]) {
  assert.equal(check(policy, regular, { ...post, name }), "waiting")
  assert.equal(check(policy, moderator, { ...post, say: name }), "waiting")
}
assert.equal(check(policy, regular, { name: "Free", say: "Gifts" }), "shown")
assert.throws(() => policy.blocked.push("lovely"))
assert.throws(() => { policy.comments = false })
assert.deepEqual(rules(JSON.parse(JSON.stringify(policy))), policy)
console.log("ok   literal terms in names and text wait without rewriting signed words or changing the source settings")

for (const bad of [
  null, [], "quiet", false, new Date(), { unknown: true }, { preset: "constructor" }, { preset: ["quiet"] },
  { wait: "sometimes" }, { comments: "false" }, { pauseNewcomers: 1 }, { blocked: "test" },
  { blocked: [null] }, { blocked: ["   "] }, { blocked: ["x\n"] }, { blocked: ["\ud800"] },
  { blocked: ["🍎".repeat(81)] }, { blocked: Array(101).fill("x") }, JSON.parse('{"__proto__":true}')
]) assert.throws(() => rules(bad))
assert.equal(rules({ blocked: ["🍎".repeat(80)] }).blocked.length, 1)
console.log("ok   invalid settings and oversized phrase lists are refused")
