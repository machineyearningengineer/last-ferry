// node research/supporters.mjs
// The test site stands in for a payment provider. Only this harness connects community
// admission to the early shelf. It never opens a socket, sends email or takes payments.
import assert from "node:assert/strict"
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { community, pass, speaker, refund, restoreCommunity } from "../prototype/community.mjs"
import { replacementPair } from "../prototype/community-fixture.mjs"
import { newKey, pack, sha } from "../prototype/pack.mjs"
import { share } from "../prototype/library.mjs"
import { signed, sound } from "../prototype/ferry.js"

const day = 86400000, start = Date.UTC(2026, 0, 1)
let now = start
const site = newKey(), group = newKey(), publisher = newKey()
const options = { door: "pass", sites: new Set([site.id]), now: () => now }
const startGroup = () => community(group, options)
const club = startGroup(), owner = speaker(group, group.id)
const readers = Array.from({ length: 10 }, (_, i) => {
  const [initial, next] = replacementPair()
  assert.equal(initial.id, next.id)
  return { name: "Supporter " + (i + 1), id: initial.id,
    old: speaker(initial, group.id), phone: speaker(next, group.id) }
})
assert.equal(new Set(readers.map(r => r.id)).size, 10)
// A fake checkout records a paid term locally, with no personal or billing data.
const payments = new Map(readers.map(r => [r.name, { until: start + 30 * day }]))
function issue(r) {
  const term = payments.get(r.name)
  if (!term || term.refunded) throw Error("Payment ended")
  return pass(site, r.id, group.id, term.until)
}
const request = (say, ticket) => say("wish", { work: "Night ferry", pass: ticket })
const base = mkdtempSync(join(tmpdir(), "ferry-supporters-"))
const early = join(base, "early"), visible = join(base, "public")
const picture = readFileSync(new URL("../ferry/page.jpg", import.meta.url))

// Verify saved bytes without contacting the site or depending on a live membership.
async function read(dir, list) {
  const load = id => {
    const bytes = readFileSync(join(dir, "f", id))
    assert.equal(sha(bytes), id)
    return bytes
  }
  const shelf = await signed(load(list), group.id)
  assert.equal(shelf.kind, "library")
  assert.equal(shelf.items.length, 1)
  const item = shelf.items[0]
  assert.equal(item.from, publisher.id)
  const chapter = await signed(load(item.release), item.from)
  assert(sound(chapter.files))
  assert.deepEqual(load(chapter.files[0].print), picture)
}

