// The wax seal's little card. Rest the mouse on the words to open it. A tap just follows the link.
{
  const link = document.querySelector(".peek"), card = document.querySelector("#seal-card"); let wait, scrolled = 0
  const open = () => card.matches(":popover-open"), hide = () => { clearTimeout(wait); if (open()) card.hidePopover() }, leave = () => { clearTimeout(wait); wait = setTimeout(hide, 300) }
  const show = () => { clearTimeout(wait); if (open()) return; card.showPopover(); const a = link.getBoundingClientRect(), b = card.getBoundingClientRect(); card.style.left = Math.min(Math.max(12, a.left), innerWidth - b.width - 12) + "px"; card.style.top = (a.bottom + 10 + b.height <= innerHeight ? a.bottom + 10 : Math.max(8, a.top - b.height - 10)) + "px" }
  if (card.showPopover) { link.addEventListener("pointermove", e => { if (e.pointerType !== "mouse" || performance.now() - scrolled < 150) return; clearTimeout(wait); if (!open()) wait = setTimeout(show, 150) }); link.addEventListener("pointerleave", leave); link.addEventListener("focus", () => { if (link.matches(":focus-visible")) show() }); link.addEventListener("blur", leave)
    card.addEventListener("pointerenter", () => clearTimeout(wait)); card.addEventListener("pointerleave", leave); addEventListener("scroll", () => { scrolled = performance.now(); hide() }, { passive: true }); addEventListener("keydown", e => { if (e.key === "Escape") hide() }) }
  new IntersectionObserver(([e], me) => { if (e.isIntersecting) { link.classList.add("drawn"); me.disconnect() } }, { rootMargin: "0px 0px -15% 0px" }).observe(link)
}
