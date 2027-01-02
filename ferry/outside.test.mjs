// Being reached from another home, through a helper, with real programs. The helper, the home and the guest are all on this
// computer, so this checks who gets in and what the helper sees. research/homes/homes.sh does it behind simulated routers.
// node ferry/outside.test.mjs
import { createHash } from "node:crypto"
import { spawn } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { fileURLToPath } from "node:url"
import { zip } from "../prototype/onefile.mjs"
import { command, png, reporter } from "./fixtures.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-outside-"), stops = new Set(), { check, exit } = reporter()
process.on("exit", () => { for (const p of stops) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
setTimeout(() => { console.log("FAIL it took more than two minutes"); process.exit(1) }, 120_000).unref()
const run = command(FERRY, tmp), json = command(FERRY, tmp, true), wait = ms => new Promise(ok => setTimeout(ok, ms))

/** Something that runs until it's stopped. It's ready once it has said this. */
const stays = (args, ready) => new Promise((ok, no) => {
  const p = spawn(FERRY, args); let said = ""
  stops.add(p)
  const off = () => new Promise(gone => { p.on("exit", () => { stops.delete(p); gone() }); p.kill("SIGKILL") })
  const more = d => { said += d; const found = ready.exec(said); if (found) ok({ found, said, off }) }
  p.stdout.on("data", more); p.stderr.on("data", more)
  p.on("exit", code => no(new Error(`${args[0]} stopped with ${code}: ${said}`)))
})
const free = port => new Promise(ok => { const s = createServer().on("error", () => ok(false)).listen(port, "0.0.0.0", () => s.close(() => ok(true))) })
/** A few ports in a row that nobody has. */
const room = async n => { for (;;) { const first = 20_000 + Math.floor(Math.random() * 25_000); if ((await Promise.all(Array.from({ length: n }, (_, i) => free(first + i)))).every(Boolean)) return first } }
const helper = port => stays(["helper", "--at", "127.0.0.1", "--port", `${port}`, "--homes", "3", "--data", `${tmp}/helper-data`], /(ferry:\/\/127\.0\.0\.1:\d+\/\?help=[^']+)/)
const share = who => stays(["share", `${tmp}/${who}`, "--network", "--port", "0", "--data", `${tmp}/${who}-data`], /(http:\/\/127\.0\.0\.1:(\d+)\/([0-9a-f]{32})\/)[\s\S]*ferry (?:invite|copy)/)
/** What the owner is told, once it's this. */
const until = async (who, now) => { let last; for (const from = Date.now(); Date.now() - from < 30_000; await wait(250)) { last = (await json(who, "guests")).is.outside; if (last?.now === now) return last } return last }
/** Whether a port is shut soon. */
const shut = async port => { for (let n = 0; n < 40; n++) { if (await free(port)) return true; await wait(250) } return false }
const comics = dir => { try { return readdirSync(dir).filter(f => f.endsWith(".cbz")) } catch { return [] } }
/** Everything they say, or nothing if they hang up. */
const hear = (port, what) => new Promise(ok => { const got = [], s = connect(port, "127.0.0.1", () => s.write(what)); s.setTimeout(15_000, () => s.destroy()); s.on("data", d => got.push(d)); s.on("error", () => {}); s.on("close", () => ok(Buffer.concat(got).toString("latin1"))) })

const TITLE = "A Very Particular Moon", picture = png(30_000)
mkdirSync(`${tmp}/ann`); writeFileSync(`${tmp}/ann/${TITLE}.cbz`, zip([1, 2].map(n => [`${n}.png`, picture()])))
let ann = await share("ann")
const first = (await json("ann", "guests")).is
check("it's off until somebody turns it on", first.outside.on === false && first.outside.now === "off")

const port = await room(4)
let friend = await helper(port)
const link = friend.found[1], key = new URL(link.replace("ferry:", "http:")).hash.slice(1)
check("a link that isn't a helper's is refused", (await run("ann", "outside", "--helper", link.replace("help=", "invite="))).code !== 0)
const on = await json("ann", "outside", "--helper", link)
check("turning it on never says the helper's secret again", on.code === 0 && !on.said.includes(link.split("help=")[1].slice(0, 20)), on.code ? on.said : "")
const open = await until("ann", "helper"), [, at] = /^127\.0\.0\.1:(\d+)$/.exec(open.address ?? "") ?? []
check("the home gets a port of its own at the helper", open.open && +at > port && +at <= port + 3, JSON.stringify(open))

const invited = (await json("ann", "invite", "Ben")).is, secret = /invite=([0-9a-f]+)#(.+)$/.exec(invited.link) ?? []
check("an invitation leads to the helper", invited.link?.startsWith(`ferry://127.0.0.1:${at}/?invite=`))

// Everything a helper sees goes through here too, so it can be searched.
const seen = [], tap = createServer(a => { const b = connect(+at, "127.0.0.1"); for (const [x, y] of [[a, b], [b, a]]) { x.on("data", d => { seen.push(d); y.write(d) }); x.on("end", () => y.end()); x.on("error", () => y.destroy()) } })
await new Promise(ok => tap.listen(0, "127.0.0.1", ok))
const copied = await run("ben", "copy", invited.link.replace(`:${at}/`, `:${tap.address().port}/`))
check("somebody with an invitation copies through it", copied.code === 0 && comics(`${tmp}/ben`).length === 1, copied.code ? copied.said : "")
tap.close()
const sent = Buffer.concat(seen)
const page = readFileSync(`${tmp}/ann/${TITLE}.cbz`).subarray(2000, 2032)
check("the helper sees no title, invitation, key or page", sent.length > 50_000 && ![TITLE, secret[1], secret[2], key, page, Buffer.from(secret[1], "hex")].some(what => sent.includes(what)), `${sent.length} bytes`)

// Everybody the helper brings comes from this computer. That proves nothing.
const owner = `GET /${ann.found[3]}/state HTTP/1.1\r\nhost: 127.0.0.1:${ann.found[2]}\r\nconnection: close\r\n\r\n`
check("the owner's page opens from this computer", (await hear(+ann.found[2], owner)).startsWith("HTTP/1.1 200"))
check("and never through the helper, even with the owner's secret", await hear(+at, owner) === "")
// Another app can't speak over a private line, so anybody between could read its password. It only works near.
const app = (await json("ann", "password", "Kobo")).is, basic = Buffer.from(`ferry:${app.password}`).toString("base64")
const catalogue = `GET /opds HTTP/1.1\r\nhost: 127.0.0.1\r\nauthorization: Basic ${basic}\r\nconnection: close\r\n\r\n`
check("another app's password opens the catalogue on this network", (await hear(+ann.found[2], catalogue)).startsWith("HTTP/1.1 200"))
check("and nothing from outside", await hear(+at, catalogue) === "")
const places = `GET /opds/users/auth HTTP/1.1\r\nhost: 127.0.0.1\r\nx-auth-user: ferry\r\nx-auth-key: ${createHash("md5").update(app.password).digest("hex")}\r\nconnection: close\r\n\r\n`
check("it keeps your place on this network", (await hear(+ann.found[2], places)).startsWith("HTTP/1.1 200"))
check("and not from outside", await hear(+at, places) === "")
const mihon = `GET /opds/api/v1/libraries HTTP/1.1\r\nhost: 127.0.0.1\r\nx-api-key: ${app.password}\r\nconnection: close\r\n\r\n`
check("Mihon can read on this network", (await hear(+ann.found[2], mihon)).startsWith("HTTP/1.1 200"))
check("and not from outside", await hear(+at, mihon) === "")
const private_ = what => new Promise(ok => { let got = ""; const s = secure({ port: +at, host: "127.0.0.1", rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => s.write(what)); s.on("data", d => got += d); s.on("error", () => {}); s.on("close", () => ok(got)) })
check("a private line from outside doesn't open the owner's page", !/^HTTP\/1\.1 200/.test(await private_(owner)))
check("nor the catalogue, with that password", !/^HTTP\/1\.1 200/.test(await private_(catalogue)))
check("nor your place", !/^HTTP\/1\.1 200/.test(await private_(places)))
check("nor anything for Mihon", !/^HTTP\/1\.1 200/.test(await private_(mihon)))
await run("ann", "public")
const who = `GET /who HTTP/1.1\r\nhost: 127.0.0.1:${at}\r\nconnection: close\r\n\r\n`
check("a public shelf is still only for invited people from outside", (await private_(who)).startsWith("HTTP/1.1 404"))
await run("ann", "public", "--off")

// A community you started is for people you invited too.
const club = (await json("ann", "community", "Night Garden")).is, asked = (await json("ann", "community-invite", club.community, "Fay")).is
check("a community's invitation leads to the helper too", asked.link?.startsWith(`ferry://127.0.0.1:${at}/`))
const sat = await json("fay", "community-join", asked.link, "Fay")
check("and whoever has it can join from another home", sat.code === 0 && sat.is.community === club.community, sat.code ? sat.said : "")

// Strangers who say nothing fill up the places outside, and nobody near notices.
const idle = Array.from({ length: 60 }, () => connect(+at, "127.0.0.1").on("error", () => {}))
await wait(500)
check("strangers outside take no place from anybody near", (await hear(+ann.found[2], owner)).startsWith("HTTP/1.1 200"))
for (const s of idle) s.destroy()

await friend.off()
const gone = await until("ann", "helper-away")
check("it says when the helper is gone, and one thing to do", gone.now === "helper-away" && !gone.open && gone.next.length > 10 && gone.address === null, gone.says)
const refused = await run("ann", "invite", "Cat")
check("nobody is sent a link that leads nowhere", refused.code !== 0 && /helper isn't answering/.test(refused.said), refused.said.trim().slice(0, 80))
friend = await helper(port)
const back = await until("ann", "helper")
check("the helper comes back with the same link, and the home with the same port", friend.found[1] === link && back.address === open.address, back.address)
writeFileSync(`${tmp}/ann/Second.cbz`, zip([["1.png", picture()]])); await run("ann", "look")
const more = await run("ben", "copy", invited.link)
check("so the old invitation still works", more.code === 0 && comics(`${tmp}/ben`).length === 2, more.code ? more.said : "")

await run("ann", "uninvite", "Ben")
check("an invitation that ended doesn't", (await run("dot", "copy", invited.link)).code !== 0 && comics(`${tmp}/dot`).length === 0)
await ann.off()
check("when a home stops, its port at the helper is shut", await shut(+at))
ann = await share("ann")
check("and it's the same one when it starts again", (await until("ann", "helper")).address === open.address)
await run("ann", "outside", "--off")
check("turning it off shuts it", (await until("ann", "off")).now === "off" && await shut(+at))
const near = (await json("ann", "invite", "Eve")).is
check("and invitations are for this network again", near.link && !near.link.includes(`:${at}/`))
exit()