try {
  const release = pack(early, publisher, { title: "Night ferry", number: 1, docks: [],
    pages: [{ type: "image/jpeg", bytes: picture, alt: "Test page" }] })
  const list = share(early, group, { name: "Early", number: 1, items: [{ from: publisher.id, release, docks: [] }] })
  share(visible, group, { name: "Public", number: 1, items: [] })
  assert(!existsSync(join(visible, "f", release)))
  assert(!existsSync(join(visible, "f", sha(picture))))
  const stranger = speaker(newKey(), group.id)
  await assert.rejects(club.hear(request(stranger)), /Members only/)
  await assert.rejects(club.hear(request(stranger, issue(readers[0]))), /pass/i)
  console.log("Refused an unaffiliated reader and a pass issued to somebody else.")

  for (const r of readers) {
    r.ticket = issue(r)
    await club.hear(request(r.old, r.ticket))
    const saved = join(base, r.name)
    cpSync(early, saved, { recursive: true })
    await read(saved, list)
  }
  assert.equal(club.wish("Night ferry").votes.size, readers.length)
  console.log("10 fictional payments. 10 accepted passes. 10 independently verified chapter copies.")
  console.log("The trial copied files after admission. The public folder contains neither the early release nor its page.")

  now += day
  for (const r of readers) {
    await club.hear(request(r.phone, issue(r)))
    await assert.rejects(club.hear(request(r.old, r.ticket)), /replaced|old key|earlier key/i)
  }
  assert.equal(club.wish("Night ferry").votes.size, readers.length)
  console.log("10 replacement keys admitted. All 10 previous keys refused. No duplicate votes.")

  // Can an old phone with its original, still-current pass return after a restart?
  const outcome = async call => {
    try { await call; return "accepted" } catch (e) {
      if (!/banned|replaced|pass|member|expired|old key/i.test(e.message)) throw e
      return "refused"
    }
  }
  const restore = async () => {
    const file = join(base, "members.json")
    writeFileSync(file, club.admissions(), {mode: 0o600})
    const raw = readFileSync(file)
    await assert.rejects(restoreCommunity(newKey(), options, raw))
    return restoreCommunity(group, options, raw)
  }
  const retained = await restore()
  await assert.rejects(retained.hear(request(readers[0].old, readers[0].ticket)), /Replaced key/)
  console.log("Restoring the signed membership file refused a replaced key. A different group could not load the file.")
  const restarted = startGroup()
  console.log("Old phone after group state loss:", await outcome(restarted.hear(request(readers[0].old, readers[0].ticket))))

  // One supporter renews. The others stop paying. Check the exact end of the first term.
  const [renewed, cancelled, banned, refunded] = readers
  now = start + 30 * day - 1
  await club.hear(request(cancelled.phone))
  now++
  for (const r of readers) await assert.rejects(club.hear(request(r.phone)), /pass|member|expired/i)
  payments.get(renewed.name).until += 30 * day
  await club.hear(request(renewed.phone, issue(renewed)))
  await club.hear(request(renewed.phone))
  await assert.rejects(club.hear(request(cancelled.phone, issue(cancelled))), /pass|expired/i)
  console.log("All 10 admissions expired at the cutoff. Renewal restored access. An expired pass stayed expired.")

  payments.get(banned.name).until += 30 * day
  const ticket = issue(banned)
  await club.hear(request(banned.phone, ticket))
  await club.hear(owner("ban", { who: banned.id }))
  await assert.rejects(club.hear(request(banned.phone, ticket)), /banned/i)
  console.log("A ban overruled a current pass.")

  // A fake refund stops further issue. Test whether it reaches a membership already in use.
  const term = payments.get(refunded.name)
  term.until += 30 * day
  const beforeRefund = issue(refunded)
  await club.hear(request(refunded.phone, beforeRefund))
  term.refunded = true
  assert.throws(() => issue(refunded), /Payment ended/)
  await assert.rejects(club.hear(refund(newKey(), refunded.id, group.id, 0)), /Invalid refund/)
  const notice = refund(site, refunded.id, group.id, 0)
  await club.hear(notice)
  assert(!club.people.has(refunded.id))
  await assert.rejects(club.hear(request(refunded.phone)), /expired/)
  await assert.rejects(club.hear(request(refunded.phone, beforeRefund)), /refunded/)
  const restored = await restore()
  await assert.rejects(restored.hear(request(refunded.phone, beforeRefund)), /refunded/)
  await assert.rejects(restored.hear(request(banned.phone, ticket)), /Banned/)
  const newTerm = pass(site, refunded.id, group.id, term.until, 1)
  await restored.hear(request(refunded.phone, newTerm))
  await restored.hear(notice)
  await restored.hear(request(refunded.phone))
  console.log("A signed refund stopped current access and old passes. Refunds and bans survived restore. Replaying the refund left a later purchase intact.")
  console.log("After loading an empty group with the same identity, banned identity with a current pass:", await outcome(restarted.hear(request(banned.phone, ticket))))

  // Publish exactly the saved signed chapter, and compare what a public reader now opens.
  for (const id of [release, sha(picture)]) cpSync(join(early, "f", id), join(visible, "f", id))
  const published = share(visible, group, { name: "Public", number: 2, items: [{ from: publisher.id, release, docks: [] }] })
  await read(visible, published)
  console.log("Manual publication retained the release and page fingerprints.")
  rmSync(visible, { recursive: true })
  rmSync(early, { recursive: true })
  now += 90 * day
  for (const r of readers) await read(join(base, r.name), list)
  console.log("All 10 copies verified after the early source disappeared and the memberships expired.")
} finally {
  rmSync(base, { recursive: true, force: true })
}
