// The first time Ferry opens: a lamp warms up, you come aboard, your comics sail in, and the covers land on your shelf.
// Add ?fold=beside or ?fold=above to see it on a folding phone.
{
  const $ = s => document.querySelector(s), canvas = $("#sea"), c = canvas.getContext("2d"), calm = matchMedia("(prefers-reduced-motion:reduce)").matches, light = matchMedia("(prefers-color-scheme:light)").matches
  const wait = s => new Promise(r => setTimeout(r, calm ? 0 : s * 1000)), out = t => 1 - (1 - t) ** 3, both = t => t * t * (3 - 2 * t), glide = t => 1 - (1 - t) ** 1.8
  const s = { t: 0, W: 0, H: 0, D: 1, horizon: 0, warm: 0, body: 0, spread: 0, way: 0, run: 0, trip: 0, dawn: 0, ours: { x: 0, y: 0, size: 1, lampOnly: true }, crew: [], flying: [], others: [], quiet: null, shelf: "#0b1619" }
  let act = "", room, log = [], moves = [], last = 0, going = false, run = 0, works = [], total = 0, own = false, clear = null

  /* Moving things. Each move changes one number from where it is now to where it should be. */
  const move = (what, key, goal, long, curve = out, late = 0) => new Promise(done => { moves = moves.filter(m => m.what !== what || m.key !== key); if (calm || !long) { what[key] = goal; done(); wake() } else { moves.push({ what, key, from: null, goal, long, curve, late, t: 0, done }); wake() } })
  const step = now => { const dt = Math.min((now - last) / 1000, .05); last = now; if (!calm) { s.t += dt; s.trip += dt * .2; s.run += dt * s.way * 11 }
    for (const m of moves) { m.t += dt; if (m.t < m.late) continue; m.from ??= m.what[m.key] ?? 0; const k = Math.min(1, (m.t - m.late) / m.long); m.what[m.key] = m.from + (m.goal - m.from) * m.curve(k); if (k === 1) { m.over = true; m.done() } } moves = moves.filter(m => !m.over); s.crew.forEach(pose); sail()
    if (s.quiet && clear) for (const k in clear) s.quiet[k] += (clear[k] - s.quiet[k]) * (calm ? 1 : 1 - Math.exp(-dt * 4)); else s.quiet = clear && { ...clear } // the sea closes in gently, not all at once
    SEA.draw(c, s); going = !document.hidden && (moves.length > 0 || s.flying.length > 0 || !calm && s.dawn < 1); if (going) requestAnimationFrame(step) }
  /** Your boat pulls a little ahead as it gathers speed. Its wake lies where it has just been, and the sea carries that away. */
  const sail = () => {
    if (!room || s.ours.keep) return; s.ours.way = s.way; s.ahead = s.way * room.unit * .15; s.ours.x = room.home + s.ahead; log.push({ t: s.t, run: s.run, way: s.way }); while (log[0].t < s.t - 5) log.shift()
    s.wake = log.some(l => l.way > .01) ? log.map(l => ({ x: room.home + l.way * room.unit * .15 - (s.run - l.run) * SEA.grain(s.ours.y - s.horizon), y: s.ours.y, size: s.ours.size, age: s.t - l.t, way: l.way })).reverse() : null
  }
  const wake = () => { if (!going) { going = true; last = performance.now(); requestAnimationFrame(step) } }
  document.addEventListener("visibilitychange", () => { if (document.hidden) SOUND.rest(); else { SOUND.wake(); wake() } })

  /* Where everything goes. The words and the sea each get one side of a fold, and nothing is drawn across it. */
  // Safari on an iPhone Duo doesn't say it folds (checked on iOS 27.3), and `screen` is always the small outer one. So any touch window of that size keeps its middle clear.
  const creased = () => matchMedia("(pointer:coarse)").matches && Math.min(outerWidth, outerHeight) >= 600 && Math.max(outerWidth, outerHeight) <= 1000
  const halves = (W, H) => ({ way: "beside", a: { x: 0, y: 0, w: W / 2 - 12, h: H }, b: { x: W / 2 + 12, y: 0, w: W / 2 - 12, h: H } })
  const fold = () => { const asked = new URLSearchParams(location.search).get("fold"), W = innerWidth, H = innerHeight; if (asked === "beside") return halves(W, H); if (asked === "above") return { way: "above", a: { x: 0, y: 0, w: W, h: H / 2 - 12 }, b: { x: 0, y: H / 2 + 12, w: W, h: H / 2 - 12 } }
    const parts = window.viewport?.segments ?? window.visualViewport?.segments; if (parts?.length !== 2) return creased() && W > H ? halves(W, H) : null; const [a, b] = [...parts].map(r => ({ x: r.left, y: r.top, w: r.width, h: r.height })); return { way: b.x > a.x ? "beside" : "above", a, b } }
  function place() {
    const W = s.W = innerWidth, H = s.H = innerHeight, f = fold(), wide = f ? f.way === "beside" : W >= 720 && W / H > .95; s.D = Math.min(devicePixelRatio || 1, 2); canvas.width = W * s.D; canvas.height = H * s.D
    const edge = Math.max(24, (W - 1240) / 2), tall = Math.max(H * .46, Math.min(H * .68, 440)), text = f ? f.way === "beside" ? f.a : f.b : wide ? { x: edge, y: 0, w: Math.min(500, W * .42), h: H } : { x: 0, y: H - tall, w: W, h: tall }, sea = f ? f.way === "beside" ? f.b : f.a : wide ? { x: edge + text.w, y: 0, w: W - 2 * edge - text.w, h: H } : { x: 0, y: 0, w: W, h: H - tall }
    for (const k of "xywh") $("#words").style.setProperty("--" + k, text[k] + "px"); document.body.classList.toggle("low", !wide)
    const unit = Math.min(sea.w / 4.6, sea.h / (wide ? 5 : 3.9), 150); s.horizon = sea.y + sea.h * (wide ? .46 : .5); room = { sea, unit, wide, home: sea.x + sea.w / 2, floor: sea.y + sea.h * (wide ? .9 : .97) }
    if (!s.ours.keep) Object.assign(s.ours, { x: sea.x + sea.w / 2, ...ourPlace() }); s.crew.forEach(pose)
    s.others = [-.46, -.33, -.17, -.02, .14, .3, .45].map((x, i) => ({ x: sea.x + sea.w * (.5 + x), size: unit * (.24 + (i * 37 % 10) / 70), there: s.others[i]?.there ?? 0, lit: s.others[i]?.lit ?? 0 }))
    const width = Math.min(W, 1240) - 48, cols = Math.max(3, Math.min(8, Math.round(width / 180))); document.documentElement.style.setProperty("--cols", f?.way === "beside" ? Math.max(4, cols + cols % 2) : cols); document.documentElement.style.setProperty("--gap", (f?.way === "beside" ? Math.max(24, f.b.x - f.a.w) : W < 600 ? 14 : 22) + "px"); s.shelf = getComputedStyle(document.body).backgroundColor; hush(); wake()
  }
  const deep = u => s.horizon + (room.floor - s.horizon) * u, ourPlace = () => act === "arrive" || act === "share" ? { y: deep(.6), size: room.unit * 1.05 } : { y: deep(.5), size: room.unit * 1.9 }
  const SLOTS = [[-.36, .16, .62], [.36, .16, .62], [-.13, .1, .56], [.13, .12, .56], [-.4, .5, .82], [.4, .5, .82], [-.21, .42, .76], [.21, .42, .76], [-.4, .95, 1], [.4, .95, 1], [-.175, .99, 1], [.175, .99, 1]]
  const slot = i => { const [x, u, k] = SLOTS[i]; return { x: room.sea.x + room.sea.w * (.5 + x), y: deep(u), size: room.unit * k * .92 } }
  /** Where a boat is on its way in. Its distance shrinks steadily, so it grows slowly at first and glides to a stop, the way a real one would. */
  const FAR = 4.5, pose = (b, i) => {
    const goal = slot(i), across = SLOTS[i][0], near = 1 / (FAR + (1 - FAR) * b.way), k = (near - 1 / FAR) / (1 - 1 / FAR), from = room.sea.x + room.sea.w * (.5 + across * .55), turn = Math.sin(k * Math.PI) * Math.sign(across), round = Math.max(0, .4 - Math.abs(across)) * .5 // the ones in the middle swing wide, so they go round your boat
    Object.assign(b, { x: from + (goal.x - from) * k + turn * room.sea.w * round, y: s.horizon + (goal.y - s.horizon) * near, size: goal.size * near, tilt: turn * .035 })
  }
  /** Dashes keep clear of whatever is being said. */
  const hush = () => { const now = document.querySelector("#words section:not([hidden],.out)") ?? document.querySelector("#words section:not([hidden])"); clear = now && $("#shelf").hidden ? (({ left, top, right, bottom }) => ({ left, top, right, bottom }))(now.getBoundingClientRect()) : null }

  /** Shows one step's words, and tells a screen reader. */
  function show(name) {
    act = name; let leaving = false; for (const e of document.querySelectorAll("#words section")) { clearTimeout(e.going); const here = e.dataset.act === name; e.inert = !here; if (here) { e.classList.remove("out"); e.hidden = false } else if (!e.hidden) { if (calm || $("#words").hidden) e.hidden = true; else { leaving = true; e.classList.add("out"); e.going = setTimeout(() => { e.hidden = true; e.classList.remove("out"); hush() }, 420) } } }
    $("#words").classList.toggle("after", leaving); $("#skip").hidden = name !== "" && name !== "hello"; hush(); if (name && name !== "hello") $(`[data-act=${name}] h1`).focus({ preventScroll: true })
  }
  const reset = () => { run++; moves = []; log = []; SHARING.stop(); document.body.classList.remove("daily"); $("#shelf").hidden = true; $("#words").hidden = false; $(".tools").hidden = false; scrollTo(0, 0); Object.assign(s, { warm: 0, body: 0, spread: 0, way: 0, run: 0, wake: null, dawn: 0, crew: [], flying: [] }); s.ours = { x: 0, y: 0, size: 1, lampOnly: true }; s.others.forEach(o => { o.there = o.lit = 0 }) }

  async function hello() {
    reset(); const mine = run; show(""); act = "hello"; place(); $("#on").hidden = true
    for (const [goal, long] of [[.75, .09], [.1, .07], [.5, .05], [.06, .28], [.9, .12], [.55, .16], [1, .7]]) { await move(s, "warm", goal, long); if (mine !== run || act !== "hello") return } // an old bulb catching
    move(s, "body", 1, 1.1, both); move(s, "spread", 1, 2.6, both); await wait(1.3); if (mine === run && act === "hello") show("hello")
  }
  /** You're under way: the bow lifts, the sea runs past and a wake opens behind, then it all settles. The next words arrive while it's still moving. */
  async function aboard() {
    SOUND.ready(); SOUND.horn(); const mine = run; show(""); act = "leaving"; moves = moves.filter(m => m.what !== s); for (const k of ["warm", "body", "spread"]) move(s, k, 1, .6)
    move(s, "way", 1, 2.2, both).then(() => mine === run && act !== "arrive" && move(s, "way", 0, 4.4, both, .6)); await wait(2.5); if (mine === run && act === "leaving") bring()
  }
  const bring = () => { if (act !== "leaving") { moves = []; s.way = 0 } s.warm = s.body = s.spread = 1; $("#trouble").hidden = true; show("bring"); wake() }

  /** Covers sail in from the horizon. Only the first twelve get a boat. The rest are on the shelf when you arrive. */
  function sailIn(w) { const i = works.push(w) - 1; if (i >= SLOTS.length) return; const b = { work: w, art: SEA.hoist(w.art), way: 0, own: i * 2.4, alpha: 0 }, late = i * .22; pose(b, i); s.crew.push(b); move(b, "way", 1, 4.6, glide, late); move(b, "alpha", 1, 1.1, both, late); wait(late + 3).then(() => SOUND.note(i)) }
  const limit = 60
  function summary() {
    const unread = Math.min(limit, total) - works.length
    const details = [`${total.toLocaleString()} found`]
    if (total > limit) details.push(`Only the first ${limit} were checked`)
    if (unread) details.push(`${unread} ${unread === 1 ? "cover" : "covers"} couldn’t be read`)
    return details.join(". ") + "."
  }
  async function arrive(found) {
    const mine = run; own = !!found; works = []; s.crew = []; total = found ? found.length : 12; $("#count").textContent = 0; $("#who").textContent = found ? "Reading covers." : "These are ours, so you can look round."; $("#kind").textContent = found ? "found" : "aboard"; $("#on").hidden = true; show("arrive"); const goal = ourPlace(); move(s, "way", 0, 1.2); move(s.ours, "y", goal.y, 2.6, both); move(s.ours, "size", goal.size, 2.6, both)
    const tally = { n: 0 }, counting = move(tally, "n", total, Math.min(5.4, 1.6 + total * .32), both), tick = setInterval(() => $("#count").textContent = Math.round(tally.n).toLocaleString(), 60)
    if (found) await FOLDER.covers(found, limit, w => { if (mine === run) sailIn(w) }); else COVERS.ours().forEach(sailIn)
    await counting; clearInterval(tick); if (mine !== run) return
    $("#count").textContent = works.length.toLocaleString(); $("#kind").textContent = "aboard"
    if (found) $("#who").textContent = works.length === total ? "All where you left them." : summary() + " The files are untouched."
    $("#on").hidden = false; hush()
  }
  const light7 = on => s.others.forEach((o, i) => { move(o, "there", 1, .8, out, i * .06); move(o, "lit", on ? 1 : 0, on ? .7 : .35, out, on ? .3 + i * .13 : i * .03) })
  const share = () => { show("share"); s.crew.forEach(b => move(b, "alpha", .1, .8)); light7($("#pass").checked) }

  /** Every cover lifts off its boat and lands in its own place on the shelf. */
  async function land() {
    const mine = run, starts = s.crew.map(b => ({ ...SEA.sail(b), work: b.work })); works.sort((a, b) => (a.at ?? 0) - (b.at ?? 0)); fill(); $("#words").hidden = true; $(".tools").hidden = true; $("#shelf").hidden = false; $("#shelf header").style.visibility = ""; act = "shelf"; SOUND.end(); clear = s.quiet = null; s.crew.forEach(b => b.bare = true); const cells = [...$("#grid").children]
    move(s, "dawn", 1, 1.1, both); s.flying = starts.map(({ work, ...from }, n) => ({ ...from, art: work.art, i: works.indexOf(work), n })); cells.forEach((e, i) => e.classList.toggle("in", !s.flying.some(f => f.i === i)))
    await Promise.all(s.flying.map(async f => { const r = cells[f.i].firstChild.getBoundingClientRect(), late = f.n * .055, long = 1.05; move(f, "x", r.x, long, both, late); move(f, "w", r.width, long, both, late); move(f, "h", r.height, long, both, late); await move(f, "y", Math.min(f.y, r.y) - 50, long * .42, out, late); await move(f, "y", r.y, long * .58, both); await wait(.03); f.done = true; cells[f.i].classList.add("in"); s.flying = s.flying.filter(x => !x.done) }))
    if (mine === run) { s.crew = []; $("#shelf h1").focus({ preventScroll: true }); try { localStorage.setItem("ferry-first", "done") } catch { } marks(); wake() }
  }
  function fill() {
    const count = `${works.length.toLocaleString()} ${works.length === 1 ? "comic" : "comics"}`
    const detail = own && works.length !== total ? summary() + " " : ""
    $("#sum").textContent = count + (own ? ". " + detail + "Only you can see these" : $("#pass").checked ? "" : ". Not sharing")
    $("#grid").replaceChildren(...works.map((w, i) => { const li = document.createElement("li"); li.style.setProperty("--i", i); const line = document.createElement("div"), name = document.createElement("span"), says = document.createElement("span"); name.textContent = w.name; says.className = "says"; line.innerHTML = SHARING.LAMP; line.prepend(name, says); li.append(w.art, line); return li })) }

  /** Your own folder is private, so nothing in it is marked. Three of ours pretend to be shared. */
  const marks = () => SHARING.show(own || !$("#pass").checked ? [] : [...$("#grid").children].filter((_, i) => [1, 4, 7].includes(i)))

  /** Every other time: the lamp warms, takes its place, and you're reading. Under a second. */
  async function daily() {
    reset(); if (!own && !works.length) { works = COVERS.ours(); total = works.length } place(); act = "shelf"; $("#words").hidden = true; $(".tools").hidden = true; s.spread = 0; s.ours.lampOnly = false; Object.assign(s.ours, { x: s.W / 2, y: s.H / 2 + 20, size: 84, keep: true, night: "#0b1619", day: light ? "#eef2f2" : undefined }); fill(); move(s, "body", 1, .25); await move(s, "warm", 1, .32)
    document.body.classList.add("daily"); $("#shelf").hidden = false; [...$("#grid").children].forEach(e => e.classList.add("in")); const mark = $("#shelf header>svg"), r = mark.getBoundingClientRect(); mark.style.visibility = "hidden"; if (light) s.ours.day = "#0b1619"
    move(s, "dawn", 1, .4, both); move(s.ours, "x", r.x + r.width / 2, .5, both); move(s.ours, "size", r.width, .5, both); await move(s.ours, "y", r.y + r.height * 54 / 64, .5, both); mark.style.visibility = ""; s.ours.keep = false; $("#shelf h1").focus({ preventScroll: true }); marks(); wake()
  }

  $("#aboard").onclick = aboard; $("#skip").onclick = () => { SOUND.ready(); bring() }; $("#look").onclick = () => { SOUND.ready(); arrive(null) }; $("#on").onclick = share; $("#pass").onchange = e => light7(e.target.checked); $("#open").onclick = land; $("#again").onclick = hello; $("#daily").onclick = daily
  $("#sound").onclick = e => { const on = e.target.ariaPressed !== "true"; e.target.ariaPressed = on; SOUND.set(on) }
  $("#folder").onchange = e => { SOUND.ready(); const found = FOLDER.works(e.target.files); e.target.value = ""; if (found.length) return arrive(found); $("#trouble").textContent = "No comics in there. Ferry reads CBZ files and folders of pictures."; $("#trouble").hidden = false; hush() }
  addEventListener("keydown", e => { if (e.key === "Escape" && !$("#skip").hidden) bring() }); addEventListener("resize", place)
  document.fonts.ready.then(hello)
}
