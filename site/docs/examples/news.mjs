import { once } from "node:events"
import { newKey, seal } from "./prototype/pack.mjs"
import { beacon, listen } from "./prototype/news.mjs"

const { server } = beacon(); server.listen(0); await once(server, "listening")
const url = "http://localhost:" + server.address().port, me = newKey()
const heard = new Promise(ok => listen(`${url}/?follow=${me.id}`, ok))

const note = { kind: "latest", by: me.id, number: 5, release: "a".repeat(64) }
await fetch(url, { method: "POST", body: seal(me, JSON.stringify(note)) })
console.log("Heard about release", (await heard).number)
process.exit()
