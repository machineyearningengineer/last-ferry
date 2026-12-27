// Voluntary product counters. No timers between attempts, disk queue or built-in destination.
// A completed attempt contributes exactly one outcome, including successful attempts.
import { outcomes, validateBatch } from "./schema.mjs"

const systemOptOut = () => globalThis.navigator?.doNotTrack === "1" ||
  /^(1|true|yes|on)$/i.test(globalThis.process?.env?.DO_NOT_TRACK ?? "")

export class Diagnostics {
  #enabled = false
  #blocked = false
  #build
  #platform
  #send
  #current
  #pending
  #flight

  constructor({ build, platform, send }) {
    this.#build = build
    this.#platform = platform
    this.#send = send
  }

  get enabled() {
    if (this.#enabled && (this.#blocked || systemOptOut())) this.setEnabled(false)
    return this.#enabled
  }

  setEnabled(value) {
    this.#enabled = value === true && !this.#blocked && !systemOptOut()
    if (!this.#enabled) this.clear()
    return this.#enabled
  }

  setDoNotTrack(value) {
    this.#blocked = value !== false
    if (this.#blocked) this.setEnabled(false)
  }

  clear() {
    this.#current = this.#pending = undefined
    const flight = this.#flight
    this.#flight = undefined
    flight?.abort()
  }

  record(action, outcome) {
    if (!this.enabled || typeof action !== "string" || !Object.hasOwn(outcomes, action) ||
        !outcomes[action].includes(outcome)) return false
    const batch = this.#current ??= { id: crypto.randomUUID(), build: this.#build, platform: this.#platform, counts: [] }
    if (batch.counts.reduce((sum, row) => sum + row.count, 0) >= 1000) return false
    const row = batch.counts.find(r => r.action === action && r.outcome === outcome)
    if (row) row.count++
    else {
      if (batch.counts.length >= 16) return false
      batch.counts.push({ action, outcome, count: 1 })
      // Send in a fixed order so the array never records which action happened first.
      const compare = (a, b) => a < b ? -1 : a > b ? 1 : 0
      batch.counts.sort((a, b) => compare(a.action, b.action) || compare(a.outcome, b.outcome))
    }
    return true
  }

  #expired() {
    return this.#pending && performance.now() - this.#pending.start >= 3600000
  }

  preview() {
    if (!this.enabled) return []
    if (!this.#flight && this.#expired()) this.#pending = undefined
    return [this.#pending?.batch, this.#current].filter(Boolean).map(batch => structuredClone(validateBatch(batch)))
  }

  async flush() {
    if (!this.enabled) return "disabled"
    if (this.#flight) return "busy"
    if (this.#expired()) {
      this.#pending = undefined
      return "expired"
    }
    if (!this.#pending && !this.#current) return "empty"
    if (!this.#send) return "local"
    // Freeze the retry payload. Events arriving during a send go into a new batch.
    if (!this.#pending) {
      this.#pending = { batch: validateBatch(this.#current), start: performance.now(), attempts: 0 }
      this.#current = undefined
    }
    const pending = this.#pending
    pending.attempts++
    const flight = this.#flight = new AbortController()
    const { signal } = flight
    const timer = setTimeout(() => flight.abort(), 10000)
    try {
      const stopped = new Promise(resolve => signal.addEventListener("abort", () => resolve(null), { once: true }))
      const reply = await Promise.race([stopped, this.#send(structuredClone(pending.batch), { signal })])
      if (!this.enabled || flight !== this.#flight) return "cancelled"
      if (!signal.aborted && reply?.id === pending.batch.id && ["accepted", "duplicate"].includes(reply.status)) {
        this.#pending = undefined
        return reply.status
      }
    } catch {
      // Raw transport errors may contain private data. Do not retain them.
    } finally {
      clearTimeout(timer)
      if (flight === this.#flight) this.#flight = undefined
    }
    if (!this.enabled || this.#pending !== pending) return "cancelled"
    if (pending.attempts < 3 && !this.#expired()) return "retry"
    this.#pending = undefined
    return "unconfirmed"
  }
}
