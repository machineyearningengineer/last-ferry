import { test } from "node:test"
import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { outcomes, validateBatch, validateFeedback } from "./schema.mjs"

const envelope = () => ({ id: randomUUID(), build: "1.2.3" })
const row = (action = "open", outcome = "slow", count = 1) => ({ action, outcome, count })
const batch = () => ({ ...envelope(), platform: "web", counts: [row()] })
const feedback = () => ({ ...envelope(), category: "bug", observed: "Blank page", expected: "", reproduction: "", workaround: "" })
const rejects = (validate, value) => assert.throws(() => validate(value), { name: "TypeError", message: "Invalid report" })

test("both report types require a complete, exact record and a fresh-format batch ID", () => {
  for (const [make, validate] of [[batch, validateBatch], [feedback, validateFeedback]]) {
    const report = make()
    assert.equal(validate(report), report)
    assert.deepEqual(validate(JSON.parse(JSON.stringify(report))), report)
    for (const key of Object.keys(report)) {
      const missing = { ...report }
      delete missing[key]
      rejects(validate, missing)
    }
    for (const extra of [null, [], 1, Object.create(report), { ...report, title: "Private" },
      Object.defineProperty({ ...report }, "message", { value: "Extra" }),
      { ...report, [Symbol("extra")]: true },
      { ...report, get build() { throw Error("Must not evaluate getters") } }]) rejects(validate, extra)
    for (const id of [null, [report.id], "id", report.id + "\n", "12345678-ABCD-4234-8888-111111111111",
      "12345678-abcd-1234-8888-111111111111", "12345678-abcd-4234-0888-111111111111"]) {
      rejects(validate, { ...report, id })
    }
    for (const build of ["", "1.0", "1.02.3", "1.2.3-abc", "1.2.3+private", "1.2.3000000000", ["1.2.3"]]) {
      rejects(validate, { ...report, build })
    }
    validate({ ...report, build: "0.0.0" })
  }
})

test("fixed outcome vocabulary accepts every known pair and rejects cross-action pairs", () => {
  const expected = {
    update: ["ok", "failed", "rollback"], restore: ["ok", "failed"],
    import: ["ok", "unsupported", "damaged", "failed"], open: ["ok", "slow", "failed"],
    command: ["ok", "failed"]
  }
  assert.deepEqual(outcomes, expected)
  assert.ok(Object.isFrozen(outcomes))
  const counts = []
  for (const [action, names] of Object.entries(expected)) {
    assert.ok(Object.isFrozen(outcomes[action]))
    for (const outcome of new Set(Object.values(expected).flat())) {
      if (names.includes(outcome)) counts.push(row(action, outcome))
      else rejects(validateBatch, { ...batch(), counts: [row(action, outcome)] })
    }
  }
  for (const platform of ["mac", "ios", "android", "linux", "windows", "web"]) {
    validateBatch({ ...batch(), platform, counts })
  }
  for (const platform of ["iPhone", "other", "", null, ["mac"]]) rejects(validateBatch, { ...batch(), platform })
})

test("counts have one row per outcome and a shared event budget", () => {
  validateBatch({ ...batch(), counts: [row("open", "slow", 999), row("open", "ok")] })
  for (const counts of [[], {}, null, Array(1), Array(17).fill(row()), [row(), row()],
    [row("open", "slow", 999), row("open", "ok", 2)], [row("toString")], [row("__proto__")],
    [row(["open"])], [row("open", "private")], [{ ...row(), title: "Private" }],
    Object.assign([row()], { path: "Private" }), [null], [{ action: "open", outcome: "ok" }]]) {
    rejects(validateBatch, { ...batch(), counts })
  }
  for (const count of [-1, 0, 0.5, 1001, Infinity, NaN, true, "1", null]) {
    rejects(validateBatch, { ...batch(), counts: [{ ...row(), count }] })
  }
})

test("feedback is separate from counters and bounded by Unicode code points", () => {
  for (const category of ["bug", "idea", "accessibility"]) validateFeedback({ ...feedback(), category })
  rejects(validateFeedback, { ...feedback(), category: "other" })
  rejects(validateFeedback, { ...feedback(), counts: [row()] })
  rejects(validateBatch, { ...batch(), observed: "Private" })
  for (const field of ["observed", "expected", "reproduction", "workaround"]) {
    validateFeedback({ ...feedback(), [field]: "🚢".repeat(1000) })
    for (const invalid of ["x".repeat(1001), "🚢".repeat(1001), "\ud800", null, {}, 1]) {
      rejects(validateFeedback, { ...feedback(), [field]: invalid })
    }
  }
  for (const observed of ["", " \t\n"]) rejects(validateFeedback, { ...feedback(), observed })
})
