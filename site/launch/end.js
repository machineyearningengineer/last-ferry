// The burning library moves only while you can see it. It waits for Play if you've asked your computer for less motion.
{
  const end = document.querySelector("#end"), hold = end.querySelector(".hold-end"); let on = !matchMedia("(prefers-reduced-motion:reduce)").matches, seen = false
  const show = () => { end.classList.toggle("moving", on && seen); hold.dataset.on = on; hold.ariaLabel = hold.title = on ? "Pause the picture" : "Play the picture" }
  hold.hidden = false; hold.onclick = () => { on = !on; show() }; new IntersectionObserver(([e]) => { seen = e.isIntersecting; show() }).observe(end.querySelector("svg")); show()
}
