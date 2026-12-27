// Synthetic local exercise only. No listener, request log, database or backup.
// Give each caller just the closure it needs. Only the fixture owner holds all four.
import { isDeepStrictEqual } from "node:util"
import { validateBatch, validateFeedback } from "./schema.mjs"

const day = 86400000
const minimum = 5
const limit = 256
const failure = status => ({ status })

function parse(body, max, validate) {
  if (typeof body !== "string" || body.length > max || Buffer.byteLength(body) > max) return
  try { return validate(JSON.parse(body)) } catch { return }
}

export function localReceiver({ now = Date.now } = {}) {
  const metrics = new Map(), inbox = new Map()
  let stopped = false
  let latest = now()
  function expire() {
    latest = Math.max(latest, now())
    for (const store of [metrics, inbox]) {
      for (const [id, entry] of store) if (latest >= entry.until) store.delete(id)
    }
  }
  const timer = setInterval(expire, 60000)
  timer.unref()

  function receive(store, validate, max, days) {
    return body => {
      if (stopped) return failure("closed")
      const report = parse(body, max, validate)
      if (!report) return failure("invalid")
      expire()
      const { id } = report
      const prior = store.get(id)
      if (prior) return isDeepStrictEqual(prior.report, report)
        ? { id, status: "duplicate" } : failure("conflict")
      if (store.size >= limit) return failure("full")
      store.set(id, { report, until: latest + days * day })
      return { id, status: "accepted" }
    }
  }

  function summary() {
    expire()
    const groups = new Map()
    for (const { report } of metrics.values()) {
      const { build, platform, counts } = report
      const seen = new Set()
      for (const { action, outcome, count } of counts) {
        const key = [platform, action, build].join("/")
        if (!groups.has(key)) groups.set(key, {
          build, platform, action, reports: 0, attempts: 0, outcomes: {}, support: {}
        })
        const g = groups.get(key)
        if (!seen.has(key)) g.reports++
        seen.add(key)
        g.attempts += count
        g.outcomes[outcome] = (g.outcomes[outcome] ?? 0) + count
        g.support[outcome] = (g.support[outcome] ?? 0) + 1
      }
    }
    // Suppress the entire row if subtraction from the total would reveal a rare cell.
    const rows = []
    for (const { support, ...row } of groups.values()) {
      if (Object.values(support).some(n => n < minimum)) continue
      const issues = row.attempts - (row.outcomes.ok ?? 0)
      rows.push({ ...row, issues, issueRate: issues / row.attempts })
    }
    rows.sort((a,b) => a.platform.localeCompare(b.platform) || a.action.localeCompare(b.action)
      || a.build.localeCompare(b.build, "en", { numeric: true }))
    return rows.map((row, i) => {
      const prev = rows[i - 1]
      if (!prev || prev.platform !== row.platform || prev.action !== row.action) return row
      return { ...row, comparedWith: prev.build, rateChange: row.issueRate - prev.issueRate }
    })
  }

  return {
    submit: Object.freeze({
      counts: receive(metrics, validateBatch, 4096, 7),
      feedback: receive(inbox, validateFeedback, 16384, 14)
    }),
    summary,
    review() {
      expire()
      return Array.from(inbox.values(), entry => structuredClone(entry.report))
    },
    manage: Object.freeze({
      deleteCounts: id => metrics.delete(id),
      deleteFeedback: id => inbox.delete(id),
      close() {
        stopped = true
        clearInterval(timer)
        metrics.clear()
        inbox.clear()
      }
    })
  }
}
