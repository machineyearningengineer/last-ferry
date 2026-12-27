/* The page itself. `now` is worked out from the disk each time, so there's no second copy of the truth to go stale. */
const LIMIT = 40 << 20, named = h => h === MINE ? "your copy" : h === WEB ? "the source" : "another tab"
let at = 0, comic = null, now = {}, busy = false, stop = false, shown = ""
const status = t => { $("#from").textContent = t }
const stamp = async (who, it) => utf.encode(await seal(who, it))

async function publish(title, pages, keep) {
  const who = keep ? await take("about", "who") : await make(), by = who.id, number = keep ? now.number + 1 : 1, list = [] // half of this key can never leave the browser, and it takes both halves to sign
  if (!keep) { await wipe(); await put("about", "made", Date.now()); await put("about", "who", who) }
  for (const p of pages) { if (p.b) { p.print = await sha(p.b); await put(WEB, "f/" + p.print, p.b) } list.push({ print: p.print, type: p.type, bytes: p.b?.length ?? p.bytes, alt: p.alt }) }
  const release = await stamp(who, { kind: "release", by, title, number, docks: [], files: list }), print = await sha(release)
  await put(WEB, "f/" + print, release); await put(WEB, `by/${by}.json`, await stamp(who, { kind: "latest", by, number, list: print })); await put("about", "by", by); say({ kind: "changed" })
}

/** Keep a copy, page by page, from anywhere that answers. Every page is checked by the real client before it's saved. */
async function carry() {
  busy = true; stop = false; const from = new Set; let lost = 0
  try {
    const r = await open(now.by, docks()), notice = await any(docks(), `by/${now.by}.json`, 8192, async b => { const n = await signed(b, now.by); if (n.number !== r.number) throw Error("older"); return [b, n.list] }), [raw, print] = notice[0]
    for (const p of r.files) { if (await has(MINE, "f/" + p.print)) continue; if (stop) break
      const why = [], b = await pull(docks().slice(1), p.print, p.bytes, { why, tries: 2 }).catch(() => null); if (!b) { lost++; continue } await put(MINE, "f/" + p.print, b); from.add(named(new URL(docks().slice(1).find(d => !why.some(w => w.startsWith(d + ":"))) ?? docks()[1]).host))
      if (why.some(w => w.includes("changed page"))) from.add("a second copy, because one page was damaged"); await facts(); draw(); hello(); await new Promise(r => setTimeout(r, 260)) } // slow enough to watch
    if (!lost && !stop) {
      const [list] = await any(docks(), "f/" + print, 4 << 20, async b => { if (await sha(b) !== print) throw Error("changed"); return b })
      await put(MINE, "f/" + print, list)
      await put(MINE, `by/${now.by}.json`, raw)
    }
    busy = false; await refresh()
    if (lost) status(`${lost} ${lost === 1 ? "page has" : "pages have"} no good copy yet. The rest are saved.`)
    else if (stop) status("Stopped. Press the button to carry on.")
    else if (!now.kept) status(`You have an older copy and ${now.have} of ${now.of} pages of the latest one. Switch the source back on or ask a tab with the fix.`)
    else status(from.size ? `You have every page. They came from ${[...from].join(" and ")}.` : "You already have every page.")
  } catch (e) {
    busy = false; await refresh()
    if (e?.name === "QuotaExceededError") throw e
    status("Nobody who’s switched on has the missing pages.")
  }
}

