import { newKey } from "./prototype/pack.mjs"
import { community, speaker } from "./prototype/community.mjs"

const club = newKey(), ana = newKey(), about = "a".repeat(64) // a release's fingerprint
const room = community(club, { door: "open" })

const say = speaker(ana, club.id) // in a browser, the tag does this part
const id = await room.hear(say("comment", { about, page: 3, name: "Ana", say: "That last page!" }))
console.log("First comment is", room.about(about).comments[0].state)

const moderator = speaker(club, club.id)
await room.hear(moderator("show", { comment: id }))
console.log("Now it's", room.about(about).comments[0].state, "on every site that asks")
