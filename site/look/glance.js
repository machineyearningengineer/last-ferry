// Draws every state a cover, a chapter and a page can be in. The numbers are pretend. The marks are the real ones.
const GLANCE = (async () => {
  const root = document.querySelector(".glance"), $ = s => root.querySelector(s), asked = matchMedia("(prefers-reduced-motion:reduce)")
  const LIGHT = '<svg viewBox="35 3 22 34" aria-hidden="true"><path d="M42 6H54V34H37.5Z"/></svg>', lamp = (lit, id = "") => `<span class="lamp${lit ? " lit" : ""}" ${id && `id="${id}"`}>${LIGHT}</span>`
  const stop = is => `<i class="stop ${is}"></i>`, flex = (kind, n) => `<i class="${kind}" style="flex:${n} 0 0"></i>`
  const route = (part, whole, end = "") => `<div class="route" aria-hidden="true">${flex("sailed", part)}${stop(part < whole ? "here" : "done")}${flex("ahead", whole - part)}${end && stop(end)}</div>`
  await document.fonts.ready
  const covers = COVERS.ours(), art = n => covers[n % covers.length].art, wait = ms => new Promise(r => setTimeout(r, ms))
  const paint = (canvas, n) => canvas.getContext("2d").drawImage(art(n), 0, 0)

  // Which cover, what the words say, and what's drawn: a line, a lamp, or the state of the picture itself.
  const SHELF = {
    you: [[9, "12 chapters"], [1, "3 of 8 read", { line: route(3, 8) }], [7, "1 new", { line: route(7, 8, "new") }], [5, "Read"]],
    them: [[4, "Private"], [3, "Shared", { lamp: lamp(false) }], [8, "Sending to 2 people", { lamp: lamp(true, "one") }], [10, "5 of 9 read, sending", { line: route(5, 9), lamp: lamp(true, "two") }]],
    copy: [[2, "0 of 40 pages", { is: "arriving", id: "tide" }], [6, "Paused, 26 of 40 pages", { is: "arriving held", at: 65 }], [0, "2 pages damaged", { is: "torn", id: "torn", alarm: true }], [11, "Source gone. You have it all"]],
  }
  for (const [group, books] of Object.entries(SHELF)) $(`[data-group=${group}]`).innerHTML = books.map(([n, says, { line = "", lamp = "", is = "", id = "", at = 0, alarm } = {}]) =>
    `<li><div class="cover ${is}" ${id && `id="${id}"`} style="--in:${at}%">${is && '<i class="place"></i>'}<canvas width="240" height="360" data-art="${n}" aria-hidden="true"></canvas>${is.startsWith("arriving") ? '<i class="tide"></i>' : ""}${lamp}</div><div class="room">${line}</div><b>${covers[n].name}</b><small${alarm ? ' class="alarm"' : ""}>${says}</small></li>`).join("")
  root.querySelectorAll("[data-art]").forEach(c => paint(c, +c.dataset.art))

  const row = (is, name, says, extra = "") => `<li>${is ? stop(is) : ""}<div><b>${name}</b><small>${says}</small></div>${extra}</li>`
  $("#stops").innerHTML = `<i class="way"></i><i class="gone"></i><i class="now"></i>` + [row("done", "1", "Read"), row("done", "2", "Read", '<span class="tag">+2</span>'), '<li class="break"><div>3 is missing</div></li>', row("done", "4", "Page 39 of 40"), row("ahead", "5", "24 pages"), row("ahead", "6", "31 pages, sending", lamp(true, "three")), row("away", "7", "Arriving, 9 of 28"), row("away", "8", "Not on this phone")].join("")
  $("#kinds").innerHTML = [["Comic", 12, 40, "Page 12 of 40"], ["Novel", 62, 100, "62%, 9 minutes left"], ["Audiobook", 760, 2890, "12:40 of 48:10"], ["Film", 54, 108, "54 minutes left"]].map(([kind, part, whole, says]) => `<li><b>${kind}</b>${route(part, whole)}<small>${says}</small></li>`).join("")
  $("#ended").innerHTML = `<div class="route" aria-hidden="true">${stop("done")}${flex("sailed", 0)}${stop("here")}${flex("ahead", 1)}${stop("next")}${flex("ahead", 1)}${stop("next")}</div>`

  // Two pages at a time. A page that isn't here yet is an empty place with its number on it.
  let page = 14
  const dial = () => { $("#dial").innerHTML = route(page - 1, 39); $("#where").textContent = `Page ${page} of 40`; $("#jump").value = page }
  const open = () => { paint($("#left"), page); paint($("#right"), page + 1); dial() }
  $("#flags").innerHTML = [6, 23, 31].map(p => `<i style="left:calc(10px + (100% - 20px)*${(p - 1) / 39})"></i>`).join("")
  $("#jump").oninput = e => { page = +e.target.value; $("#wait").hidden = true; open() }
  async function turn() {
    const next = page + 2 > 39 ? 2 : page + 2, [front, back] = $("#leaf").children
    if (still()) { page = next; return open() }
    paint(front, page + 1); paint(back, next); $("#leaf").classList.add("turning"); paint($("#right"), next + 1); $("#wait").textContent = next + 1; $("#wait").hidden = false
    await wait(1000); page = next; paint($("#left"), page); dial(); $("#leaf").classList.remove("turning"); await wait(700); $("#wait").hidden = true
  }

  const still = () => $("#still").checked, busy = () => still() || document.hidden
  const ring = id => { if (busy()) return; const i = document.createElement("i"); i.onanimationend = () => i.remove(); $(id).append(i) }
  const says = (id, words, alarm = false) => { const s = $(id).parentElement.querySelector("small"); s.textContent = words; s.classList.toggle("alarm", alarm) }
  const fill = n => { $("#tide").style.setProperty("--in", `${n / 40 * 100}%`); $("#tide").classList.toggle("full", n === 40); says("#tide", n === 40 ? "10 chapters" : `${n} of 40 pages`) }
  async function tide() { for (const n of [0, 4, 9, 13, 19, 24, 30, 35, 40]) { fill(n); await wait(1100) } await wait(2600) }
  async function mend() { $("#torn").classList.remove("whole"); says("#torn", "2 pages damaged", true); await wait(3400); says("#torn", "Mending from another copy"); await wait(1500); $("#torn").classList.add("whole"); says("#torn", "Mended"); await wait(3400) }
  function sail(at) { const y = [202, 262][at], [, , , four, five] = $("#stops").querySelectorAll("li"); $(".now").style.transform = `translateY(${y}px)`; $(".gone").style.height = `${y - 22}px`; four.querySelector("small").textContent = at ? "Read" : "Page 39 of 40"; five.querySelector("small").textContent = at ? "Page 1 of 24" : "24 pages"
    const way = $("#ended").querySelectorAll(".sailed,.ahead"); way[0].style.flexGrow = at; way[1].style.flexGrow = 1 - at }
  async function sailing() { sail(0); await wait(2600); sail(1); await wait(4200) }
  const forever = async act => { for (;;) { if (busy()) await wait(400); else await act() } }
  const rest = () => { root.classList.toggle("still", still()); if (still()) { fill(24); sail(0) } }

  $("#still").checked = asked.matches; $("#still").onchange = rest; $("#grey").onchange = e => root.classList.toggle("grey", e.target.checked)
  open(); fill(0); sail(0); rest()
  forever(tide); forever(mend); forever(sailing); forever(async () => { await wait(3200); await turn() })
  forever(async () => { ring("#one"); await wait(700); ring("#one"); await wait(1900) }); forever(async () => { await wait(900); ring("#two"); await wait(1500) }); forever(async () => { ring("#three"); await wait(2300) })
})()
