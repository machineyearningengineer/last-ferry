const links = [...document.querySelectorAll("nav.route a")], secs = links.map(a => document.querySelector(a.getAttribute("href")))
const mark = () => { let i = 0; secs.forEach((s, k) => { if (s.getBoundingClientRect().top < 160) i = k }); links.forEach((a, k) => { a.className = k < i ? "done" : k === i ? "here" : ""; k === i ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current") }) }
addEventListener("scroll", mark, { passive: true }); mark()
const menu = document.querySelector("#menu"), narrow = matchMedia("(max-width:900px)"), fold = () => menu.open = !narrow.matches
narrow.addEventListener("change", fold); fold(); menu.addEventListener("click", e => { if (e.target.closest("a") && narrow.matches) menu.open = false })
