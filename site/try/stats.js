// One instance per temporary shelf. Only aggregate counts survive leaving the reader.
class ReadingStats {
  constructor() {
    this.books = new Map()
    this.downloads = new Map()
    this.enabled = false
    this.events = new AbortController()
    const listen = (target, name, fn) => target.addEventListener(name, fn, { signal: this.events.signal, passive: true })
    const stop = () => { this.tick(); this.end() }
    const wake = () => { if (this.book && this.enabled && this.visible()) this.touch() }
    listen(window, "blur", stop)
    listen(window, "focus", wake)
    listen(document, "visibilitychange", () => document.hidden ? stop() : wake())
    listen(document, "freeze", stop)
    listen(document, "resume", wake)
    for (const event of ["pointerdown", "keydown", "wheel"]) listen(window, event, wake)
  }

  visible() { return !document.hidden && document.hasFocus() }

  end() {
    clearInterval(this.timer)
    this.timer = null
    this.newSession = true
  }

  touch() {
    if (this.timer != null) this.tick()
    this.active = performance.now()
    if (this.timer == null) {
      this.last = this.active
      this.newSession = true
      this.timer = setInterval(() => this.tick(), 5000)
    }
  }

  reading(book, spread = false) {
    if (this.disposed) return
    this.tick()
    if (!this.enabled || !book) {
      this.end()
      this.book = null
      return
    }
    if (this.book?.id !== book.id) this.end()
    const shown = spread && book.index + 1 < book.pages.length ? 2 : 1
    if (this.book?.id !== book.id || this.book.index !== book.index || this.book.shown !== shown) this.newPage = true
    // Keep no images, text, page history or input data.
    this.book = { id: book.id, title: book.title, index: book.index, count: book.pages.length, shown }
    if (this.visible()) this.touch()
  }

  tick() {
    if (this.timer == null) return
    const now = performance.now()
    const dt = Math.min(now, this.active + 600000) - this.last
    const gap = now - this.last
    this.last = now
    // Ignore delayed ticks after sleep or a frozen tab. Wall time only assigns calendar buckets.
    if (gap > 15000 || dt < 0 || !this.visible()) { this.end(); return }
    if (dt > 0) {
      const b = this.book
      if (!this.books.has(b.id)) this.books.set(b.id, { title: b.title, hours: new Map() })
      const row = this.books.get(b.id)
      row.remaining = Math.max(0, b.count - b.index - b.shown)
      const { hours } = row
      const until = Date.now()
      for (let at = until - dt; at < until;) {
        const local = new Date(at)
        const end = Math.min(until, Math.floor(at / 60000) * 60000 + 60000)
        const key = [local.getFullYear(), local.getMonth() + 1, local.getDate(), local.getHours()].join("/")
        if (!hours.has(key)) hours.set(key, { ms: 0, sessions: 0, views: 0, finishes: 0 })
        const h = hours.get(key)
        h.ms += end - at
        if (this.newSession) h.sessions++
        if (this.newPage) { h.views += b.shown; if (b.index + b.shown === b.count) h.finishes++ }
        this.newSession = this.newPage = false
        at = end
      }
    }
    if (now >= this.active + 600000) this.end()
  }

  forget(id) {
    if (this.book?.id === id) this.reading(null)
    this.books.delete(id)
  }

  report(period, id) {
    const date = new Date(Date.now())
    const total = { ms: 0, sessions: 0, views: 0, finishes: 0, titles: [], hours: Array(24).fill(0) }
    for (const [key, book] of this.books) {
      if (id !== undefined && key !== id) continue
      let ms = 0
      for (const [stamp, counts] of book.hours) {
        const [year, month, , hour] = stamp.split("/").map(Number)
        if (period !== "All time" && year !== date.getFullYear()) continue
        if (period === "This month" && month !== date.getMonth() + 1) continue
        for (const k of ["ms", "sessions", "views", "finishes"]) total[k] += counts[k]
        total.hours[hour] += counts.ms
        ms += counts.ms
      }
      if (ms) total.titles.push({ id: key, title: book.title, ms })
    }
    total.titles.sort((a, b) => b.ms - a.ms)
    return total
  }

  estimate(id) {
    const history = this.report("All time", id)
    const left = this.books.get(id)?.remaining
    if (!left || history.views < 5 || history.ms < 60000) return null
    return this.duration(history.ms / history.views * left)
  }

  duration(ms) {
    if (ms < 60000) return ms ? "Under 1 min" : "0 min"
    const minutes = Math.floor(ms / 60000)
    return minutes < 60 ? minutes + " min" : Math.floor(minutes / 60) + " h " + minutes % 60 + " min"
  }

