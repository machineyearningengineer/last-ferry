// The client and the local receiver check the same wire format independently.
// Never echo a rejected field or value into an error or log.
export const outcomes = Object.freeze({
  update: Object.freeze(["ok", "failed", "rollback"]),
  restore: Object.freeze(["ok", "failed"]),
  import: Object.freeze(["ok", "unsupported", "damaged", "failed"]),
  open: Object.freeze(["ok", "slow", "failed"]),
  command: Object.freeze(["ok", "failed"])
})

const platforms = ["mac", "ios", "android", "linux", "windows", "web"]
const textFields = ["expected", "observed", "reproduction", "workaround"]
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
const version = /^(?:0|[1-9][0-9]{0,8})(?:\.(?:0|[1-9][0-9]{0,8})){2}$/

function requireValid(valid) {
  if (!valid) throw new TypeError("Invalid report")
}

function dataField(value, key) {
  const descriptor = Object.getOwnPropertyDescriptor(value, key)
  return descriptor?.enumerable && Object.hasOwn(descriptor, "value")
}

function exact(value, fields) {
  requireValid(value !== null && typeof value === "object" &&
    [null, Object.prototype].includes(Object.getPrototypeOf(value)) &&
    Reflect.ownKeys(value).length === fields.length && fields.every(key => dataField(value, key)))
}

function envelope(value, fields) {
  exact(value, ["id", "build", ...fields])
  requireValid(typeof value.id === "string" && uuid.test(value.id))
  requireValid(typeof value.build === "string" && version.test(value.build))
}

export function validateBatch(batch) {
  envelope(batch, ["platform", "counts"])
  requireValid(platforms.includes(batch.platform))
  const rows = batch.counts
  requireValid(Array.isArray(rows) && Object.getPrototypeOf(rows) === Array.prototype &&
    rows.length > 0 && rows.length <= 16 && Reflect.ownKeys(rows).length === rows.length + 1)
  const seen = new Set()
  let total = 0
  for (let i = 0; i < rows.length; i++) {
    requireValid(dataField(rows, i))
    exact(rows[i], ["action", "outcome", "count"])
    const { action, outcome, count } = rows[i]
    requireValid(typeof action === "string" && Object.hasOwn(outcomes, action) && outcomes[action].includes(outcome))
    const key = action + "/" + outcome
    requireValid(!seen.has(key) && Number.isSafeInteger(count) && count > 0)
    seen.add(key)
    total += count
    requireValid(total <= 1000)
  }
  return batch
}

export function validateFeedback(feedback) {
  envelope(feedback, ["category", ...textFields])
  requireValid(["bug", "idea", "accessibility"].includes(feedback.category))
  for (const field of textFields) {
    const text = feedback[field]
    // Limit Unicode code points. Reject malformed strings before encoding.
    requireValid(typeof text === "string" && text.length <= 2000 && text.isWellFormed() && [...text].length <= 1000)
  }
  requireValid(feedback.observed.trim().length > 0)
  return feedback
}
