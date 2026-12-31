// Your own devices, checked from outside: real ferries that pair, swap what was read, and are told to stop. node ferry/devices.test.mjs
import { fileURLToPath } from "node:url"
import { command, png, reporter } from "./fixtures.mjs"
import { DatabaseSync } from "node:sqlite"
import { spawn } from "node:child_process"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { link as invited } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-devices-"), stops = new Map()
const { check: T, exit } = reporter()
process.on("exit", () => { for (const stop of stops.values()) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const picture = png(2000)
const wait = ms => new Promise(ok => setTimeout(ok, ms))

const ferry = command(FERRY, tmp, true)
const share = (who, port = 0) => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", `${port}`, "--data", `${tmp}/${who}-data`]); stops.set(who, () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") }))
  invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`).then(ok)
})
// The same chapters under different folder names, because nobody keeps two devices the same.
const book = zip([1, 2, 3, 4, 5].map(n => [`${n}.png`, picture()])), other = zip([1, 2, 3].map(n => [`${n}.png`, picture()]))
for (const [who, name] of [["desk", "Night Garden"], ["tablet", "night_garden (scans)"], ["phone", "NG"], ["stranger", "Night Garden"]]) {
  mkdirSync(`${tmp}/${who}/${name}`, { recursive: true }); writeFileSync(`${tmp}/${who}/${name}/Chapter 1.cbz`, book); writeFileSync(`${tmp}/${who}/${name}/Chapter 2.cbz`, other); await ferry(who, "look")
}
const works = async who => (await ferry(who, "shelf")).is.works, release = async (who, n) => (await works(who)).find(w => w.pages === n).release
const page = async (who, n = 5) => (await works(who)).find(w => w.pages === n).page ?? null

{ const early = await ferry("desk", "pair"); T("pairing says what it needs first", early.code === 2 && /share --network FOLDER/.test(early.said)); const alone = await ferry("desk", "sync"); T("and with one device there's nobody to ask", alone.code === 0 && alone.is.devices.length === 0) }
const link = await share("desk"), key = link.split("#")[1]
await ferry("desk", "read", await release("desk", 5), "--page", "4")
// Advance only the disposable shelf's deadline. A second link below checks the real lifetime.
{
  const temporary = await ferry("desk", "pair")
  const home = `${tmp}/desk-data`, db = new DatabaseSync(`${home}/${readdirSync(home).find(f => /^[0-9a-f]+-.*\.db$/.test(f))}`)
  try {
    const expired = db.prepare("update own set value = replace(value, ?, ' 0 ') where name = 'pair'").run(` ${temporary.is.until} `)
    if (expired.changes !== 1) throw Error("No pairing deadline to expire")
  } finally { db.close() }
  const attempt = await ferry("stranger", "join", temporary.is.link)
  T("a pairing link stops at its deadline", attempt.code === 2 && !existsSync(`${tmp}/stranger-data/ours`))
}
const beforePair = Math.floor(Date.now() / 1000), pair = await ferry("desk", "pair"), afterPair = Math.floor(Date.now() / 1000), join = pair.is.link
T("a pairing link is one line, and works for ten minutes", pair.code === 0 && pair.is.until >= beforePair + 600 && pair.is.until <= afterPair + 600 && /^ferry:\/\/[^/]+\/\?pair=[^#]+#/.test(join), join.replace(/pair=[^#]+/, "pair=…").slice(0, 40) + "…")

// Somebody listening while a new device joins.
const heard = [], tap = createServer(a => { const b = connect(+new URL(link).port, "127.0.0.1"); for (const [x, y] of [[a, b], [b, a]]) { x.on("data", d => heard.push(d)); x.on("error", () => {}); x.pipe(y) } })
await new Promise(ok => tap.listen(0, "127.0.0.1", ok))
{ const r = await ferry("tablet", "join", join.replace(/\/\/[^/]+/, `//127.0.0.1:${tap.address().port}`)), secret = readFileSync(`${tmp}/desk-data/ours`), all = Buffer.concat(heard)
  T("a new device joins, and is where the first one was", r.code === 0 && await page("tablet") === 4, r.said.trim().slice(0, 80)); T("both have the same secret, and only their owner can read it", secret.equals(readFileSync(`${tmp}/tablet-data/ours`)) && (statSync(`${tmp}/tablet-data/ours`).mode & 0o77) === 0)
  T("whoever listened heard no secret, no link and no name", all.length > 5000 && !all.includes(secret) && !all.includes(key) && !/GET |PUT |pair|place/.test(all.toString("latin1")), `${all.length} bytes heard`) }
{ const r = await ferry("stranger", "join", join); T("the link doesn't work twice", r.code === 2 && !existsSync(`${tmp}/stranger-data/ours`), r.said.trim().slice(0, 90)) }

