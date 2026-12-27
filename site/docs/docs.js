// Copy buttons, search, the contents list and the live demo. No libraries.
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)]
for (const b of $$(".copy")) b.onclick = async () => { try { await navigator.clipboard.writeText($("pre", b.closest(".code")).textContent); b.textContent = "Copied" } catch { b.textContent = "Select and copy" } setTimeout(() => b.textContent = "Copy", 1600) }

const nav = $$(".route a"), parts = nav.map(a => $(a.getAttribute("href")))
let waiting = 0; const mark = () => { waiting = 0; let at = 0; parts.forEach((p, i) => { if (p.getBoundingClientRect().top < 160) at = i }); if (scrollY + innerHeight >= document.documentElement.scrollHeight - 2) at = parts.length - 1; nav.forEach((a, i) => { a.classList.toggle("here", i === at); i === at ? a.setAttribute("aria-current", "location") : a.removeAttribute("aria-current") }) }
addEventListener("scroll", () => { waiting ||= requestAnimationFrame(mark) }, { passive: true }); mark()
const menu = $("#menu"), small = matchMedia("(max-width:900px)"), fold = () => { menu.open = !small.matches }; fold(); small.addEventListener("change", fold); nav.forEach(a => a.addEventListener("click", () => { if (small.matches) menu.open = false }))

// Search looks through every heading and every word on the page, headings first.
const box = $("#find"), found = $("#found"), pages = parts.map(p => ({ id: p.id, name: $("h2", p).textContent, words: p.textContent.replace(/\s+/g, " ") }))
function look() {
  const q = box.value.trim().toLowerCase(); if (!q) { found.hidden = true; return }
  const hits = pages.map(p => ({ ...p, at: p.words.toLowerCase().indexOf(q), head: p.name.toLowerCase().includes(q) })).filter(p => p.at >= 0).sort((a, b) => b.head - a.head).slice(0, 8)
  found.replaceChildren(...hits.map(p => { const li = document.createElement("li"), a = document.createElement("a"), s = document.createElement("small"); a.href = "#" + p.id; a.textContent = p.name; if (!p.head) { s.textContent = "…" + p.words.slice(Math.max(0, p.at - 30), p.at + 60) + "…"; a.append(s) } li.append(a); return li }))
  if (!hits.length) { const li = document.createElement("li"); li.textContent = `Nothing about “${box.value.trim()}”`; found.append(li) } found.hidden = false
}
const shut = () => { found.hidden = true }
box.oninput = look; box.onfocus = look; found.onclick = e => { if (e.target.closest("a")) { shut(); box.value = "" } }
addEventListener("click", e => { if (!e.target.closest(".search")) shut() })
addEventListener("keydown", e => {
  const origin = e.composedPath?.()[0] ?? e.target
  if (e.key === "/" && !origin.isContentEditable && !/^(input|textarea|select)$/i.test(origin.tagName) && !e.metaKey && !e.ctrlKey) { e.preventDefault(); box.focus() }
  if (e.key === "Escape" && e.target.closest?.(".search")) { box.value = ""; shut(); box.blur() }
  if (/^Arrow(Up|Down)$/.test(e.key) && e.target.closest?.(".search") && !found.hidden) { e.preventDefault(); const l = [box, ...$$("a", found)], i = l.indexOf(document.activeElement); l[(i + (e.key === "ArrowDown" ? 1 : -1) + l.length) % l.length].focus() }
  if (e.key === "Enter" && e.target === box && !found.hidden && box.value.trim()) $("a", found)?.click()
})
