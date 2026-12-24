// Copies the install line. The button only shows where copying works.
{
  const box = document.querySelector(".get"), button = box.querySelector("button"), line = box.querySelector("code").textContent
  if (navigator.clipboard) {
    button.hidden = false
    button.onclick = async () => { try { await navigator.clipboard.writeText(line); button.textContent = "Copied" } catch { button.textContent = "Press and hold it" } setTimeout(() => button.textContent = "Copy", 2000) }
  }
}