const both = async () => { const r = await ferry("tablet", "sync"); return r.code === 0 ? r.is.devices : r.said }
// A normal page turn updates both the chapter position and the device's own position.
// Watch the tablet push both facts to the desk before any folder is connected.
{
  const positions = who => {
    const db = new DatabaseSync(`${tmp}/${who}-data/yours.db`, { readOnly: true })
    try {
      return db.prepare(`select lower(hex(p.about)) as chapter, p.value as page, p.at as turned,
        hex(n.about) as device, n.at as moved from fact p join fact n
        on n.value = lower(hex(p.about)) || ' ' || p.value
        where p.what = 'place' and n.what = 'now' and p.value = '3'`).all()
    } finally { db.close() }
  }
  const turned = await ferry("tablet", "read", await release("tablet", 5), "--page", "3")
  const local = positions("tablet"), before = positions("desk"), peers = await both()
  T("one page turn pushes both place and now directly to a paired device",
    turned.code === 0 && local.length === 1 && !before.length && peers.length === 1 && peers[0].link &&
    JSON.stringify(positions("desk")) === JSON.stringify(local))
  const resume = (await ferry("desk", "reading")).is.series[0]?.now
  const id = await release("desk", 5), opened = await ferry("desk", "pages", id)
  T("the other shelf resumes the same chapter and page after reopening",
    resume?.release === id && resume.page === 3 && resume.place === "3" && opened.is.page === 3 && !opened.is.done)
  await both()
  T("a repeated sync preserves both positions and their original times", JSON.stringify(positions("desk")) === JSON.stringify(local))
}
{ await ferry("tablet", "read", await release("tablet", 5), "--page", "5"); await ferry("tablet", "mark", await release("tablet", 3), "--page", "2"); const r = await both(), desk = (await ferry("desk", "sync")).is.devices; T("each knows the other is there", r.length === 1 && r.every(d => d.name && d.link) && desk.length === 1 && desk.every(d => d.name && d.link === null)); T("what you read on one is on the other", await page("desk") === 5 && r.length === 1, JSON.stringify(r)); T("so is what you marked", (await ferry("desk", "marks")).is.marks?.length === 1) }
{ await ferry("desk", "read", await release("desk", 5), "--off"); await both(); T("taking it back sticks on both", await page("tablet") === null && await page("desk") === null); await both(); await both(); T("and it stays taken back", await page("tablet") === null && await page("desk") === null) }
{ const id = async who => (await ferry(who, "series")).is.series[0].id; await ferry("tablet", "turn", await id("tablet"), "rtl"); await both(); const at = await ferry("desk", "shelf", "--series", await id("desk")); const way = await ferry("desk", "pages", await release("desk", 3)); T("a choice for a series finds it under another folder name", way.is.way === "rtl", JSON.stringify(way.is.way ?? at.is).slice(0, 60)) }

