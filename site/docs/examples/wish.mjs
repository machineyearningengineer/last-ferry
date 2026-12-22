import { newKey } from "./prototype/pack.mjs"
import { community, speaker } from "./prototype/community.mjs"

const owner = newKey(), ana = newKey(), harbour = community(owner)
await harbour.hear(speaker(owner, owner.id)("invite", { who: ana.id }))

const say = speaker(ana, owner.id) // signs Ana's messages
await harbour.hear(say("wish", { work: "Night Garden" }))
await harbour.hear(say("claim", { work: "Night Garden" }))
console.log(harbour.wish("Night Garden").state)

await harbour.hear(say("claim", { work: "Night Garden" })).catch(e => console.log(e.message))