  // The poster only receives these fields. Never pass it a book or a file.
  summary(report, includeTitles) {
    const bars = ["Night", "Morning", "Afternoon", "Evening"].map((name, i) => {
      const ms = report.hours.slice(i * 6, i * 6 + 6).reduce((a, b) => a + b, 0)
      return { name, percent: Math.round(ms * 100 / report.ms) || 0 }
    })
    const minutes = Math.round(report.ms / 300000) * 5
    return {
      time: minutes ? "About " + minutes + " min" : "Under 5 min",
      count: report.titles.length, views: report.views, sessions: report.sessions, finishes: report.finishes, bars,
      titles: includeTitles ? report.titles.map(t => t.title) : []
    }
  }

  counts(s) {
    const count = (n, noun) => n + " " + noun + (n === 1 ? "" : "s")
    return [count(s.count, "title"), count(s.views, "page view"),
      count(s.sessions, "session") + " started", count(s.finishes, "last page") + " reached"]
  }

  description(s) {
    return ["Last Ferry · My reading review", "Temporary shelf · estimated reading time", s.time,
      this.counts(s).join(" · "),
      ...s.bars.map(b => b.name + " " + b.percent + "%"), ...s.titles].join("\n")
  }

  poster(canvas, s) {
    canvas.width = 800
    canvas.height = 1000
    const ctx = canvas.getContext("2d")
    const ink = "#0e1b1e", amber = "#ffc845", paper = "#eef2f2"
    const box = (x, y, w, h, fill) => { ctx.fillStyle = fill; ctx.fillRect(x, y, w, h) }
    const text = (str, x, y, size, color = paper, max = 700) => {
      ctx.font = '700 ' + size + 'px "Ferry Words", system-ui, sans-serif'
      ctx.fillStyle = color
      ctx.fillText(str, x, y, max)
    }
    box(0, 0, 800, 1000, ink)
    text("Last Ferry", 48, 78, 38, amber)
    for (let x = 270; x < 740; x += 26) box(x, 62, 14, 3, amber)
    text(s.time, 44, 201, 90)
    text("Estimated reading time on my temporary shelf", 48, 247, 27)
    for (let i = 0; i < 4; i++) {
      const x = 48 + i * 182
      box(x, 300, 158, 212, i % 2 ? paper : amber)
      ctx.save()
      ctx.beginPath()
      ctx.rect(x, 300, 158, 212)
      ctx.clip()
      ctx.strokeStyle = ink
      ctx.lineWidth = 5
      for (let j = 0; j < 18; j++) {
        ctx.beginPath()
        ctx.arc(x + (i % 2 ? 158 : 0), i < 2 ? 300 : 512, 12 + j * 15, 0, Math.PI * 2)
        ctx.stroke()
      }
      ctx.restore()
    }
    const counts = this.counts(s)
    text(counts.slice(0, 2).join("   ·   "), 48, 578, 34)
    text(counts.slice(2).join("   ·   "), 48, 625, 27)
    s.bars.forEach(({ name, percent }, i) => {
      const x = 48 + i * 182
      box(x, 805 - percent * 1.4, 158, Math.max(2, percent * 1.4), amber)
      text(name + " " + percent + "%", x, 843, 22, paper, 158)
    })
    const names = s.titles.join("   ·   ")
    if (names) {
      const letters = Array.from(names)
      text(letters.length > 43 ? letters.slice(0, 42).join("") + "…" : names, 48, 930, 30, amber)
    } else text("My reading review", 48, 930, 32, amber)
  }

  save(blob, extension) {
    if (!blob || this.disposed) return
    const a = document.createElement("a")
    a.download = "ferry-review." + extension
    a.href = URL.createObjectURL(blob)
    this.downloads.set(a.href, setTimeout(() => { URL.revokeObjectURL(a.href); this.downloads.delete(a.href) }, 10000))
    a.click()
  }

