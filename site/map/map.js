// Lines between the boxes, and one card open at a time. On a phone the card opens under its button.
const small = matchMedia("(max-width:820px)")
for (const map of document.querySelectorAll(".map")) {
  const flow = map.querySelector(".flow"), svg = flow.querySelector("svg"), hub = flow.querySelector(".hub"), side = flow.querySelector(".side"), keys = [...flow.querySelectorAll("button")], card = b => document.getElementById(b.getAttribute("aria-controls"))
  const draw = () => {
    const o = flow.getBoundingClientRect(), box = e => { const r = e.getBoundingClientRect(); return { l: r.left - o.left, r: r.right - o.left, y: r.top - o.top + r.height / 2 } }, h = box(hub), line = (x, y, X, Y, name) => `<path class="${name}" d="M${x} ${y}C${(x + X) / 2} ${y} ${(x + X) / 2} ${Y} ${X} ${Y}"/>`, later = e => e.classList.contains("later") ? "later" : ""
    const open = keys.find(b => b.getAttribute("aria-expanded") === "true"), lines = [...flow.querySelectorAll(".start .box")].map(e => { const b = box(e); return line(b.r, b.y, h.l, h.y, later(e)) })
    keys.toSorted((a, b) => (a === open) - (b === open)).forEach(e => { const b = box(e); lines.push(line(h.r, h.y, b.l, b.y, `${later(e)} ${e === open ? "now" : ""}`)) })
    if (open && innerWidth > 1180) { const b = box(open), c = box(card(open)); lines.push(line(b.r, b.y, c.l, c.y, "now")) }
    svg.innerHTML = lines.join("")
  }
  const show = b => { for (const k of keys) { const on = k === b; k.setAttribute("aria-expanded", on); card(k).hidden = !on; (small.matches ? k.parentElement : side).append(card(k)) } draw() }
  keys.forEach(k => k.onclick = () => show(small.matches && k.getAttribute("aria-expanded") === "true" ? null : k)); show(small.matches ? null : keys[0])
  small.addEventListener("change", () => show(small.matches ? null : keys[0])); new ResizeObserver(draw).observe(flow)
}