// What you remember, whether or not it's here.
{ const [desk, tablet] = await Promise.all(["desk", "tablet"].map(async who => (await ferry(who, "series")).is.series[0].id)), all = async (who, ...a) => (await ferry(who, "remembered", ...a)).is.remembered
  const other = async who => (await all(who, "--kind", "book"))[0].maybe.length, named = (await ferry("tablet", "series")).is.series[0].title; await ferry("desk", "remember", "--title", named, "--kind", "book", "--another"); await both(); const guess = await other("tablet"); await ferry("tablet", "remember", "--title", named, "--kind", "book", "--not", tablet); T("a wrong guess is gone once you say so", guess === 1 && await other("tablet") === 0); await ferry("tablet", "remember", "--title", named, "--kind", "book", "--off")
  const garden = (await ferry("desk", "remember", "--title", "Garden at night", "--link", "anilist:13", "--upto", "1", "--series", desk)).is; await ferry("desk", "remember", "--title", "A film", "--kind", "film"); await both()
  const there = await all("tablet"); T("what you remember is on both, and so is which series it is, whatever the folder's called", there.length === 2 && there.some(e => e.id === garden.id && e.upto === "1" && e.series[0]?.id === tablet), JSON.stringify(there.map(e => [e.title, e.series.map(s => s.title)])))
  const again = (await ferry("tablet", "remember", "--link", "anilist:13", "--title", "Garden at night", "--upto", "2")).is; await both(); T("saying it on the other device changes the same one", again.id === garden.id && (await all("desk", "--series", desk))[0]?.upto === "2")
  await ferry("tablet", "remember", "--id", garden.id, "--off"); await both(); T("removed on one, it's gone from both, and the files aren't", (await all("desk")).length === 1 && (await all("desk", "--off", "--kind", "comic")).length === 1 && (await works("desk")).length === 2)
  await ferry("desk", "remember", "--id", garden.id, "--back"); await both(); T("and back on one, it's back on both", (await all("tablet", "--series", tablet))[0]?.title === "Garden at night")
  const list = `${tmp}/list.xml`, kept = `${tmp}/kept.json`, manga = (id, title, upto) => `<manga><manga_mangadb_id>${id}</manga_mangadb_id><manga_title><![CDATA[${title}]]></manga_title><my_read_chapters>${upto}</my_read_chapters><my_status>Reading</my_status></manga>`
  writeFileSync(list, `<?xml version="1.0"?><myanimelist>${manga(9001, "Harbour Dog", 12)}${manga(9002, "Garden at Night", 40)}</myanimelist>`)
  const only = (await ferry("desk", "import", "--file", list, "--try")).is, before = await all("desk")
  T("a title alone cannot advance a paired entry", only.new === 1 && only.more === 0 && only.uncertain === 1 && only.review[0].choices[0].id === garden.id && before.length === 2 && before.find(e => e.id === garden.id).upto === "2")
  const resolve = JSON.stringify({ [only.review[0].id]: garden.id })
  const did = (await ferry("desk", "import", "--file", list, "--resolve", resolve)).is, twice = (await ferry("desk", "import", "--file", list)).is
  T("a confirmed match updates the intended entry once", did.new === 1 && did.more === 1 && twice.new + twice.more + twice.uncertain === 0 && (await all("desk", "--series", desk))[0]?.upto === "40", JSON.stringify([only, did, twice].map(d => [d.new, d.more, d.same])))
  const wrote = await ferry("desk", "export", kept), over = await ferry("desk", "export", kept), back = await ferry("tablet", "import", "--file", kept); await both()
  T("everything you did goes to another device in one file, and no file is ever written over", wrote.code === 0 && over.code !== 0 && back.is.new > 0 && (await all("tablet")).some(e => e.title === "Harbour Dog" && e.upto === "12") && (await ferry("tablet", "import", "--file", kept)).is.new === 0, over.said.trim().slice(0, 80))
}

// Each of them was somewhere else. The latest wins, and the other place is offered once.
{ const at = async who => (await ferry(who, "pages", await release(who, 5))).is.elsewhere; await ferry("tablet", "read", await release("tablet", 5), "--page", "2"); await ferry("desk", "read", await release("desk", 5), "--page", "4"); await both()
  const [desk, tablet] = [await at("desk"), await at("tablet")]; T("the latest place wins on both, and each hears where the other one was", await page("tablet") === 4 && await page("desk") === 4 && desk.length === 1 && desk[0].page === 2 && !desk[0].here && tablet.length === 1 && tablet[0].page === 2 && tablet[0].here, JSON.stringify([desk, tablet]))
  await ferry("desk", "read", await release("desk", 5), "--page", "3"); T("and once you've read on, it isn't said again", (await at("desk")).length === 0)
  // Both read offline again, this time with the newest position nearer the beginning.
  await both()
  await ferry("desk", "read", await release("desk", 5), "--page", "4")
  await ferry("tablet", "read", await release("tablet", 5), "--page", "1")
  await both()
  const previous = await at("tablet")
  T("rereading wins too, without losing the other device’s later page", await page("desk") === 1 && await page("tablet") === 1 && previous.some(p => !p.here && p.page === 4))
  await ferry("desk", "read", await release("desk", 5), "--off"); await both() }

