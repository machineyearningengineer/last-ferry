// Only new comments go through these rules. Switching them off never removes a post or prevents a retraction.
const waits = { quiet: "all", normal: "newcomers", lively: "none" }
const fields = new Set(["preset", "comments", "pauseNewcomers", "blocked", "wait"])
const fold = text => text.normalize("NFKC").toLowerCase().trim().replace(/\s+/gu, " ")

/** Start with a preset or validate a complete saved policy. Copy the list so the caller can't change live rules. */
export function rules(settings = {}) {
  if (!settings || typeof settings !== "object" || Array.isArray(settings) ||
      ![null, Object.prototype].includes(Object.getPrototypeOf(settings))) throw Error("Expected community settings")
  for (const field of Object.keys(settings)) if (!fields.has(field)) throw Error("Unknown community setting: " + field)
  const { preset = "normal", comments = true, pauseNewcomers = false, blocked = [], wait = waits[preset] } = settings
  if (typeof preset !== "string" || !Object.hasOwn(waits, preset)) throw Error("Choose quiet, normal or lively")
  if (typeof comments !== "boolean" || typeof pauseNewcomers !== "boolean") throw Error("Use true or false for switches")
  if (!Object.values(waits).includes(wait)) throw Error("Choose all, newcomers or none for review")
  if (!Array.isArray(blocked) || blocked.length > 100) throw Error("List up to 100 blocked words or phrases")
  const terms = new Set()
  for (const term of blocked) {
    if (typeof term !== "string" || /[\p{Cc}\p{Cs}]/u.test(term) || !fold(term) || [...fold(term)].length > 80)
      throw Error("Use 1 to 80 characters in each blocked phrase")
    terms.add(fold(term))
  }
  return Object.freeze({ preset, comments, pauseNewcomers, blocked: Object.freeze([...terms]), wait })
}

/** A blocked phrase is literal, including punctuation. Check name and comment separately and keep the signed words intact. */
export function commentState(policy, message, { newcomer, moderator }) {
  if (!policy.comments) throw Error("Comments are off")
  if (policy.pauseNewcomers && newcomer && !moderator) throw Error("Newcomer comments are paused")
  if (!moderator && (policy.wait === "all" || policy.wait === "newcomers" && newcomer)) return "waiting"
  if (policy.blocked.length) {
    const name = fold(message.name), words = fold(message.say)
    if (policy.blocked.some(term => name.includes(term) || words.includes(term))) return "waiting"
  }
  return "shown"
}
