const demo = document.querySelector("#demo"), out = document.querySelector("#from"), alts = ALTS
let page = 1, carried = false
const q = s => demo.querySelector(s), on = id => document.getElementById(id).checked
function source() {
  // Same order as the plan: your own server, then the publisher, then anyone else who carries it.
  return on("s-home") && carried ? "your home server" : on("s-pub") ? "the publisher’s server" : on("s-mara") ? "Mara’s server" : null
}
function draw() {
  const from = source(), pic = q(".pic")
  pic.querySelector("use").setAttribute("href", "#page" + page); pic.setAttribute("aria-label", alts[page - 1])
  q(".art").hidden = !from; q(".lost").hidden = !!from
  q(".read .dots").innerHTML = [1, 2, 3].map(n => `<i class="${n < page ? "done" : n === page ? "here" : ""}"></i>`).join("")
  q("[data-copies]").textContent = carried ? "4 copies, including yours" : "3 copies, 3 companies"
  q("[data-copydots]").innerHTML = '<i class="done"></i>'.repeat(carried ? 4 : 3)
  out.textContent = from ? `Page ${page} comes from ${from}. Its fingerprint matches the signed list, so it’s the right page.` : "Nobody who holds this chapter can be reached. Turn one back on, or save chapters to the phone first."
}
function go(name) { demo.querySelectorAll("[data-screen]").forEach(s => s.hidden = s.dataset.screen !== name); demo.scrollTop = 0 }
demo.addEventListener("click", e => {
  const b = e.target.closest("button"); if (!b) return
  if ("carry" in b.dataset) carried = true
  if (b.dataset.page) { const n = page + +b.dataset.page; if (n > 3) { page = 1; draw(); go("end"); q('[data-screen="end"] .go').focus({ preventScroll: true }); return } page = Math.max(1, n) }
  if ("tap" in b.dataset) q(".read").classList.toggle("quiet")
  if (b.dataset.go) { go(b.dataset.go); const next = q(`[data-screen="${b.dataset.go}"] button`); next?.focus({ preventScroll: true }) }
  draw()
})
document.querySelectorAll(".switches input").forEach(i => i.addEventListener("change", draw))
draw()
const links = [...document.querySelectorAll("nav.route a")], secs = links.map(a => document.querySelector(a.getAttribute("href")))
const mark = () => { let i = 0; secs.forEach((s, k) => { if (s.getBoundingClientRect().top < 160) i = k }); links.forEach((a, k) => { a.className = k < i ? "done" : k === i ? "here" : ""; k === i ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current") }) }
addEventListener("scroll", mark, { passive: true }); mark()
const menu = document.querySelector("#menu"), narrow = matchMedia("(max-width:900px)"), fold = () => menu.open = !narrow.matches
narrow.addEventListener("change", fold); fold(); menu.addEventListener("click", e => { if (e.target.closest("a") && narrow.matches) menu.open = false })
