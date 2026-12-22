import { newKey } from "./prototype/pack.mjs"
import { community, speaker, pass } from "./prototype/community.mjs"

const site = newKey(), club = newKey(), reader = newKey()
const room = community(club, { door: "pass", sites: new Set([site.id]) })
const comment = { about: "a".repeat(64), name: "Ana", say: "First!" }, say = speaker(reader, club.id)

await room.hear(say("comment", comment)).catch(e => console.log("Not signed in:", e.message))

// Your server already knows this person is signed in, so it vouches for their key for an hour.
const note = pass(site, reader.id, club.id)
await room.hear(say("comment", { ...comment, pass: note }))
console.log("Signed in:", room.about(comment.about).comments[0].state)