  panel(container) {
    let period = "This month", selected
    const make = (parent, tag, text, css) => {
      const e = document.createElement(tag)
      if (css) e.className = css
      if (text != null) e.textContent = text
      parent.append(e)
      return e
    }
    const button = (parent, text, fn, css) => {
      const e = make(parent, "button", text, css)
      e.type = "button"
      e.onclick = fn
      return e
    }
    const show = (focus = "") => {
      container.replaceChildren()
      const root = make(container, "div", "", "stats")
      const heading = make(root, "h2", "Reading time")
      heading.tabIndex = -1
      const toggle = button(root, this.enabled ? "Pause for private reading" : this.books.size ? "Resume reading time" : "Count reading time", () => {
        this.enabled = !this.enabled
        show("toggle")
      }, this.enabled ? "" : "primary")
      make(root, "p", this.enabled ? "Counting only while this reader is in front. Ten minutes without activity pauses counting." :
        "Off. Your place and bookmarks still work. Turn on the timer to count reading in this tab.")
      make(root, "p", "Resetting or reloading clears this history. Downloads you save stay on your device.", "muted")
      if (focus === "toggle") toggle.focus()
      if (focus === "heading") heading.focus()
      if (!this.books.size) {
        make(root, "p", this.enabled ? "Open a chapter, then come back here to see your time." : "No reading time recorded.")
        return
      }
      const filters = make(root, "div", "", "stats-actions")
      const select = (label, options, value, onChange) => {
        const element = make(make(filters, "label", label + " "), "select")
        element.setAttribute("aria-label", label)
        options.forEach(({ title, id }, i) => {
          const opt = make(element, "option", title)
          opt.value = String(i)
          opt.selected = id === value
        })
        element.onchange = () => { onChange(options[element.selectedIndex].id); show(label) }
        if (focus === label) element.focus()
      }
      select("Period", ["This month","This year","All time"].map(id => ({ title: id, id })), period, id => { period = id })
      select("Title", [{ title:"All titles" }, ...Array.from(this.books, ([id, b]) => ({ id, title:b.title }))], selected, id => { selected = id })
      const r = this.report(period, selected)
      if (!r.ms) make(root, "p", "No time recorded for this selection.")
      else {
        make(root, "div", this.duration(r.ms), "stats-total")
        make(root, "p", "Estimated from this tab only. Reloads and pauses leave gaps. Repeated pages count again.", "muted")
        make(root, "p", this.counts({...r, count:r.titles.length}).slice(1).join(" · "))
        const estimate = selected !== undefined && this.estimate(selected)
        if (estimate) make(root, "p", "Roughly " + estimate.toLowerCase() + " left after this page. Based on all page views for this title in this tab. Repeated pages and pauses can skew the estimate.", "muted")
        make(root, "h3", "When you read")
        const chart = make(root, "canvas", "", "chart")
        chart.width = 960
        chart.height = 194
        chart.setAttribute("aria-hidden", "true")
        const ctx = chart.getContext("2d")
        ctx.fillStyle = "#0e1b1e"
        ctx.fillRect(0, 0, 960, 194)
        const peak = Math.max(...r.hours)
        r.hours.forEach((ms, i) => {
          ctx.fillStyle = "#ffc845"
          if (ms) ctx.fillRect(16 + i * 39, 138 - ms / peak * 118, 30, ms / peak * 118)
          if (!(i % 3)) { ctx.font = '24px "Ferry Words", sans-serif'; ctx.fillText(String(i).padStart(2,"0") + ":00", 16 + i * 39, 173) }
        })
        const detail = make(root, "details")
        make(detail, "summary", "Time by hour")
        r.hours.forEach((ms, hour) => { if (ms) make(detail, "p", String(hour).padStart(2,"0") + ":00 · " + this.duration(ms)) })
        make(root, "h3", "Time by title")
        for (const t of r.titles) make(root, "p", t.title + " · " + this.duration(t.ms), "stats-book").dir = "auto"
        make(root, "h3", "My reading review")
        const label = make(root, "label")
        const include = make(label, "input")
        include.type = "checkbox"
        label.append(" Include selected titles in both downloads")
        make(root, "p", "The private version uses patterned covers and rounded totals. The text download lists every included title.", "muted")
        const poster = make(root, "canvas", "", "poster")
        poster.setAttribute("role", "img")
        let summary
        const preview = () => {
          summary = this.summary(r, include.checked)
          this.poster(poster, summary)
          poster.setAttribute("aria-label", this.description(summary))
        }
        include.onchange = preview
        preview()
        const actions = make(root, "div", "", "stats-actions")
        button(actions, "Save PNG", () => poster.toBlob(blob => this.save(blob, "png")), "primary")
        button(actions, "Save text", () => this.save(new Blob([this.description(summary)], { type:"text/plain;charset=utf-8" }), "txt"))
      }
      const controls = make(root, "div", "", "stats-actions")
      const remove = (title, action) => {
        const b = button(controls, title, () => {
          if (b.dataset.confirm) { action(); show("heading"); return }
          b.dataset.confirm = "yes"
          b.textContent = "Confirm " + title.toLowerCase()
        })
        b.onblur = () => { delete b.dataset.confirm; b.textContent = title }
      }
      if (selected !== undefined) remove("Clear time for this title", () => { this.forget(selected); selected = undefined })
      remove("Clear all reading time", () => this.books.clear())
    }
    show()
  }

  dispose() {
    this.disposed = true
    this.enabled = false
    this.end()
    this.book = null
    this.events.abort()
    this.books.clear()
    for (const [url, timer] of this.downloads) { clearTimeout(timer); URL.revokeObjectURL(url) }
    this.downloads.clear()
  }
}