// Somebody who can reach the desk but isn't one of its devices.
{ const r = await ferry("tablet", "join", link.replace(/invite=[^#]*/, `pair=${"ab".repeat(32)}`)); T("a guessed link gets nothing, and leaves your devices as they were", r.code === 2 && (await both()).length === 1, r.said.trim().slice(0, 90)) }

// A folder that something else carries, for devices that are never on together.
{ const notes = `${tmp}/cloud`; mkdirSync(notes); await ferry("desk", "sync", "--folder", notes); await ferry("tablet", "sync", "--folder", notes); await stops.get("desk")()
  await ferry("tablet", "read", await release("tablet", 3), "--page", "2"); const away = await ferry("tablet", "sync"); T("when the other one's off, it says so and leaves a note", away.code === 1 && away.is.devices.some(d => d.heard === null) && away.is.devices.some(d => d.name.endsWith("cloud") && d.heard !== null), away.is.devices?.map(d => d.why || "ok").join("; "))
  await ferry("desk", "sync"); T("the note is there when it wakes up", await page("desk", 3) === 2)
  const files = readdirSync(notes, { recursive: true }).filter(f => statSync(`${notes}/${f}`).isFile()), all = Buffer.concat(files.map(f => readFileSync(`${notes}/${f}`))).toString("latin1"); T("whoever carries the folder sees one note and one notice, and can't read them", files.length === 2 && !/place|mark|http/.test(all), files.map(f => f.slice(0, 8) + "…").join(", ")) }

// Moving to a new phone copies everything, the key and the secret too.
{ cpSync(`${tmp}/tablet-data`, `${tmp}/copy-data`, { recursive: true }); cpSync(`${tmp}/tablet`, `${tmp}/copy`, { recursive: true }); await share("desk", new URL(link).port); const before = (await ferry("desk", "sync")).is.devices.length; await ferry("copy", "look"); await ferry("copy", "sync"); await ferry("tablet", "sync")
  const all = (await ferry("desk", "sync")).is.devices; T("a copied device is still paired, and counts as one more", all.length === before + 1 && new Set(all.map(d => d.id)).size === all.length, `${before}, then ${all.length}`); T("each says when it was last on", all.filter(d => !d.id.startsWith("/")).every(d => d.on === 0)); await stops.get("desk")() }

// Joining somebody else's devices would leave your own, so it asks first and the link still works after.
{ const alone = "elsewhere"; mkdirSync(`${tmp}/${alone}`); await share(alone); await share("desk", new URL(link).port); const secret = who => readFileSync(`${tmp}/${who}-data/ours`), mine = secret("copy"), theirs = (await ferry(alone, "pair")).is.link
  const no = await ferry("copy", "join", theirs); T("a device that's already paired says who it would leave, and leaves nobody", no.code === 1 && no.is.with === null && no.is.others.length >= 2 && mine.equals(secret("copy")), no.is.others?.length)
  const yes = await ferry("copy", "join", theirs, "--again"), left = (await ferry("copy", "sync")).is.devices; T("asked again, it uses the same link and only knows the new one", yes.code === 0 && secret("copy").equals(secret(alone)) && !mine.equals(secret("copy")) && left.length === 1, left.map(d => d.name).join())
  const same = await ferry("tablet", "join", (await ferry("desk", "pair")).is.link); T("joining your own devices twice is fine", same.code === 0 && mine.equals(secret("tablet"))); await stops.get(alone)(); await stops.get("desk")() }

// Losing the tablet.
{ await share("desk", new URL(link).port); const again = await ferry("desk", "pair", "--again"); await ferry("phone", "join", again.is.link); await ferry("desk", "read", await release("desk", 5), "--page", "3"); const lost = await ferry("tablet", "sync"), kept = await ferry("phone", "sync")
  T("starting again leaves the lost one out", lost.code === 1 && await page("tablet") === null && /pair them again/.test(lost.said)); T("and the new one is up to date", kept.code === 0 && await page("phone") === 3) }
// Even with access to the same notes folder, the lost tablet gets no later bookmarks.
// Stop the only server so the phone can learn this one only from the folder.
{ await stops.get("desk")()
  const notes = `${tmp}/cloud`, marked = async who => (await ferry(who, "pages", await release(who, 5))).is.marks.includes(4)
  const met = result => result.is.devices.some(d => d.name.endsWith("/cloud") && d.heard !== null)
  T("neither device has the new bookmark yet", !await marked("tablet") && !await marked("phone"))
  await ferry("desk", "mark", await release("desk", 5), "--page", "4")
  const sent = await ferry("desk", "sync", "--folder", notes), lost = await ferry("tablet", "sync"), kept = await ferry("phone", "sync", "--folder", notes)
  T("the paired phone gets the new bookmark from the folder", met(sent) && met(kept) && await marked("phone"))
  T("the lost tablet still reaches that folder but gets no new bookmark", met(lost) && !await marked("tablet"))
  await ferry("phone", "sync", "--folder", "") // The next checks use the direct line again.
  await share("desk", new URL(link).port) }
// Nobody presses anything. It reads first, because a page turned just after the first swap waits a minute for the next.
{ await ferry("phone", "read", await release("phone", 5), "--page", "2"); await share("phone"); let took = 0; while (await page("desk") !== 2 && took < 80) { await wait(1000); took++ } T("while they share, it happens by itself", await page("desk") === 2, `${took} s`) }
// Enough read that the note is in pieces.
{ mkdirSync(`${tmp}/desk/Long`); for (let n = 1; n <= 270; n++) writeFileSync(`${tmp}/desk/Long/Chapter ${n}.cbz`, zip([["1.png", picture()]])); cpSync(`${tmp}/desk/Long`, `${tmp}/phone/Long`, { recursive: true }); await Promise.all([ferry("desk", "look"), ferry("phone", "look")])
  const all = async who => (await ferry(who, "shelf", "--most", "500")).is.works.filter(w => w.pages === 1), todo = await all("desk"), count = todo.length
  await Promise.all(Array.from({ length: 6 }, async () => { for (let w; w = todo.pop();) await ferry("desk", "read", w.release) })); await ferry("phone", "sync"); const done = (await all("phone")).filter(w => w.done).length
  T("a long note crosses in pieces, and nothing's missed", count === 270 && done === count, `${done} chapters`) }

// A code can only lead to one of four doors, so this needs one that nothing else on this computer is using.
{ const free = port => new Promise(ok => { const s = createServer().once("error", () => ok(false)).listen(port, "0.0.0.0", () => s.close(() => ok(true))) })
  let port = 0; for (const p of [7080, 7079, 7078, 7077]) if (!port && await free(p)) port = p
  if (!port) T("a typed code needs a free door from 7077 to 7080", false, "all four are in use")
  else {
    for (const who of ["typed", "typist"]) mkdirSync(`${tmp}/${who}`)
    await share("typed", port); const { typed } = (await ferry("typed", "pair")).is, ours = who => readFileSync(`${tmp}/${who}-data/ours`)
    T("a device at a usual door shows eight digits too", /^\d{4} \d{4}$/.test(typed), typed)
    // The next secret, for the same place.
    const all = +typed.replace(" ", ""), near = `${all < 1024 ? all + 1024 : all - 1024}`.padStart(8, "0"), no = await ferry("typist", "join", near)
    T("a wrong code gets nothing", no.code === 2 && /didn't work/.test(no.said) && !existsSync(`${tmp}/typist-data/ours`), no.said.trim().slice(0, 90))
    const yes = await ferry("typist", "join", typed); T("the right one pairs them", yes.code === 0 && ours("typed").equals(ours("typist")), yes.said.trim().slice(0, 90))
    const again = await ferry("stranger", "join", typed, "--again"); T("and works once", again.code === 2, again.said.trim().slice(0, 90)); await stops.get("typed")()
  } }

exit()