/** What's true right now, read from the disk. */
async function facts() {
  const by = await take("about", "by"), off = !!await take("about", "off"), bent = await take("about", "bent"); now = { by, off, bent, have: 0, of: 0 }; if (!by) return
  // Read the newest list straight from the website's disk, so we can show progress even while it's "off". The reader below never does this.
  const n = JSON.parse(JSON.parse(text(await take(WEB, `by/${by}.json`))).body), r = JSON.parse(JSON.parse(text(await take(WEB, "f/" + n.list))).body); Object.assign(now, { number: n.number, of: r.files.length, pages: r.files, title: r.title, kept: await has(MINE, "f/" + n.list), had: await has(MINE, `by/${by}.json`) })
  for (const p of r.files) now.have += await has(MINE, "f/" + p.print)
}
function places() {
  const row = (name, on, note) => { const li = document.createElement("li"), i = document.createElement("i"), s = document.createElement("span"); li.className = on ? "on" : ""; s.textContent = note; li.append(i, name, s); return li }
  $("#places").replaceChildren(...!now.by ? [] : [row("The source", !now.off, now.off ? "Off" : now.bent ? "One page damaged" : "On"), row("Your copy", now.have > 0, `${now.have} of ${now.of}`), ...[...crew.values()].map(c => row("Another tab", c.have > 0, `${c.have} of ${c.of}`))])
}
function draw() {
  const done = [!!now.by, now.kept, now.kept && now.off, now.kept && crew.size > 0, now.number > 1 && now.kept], here = done.indexOf(false); done.forEach((d, i) => { const li = $("#act" + (i + 1)); li.classList.toggle("done", d && i !== here); li.classList.toggle("here", i === here) })
  $("#sample").textContent = now.by ? "Start again with the sample" : "Use the sample comic"; $("#carry").disabled = !now.by || now.kept && !busy; $("#carry").textContent = busy ? "Stop" : now.kept ? "You have every page" : now.had ? "Fetch what changed" : now.have ? "Carry on" : "Keep a copy"
  $("#power").disabled = $("#bend").disabled = !now.by; $("#power").textContent = now.off ? "Switch it back on" : "Switch it off"; $("#bend").textContent = now.bent ? "Undo the damage" : "Damage a page at the source"
  $("#fix").disabled = !now.by || now.off || busy || now.number > 1; $("#fix").textContent = now.number > 1 ? "The fix is published" : now.by && now.off ? "Switch the source on first" : "Publish the fix"
  $("#back").disabled = $("#next").disabled = !comic; $("#count").textContent = comic ? `${at + 1} of ${comic.files.length}` : ""; places()
}
/** The reader. It knows nothing the real reader wouldn't: a key and some places to look. */
async function show() {
  if (!now.by) { comic = null; draw(); return }
  const turn = shown = now.by + at + Math.random()
  try {
    comic = await open(now.by, docks()); at = Math.min(at, comic.files.length - 1); const p = comic.files[at], why = [], places = docks(), b = await pull(places, p.print, p.bytes, { why, tries: 1 }); if (turn !== shown) return
    const from = new URL(places.find(d => !why.some(w => w.startsWith(d + ":"))) ?? places[0]).host; URL.revokeObjectURL($("#pic").src); $("#pic").src = URL.createObjectURL(new Blob([b], { type: p.type })); $("#pic").alt = p.alt || `Page ${at + 1}`; $("#pic").hidden = false; $("#empty").hidden = true
    status(why.some(w => w.includes("changed page")) ? `A damaged page was thrown away. This one came from ${named(from)}.` : `This page came from ${named(from)}.`)
  } catch { if (turn !== shown) return; $("#pic").hidden = true; $("#empty").hidden = false; const bad = now.bent && now.bent === now.pages[at]?.print && !now.off; $("#empty").textContent = bad ? "This page was damaged, and there’s no good copy yet." : "Nobody who’s switched on has this page."; status(bad ? "Ferry never shows a page it can’t prove." : comic ? "Keep a copy first, then switch the source off." : "Every copy is out of reach.") }
  draw()
}
const hello = () => say({ kind: "here", have: now.have, of: now.of }), refresh = async () => { await facts(); draw(); hello(); if (!busy) await show(); const { usage } = await navigator.storage?.estimate?.() ?? {}; $("#room").textContent = usage ? `This site is using about ${Math.max(1, Math.round(usage / 1048576))} MB of this browser’s storage.` : "" }
const opened = Promise.withResolvers() // the browser takes a moment to open its storage, and somebody quick can press a button first
const act = f => async () => { await opened.promise; try { await f() } catch (e) { busy = false; status(e?.name === "QuotaExceededError" ? "This browser has run out of room for the demo." : e.message) } }

