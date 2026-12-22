{ const log = [], T = (n, ok) => log.push((ok ? "ok   " : "FAIL ") + n), q = s => document.querySelector(s), say = () => q("#fleetsay").textContent, step = q("#step")
q("#again").click(); T("starts empty", say().startsWith("Nobody")); for (let i = 0; i < 13; i++) step.click(); q("#pubon").click(); for (let i = 0; i < 60 && !step.disabled; i++) step.click()
T("website goes off after every page is out, everyone finishes", say().startsWith("Everyone")); q("#pubon").click()
q("[name=mode][value=whole]").click(); for (let i = 0; i < 300 && !step.disabled; i++) step.click(); T("whole copies take 60 turns", say().includes("after 60 turns"))
q("[name=lang][value=ja]").click(); T("Japanese over the same art", q("#says .caption").textContent === "最後の航海")
T("buttons are at least 44px tall", [...document.querySelectorAll("main button")].every(b => b.offsetHeight >= 44)); T("nothing runs off the side", document.documentElement.scrollWidth <= innerWidth); T("links on the page go somewhere", [...document.querySelectorAll('a[href^="#"]')].every(a => q(a.getAttribute("href"))))
console.log(`${log.filter(l => l.startsWith("ok")).length} of ${log.length} ok at ${innerWidth}`, log.filter(l => !l.startsWith("ok")).join(" | ")) }
