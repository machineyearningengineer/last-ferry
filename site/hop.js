// The logo hops now and then. It crouches, jumps, lands before its cargo does, and only just catches the yellow piece.
// All in the logo's own units, where the ferry is 64 wide. Each step is [when, across, up or down, turn, wide, tall].
const HOP = {
  hull: [[0, 0, 0, 0, 1, 1], [.1, 0, 0, 0, 1.1, .74], [.15, 0, 0, 0, 1.1, .74], [.29, 0, -17, -2, .95, 1.08], [.41, 0, 0, 0, 1, 1], [.45, 0, 0, 0, 1.12, .72], [.51, 0, 0, 0, 1, 1.04], [.6, 6, 0, 3, 1, 1], [.66, 8, 2, 9, 1.05, .9], [.76, 3, 0, -4, 1, 1], [.86, -1, 0, 2, 1, 1], [1, 0, 0, 0, 1, 1]],
  crate: [[0, 0, 0, 0, 1, 1], [.1, 0, 5, 0, 1.03, .95], [.15, 0, 5, 0, 1.03, .95], [.29, 0, -18, -3, 1, 1], [.37, -1, -21, -6, 1, 1], [.48, 0, 5, 0, 1.06, .9], [.54, 0, -2, 1, 1, 1], [.6, 5, 0, 3, 1, 1], [.66, 7, 1, 7, 1, 1], [.76, 3, 0, -4, 1, 1], [.86, -1, 0, 2, 1, 1], [1, 0, 0, 0, 1, 1]],
  lamp: [[0, 0, 0, 0, 1, 1], [.1, 0, 5, 0, 1.03, .95], [.15, 0, 5, 0, 1.03, .95], [.29, 1, -20, 6, 1, 1], [.4, 5, -29, 17, 1, 1], [.5, 10, -19, 28, 1, 1], [.6, 14, -4, 33, 1, 1], [.66, 14, 3, 24, 1.05, .9], [.76, 5, -3, -7, 1, 1], [.86, -1, 0, 3, 1, 1], [1, 0, 0, 0, 1, 1]]
}
const FEET = { hull: "32px 58px", crate: "21px 34px", lamp: "46px 34px" }, calm = matchMedia("(prefers-reduced-motion:reduce)")
/** Play the hop once on a logo whose parts have the classes hull, crate and lamp. */
function hop(logo) {
  if (calm.matches || logo.hopping) return; logo.hopping = true
  const all = Object.entries(HOP).map(([part, steps]) => { const e = logo.querySelector("." + part); e.style.transformBox = "view-box"; e.style.transformOrigin = FEET[part]
    return e.animate(steps.map(([offset, x, y, turn, w, h]) => ({ offset, transform: `translate(${x}px,${y}px) rotate(${turn}deg) scale(${w},${h})`, easing: offset === .15 ? "cubic-bezier(0.2, 0.7, 0.1, 1)" : offset === .29 && part === "hull" ? "cubic-bezier(0.5, 0, 0.9, 0.55)" : "cubic-bezier(0.45, 0, 0.1, 1)" })), { duration: 1700 }).finished })
  return Promise.allSettled(all).then(() => { logo.hopping = false })
}
// On the page: as the ferry comes in on a first visit, then every half a minute or so. Pointing at it works too. Pausing the sea pauses this.
for (const link of document.querySelectorAll(".brand")) {
  const logo = link.querySelector("svg"), quiet = () => document.hidden || document.querySelector("#hold")?.dataset.on === "false"
  link.addEventListener("pointerenter", () => hop(logo)); let next = wait => setTimeout(() => { if (!quiet()) hop(logo); next(25000 + Math.random() * 20000) }, wait); next(document.documentElement.dataset.first ? 5200 : 20000 + Math.random() * 15000)
}