$("#sample").onclick = act(async () => { at = 0; await publish("The Last Ferry", SAMPLE.map((s, i) => ({ b: Uint8Array.from(atob(s), c => c.charCodeAt(0)), type: "image/webp", alt: `Page ${i + 1} of The Last Ferry` }))); await refresh() })
$("#files").onchange = e => act(async () => {
  const list = [...e.target.files].sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true })), good = list.filter(f => PICTURES.has(f.type)); e.target.value = ""; if (!list.length) return
  if (!good.length) throw Error("Those aren’t pictures this demo can show."); if (good.length > 30 || good.reduce((n, f) => n + f.size, 0) > LIMIT) throw Error("That’s too much for the demo. Try up to 30 pictures and 40 MB.")
  at = 0; await publish("Your comic", await Promise.all(good.map(async (f, i) => ({ b: new Uint8Array(await f.arrayBuffer()), type: f.type, alt: `Page ${i + 1}` })))); await refresh()
})()
$("#carry").onclick = act(async () => { if (busy) { stop = true; return } await carry() })
$("#power").onclick = act(async () => { await put("about", "off", !now.off); say({ kind: "changed" }); await refresh() })
$("#bend").onclick = act(async () => { await put("about", "bent", now.bent ? "" : now.pages[at].print); say({ kind: "changed" }); await refresh() })
$("#fix").onclick = act(async () => {
  const p = now.pages[0], pic = await createImageBitmap(new Blob([await take(WEB, "f/" + p.print)], { type: p.type })), c = document.createElement("canvas"), g = c.getContext("2d"); c.width = pic.width; c.height = pic.height; g.drawImage(pic, 0, 0)
  const u = c.width / 12; g.fillStyle = "#ffc845"; g.fillRect(c.width - u * 5, c.height - u * 2, u * 5, u * 2); g.fillStyle = "#0e1b1e"; g.font = `700 ${u * .85}px sans-serif`; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText("Corrected", c.width - u * 2.5, c.height - u)
  const blob = await new Promise(ok => c.toBlob(ok, "image/webp", .9)), was = now.pages; await publish(now.title, [{ b: new Uint8Array(await blob.arrayBuffer()), type: blob.type, alt: p.alt }, ...was.slice(1)], true); at = 0; await refresh()
  const d = diff({ files: was }, { files: now.pages }); status(`Page ${d.redrawn.join(", ")} changed and ${d.same} stayed the same. That’s ${Math.round(d.bytes / 1024)} KB to fetch.`)
})
$("#next").onclick = act(() => { at = (at + 1) % comic.files.length; return show() }); $("#back").onclick = act(() => { at = (at + comic.files.length - 1) % comic.files.length; return show() })
$("#clear").onclick = act(async () => {
  const button = $("#clear"), note = $("#deletion")
  button.disabled = true
  $("#play").hidden = true
  $("#room").textContent = ""
  note.textContent = "Deleting the demo comic and its copies…"
  say({ kind: "cleared" })
  closing = true
  air?.close()
  db.close()
  try {
    const q = indexedDB.deleteDatabase("last-ferry-play")
    q.onblocked = () => { note.textContent = "Deletion is waiting. Close the other Play tabs and keep this one open." }
    await ask(q)
  } catch {
    note.textContent = "This browser couldn’t delete the demo data. Close the other Play tabs, reload and try again."
    button.textContent = "Reload to retry"
    button.disabled = false
    button.onclick = () => location.reload()
    return
  }
  sessionStorage.removeItem("ferry")
  location.reload()
})
addEventListener("pagehide", () => say({ kind: "bye" })); setInterval(() => {
  hello()
  const before = crew.size
  for (const [t, c] of crew) if (Date.now() - c.at > 150000) crew.delete(t)
  if (crew.size !== before) draw()
}, 20000) // a sleeping tab may only wake once a minute

$("#friend").href = location.href.split("#")[0]
try { if (!globalThis.crypto?.subtle) throw Error("insecure"); await start(); await crypto.subtle.generateKey("Ed25519", false, ["sign", "verify"]); say({ kind: "here", have: 0, of: 0 }); await refresh(); opened.resolve() }
catch (e) { $("#play").hidden = true; $(".end").hidden = true; $("#cant").hidden = false; $("#cant").textContent = e?.message === "insecure" ? "This needs a secure address, or the file opened from your own disk." : "This browser is too old for the demo, or it’s blocking storage. Try a normal window in an up-to-date browser." }
