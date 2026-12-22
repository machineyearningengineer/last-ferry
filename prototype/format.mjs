// The one description of every signed list. The docs are printed from it, and the tests check that our programs obey it.
// text, count, key, print, web, bytes, any, or [kind] for a list of another shape. A ? means it can be left out.
export const LISTS = {
  latest: { name: "Notice", path: "by/KEY.json", what: "Says which release is newest", fields: {
    kind: ["text", "Always latest"], by: ["key", "The publisher"], number: ["count", "Only goes up. A lower one is ignored"], release: ["print", "Fingerprint of the newest release"] } },
  release: { name: "Release", path: "r/PRINT", what: "The pages of one release, in reading order", fields: {
    kind: ["text", "Always release"], by: ["key", "The publisher"], title: ["text", "What people see"], number: ["count", "Matches the notice"], docks: [["web"], "Other places to look. Only HTTPS addresses are followed"], pages: [["page"], "In reading order"] } },
  page: { name: "Page entry", inside: "release", what: "One picture in a release", fields: {
    print: ["print", "The picture’s SHA-256, and its file name under f/"], type: ["text", "image/avif, image/webp, image/png or image/jpeg"], bytes: ["count", "Exact size. A dock that sends more is cut off"], alt: ["text?", "Description for people who can’t see it"] } },
  library: { name: "Shelf", path: "library.json", what: "A list of works somebody keeps or publishes", fields: {
    kind: ["text", "Always library"], by: ["key", "Whoever owns the shelf"], name: ["text", "What people see"], number: ["count", "Goes up with every change"], items: [["item"], "In the owner’s order. Never sorted by label"] } },
  item: { name: "Shelf entry", inside: "library", what: "One release on a shelf. Only from and release are proof. The rest is for display", fields: {
    from: ["key", "The original publisher, not the shelf’s owner"], release: ["print", "Which release"], title: ["text?", "Shown before the release is fetched"], series: ["text?", "Groups chapters together"], label: ["text?", "“10.5” or “Extra”"], date: ["text?", "For people. Decides nothing"], docks: [["web"], "Other places to look", true] } },
  words: { name: "Words", path: "w/PRINT", what: "One language, laid over somebody else’s art", fields: {
    kind: ["text", "Always words"], by: ["key", "The translator"], release: ["print", "The release it belongs to"], lang: ["text", "A language tag, such as ja or pt-BR"], name: ["text", "Shown as the translator’s name"], pages: ["any", "Page fingerprint to a list of lines. Each has x, y, w, h as percentages, and say"] } },
  claim: { name: "Claim", post: "/claim/PRINT", what: "“I’m carrying this.” Sent to a beacon, and it runs out unless it’s renewed", fields: {
    kind: ["text", "claim, or leave to stop"], by: ["key", "The ferry"], at: ["web", "Where the ferry answers. The beacon calls back to check"], release: ["print", "What it’s carrying"], number: ["count", "Goes up every time, so an old message can’t be played again"] } },
  comment: { name: "Comment", post: "/", what: "One person’s words about a release, for one community", fields: {
    kind: ["text", "Always comment"], by: ["key", "The writer"], to: ["key", "The community. Nobody can replay it somewhere else"], number: ["count", "Goes up every time"], about: ["print", "The release"], name: ["text", "Up to 40 characters. Names aren’t unique, so show part of the key too"], say: ["text", "Plain text, up to 2,000 characters"], page: ["count?", "Which page it’s about"], reply: ["print?", "The comment it answers"], pass: ["text?", "A signed note from a website that knows this person"] } },
  rate: { name: "Answer", post: "/", what: "One person’s view of a story, or a fault in one copy", fields: {
    kind: ["text", "Always rate"], by: ["key", "The member"], to: ["key", "The community"], number: ["count", "Goes up every time"], about: ["text", "story or release"], of: ["text", "The story’s name, or the release’s fingerprint"], answer: ["text", "loved, liked or no. For a release: good, missing, order, blurry or words"] } }
}
const is = {
  text: v => typeof v === "string", count: v => Number.isInteger(v) && v >= 0, key: v => /^[\w-]{43}$/.test(v), print: v => /^[0-9a-f]{64}$/.test(v),
  web: v => { try { return /^https?:$/.test(new URL(v).protocol) } catch { return false } }, any: v => v !== undefined
}
/** Everything wrong with a list. An empty answer means it fits, with no missing and no undocumented fields. */
export function problems(kind, it, where = kind) {
  const { fields } = LISTS[kind], out = Object.keys(it).filter(k => !(k in fields)).map(k => `${where}.${k} isn't in the format`)
  for (const [k, [type, , optional]] of Object.entries(fields)) {
    const v = it[k], at = `${where}.${k}`, list = Array.isArray(type), name = list ? type[0] : type.replace("?", "")
    if (v === undefined) { if (!optional && !(typeof type === "string" && type.endsWith("?"))) out.push(at + " is missing"); continue }
    for (const [i, x] of (list ? Array.isArray(v) ? v : [Symbol()] : [v]).entries()) if (name in is ? typeof x === "symbol" || !is[name](x) : true) name in LISTS && typeof x === "object" ? out.push(...problems(name, x, list ? `${at}[${i}]` : at)) : out.push(`${at} should be ${name}`)
  }
  return out
}

// Every request that works today. A dock needs only the first four, which are plain files. [method, path, who answers, what comes back]
export const REQUESTS = [
  ["GET", "/by/KEY.json", "dock", "The publisher’s notice"], ["GET", "/r/PRINT", "dock, ferry", "One release"], ["GET", "/f/PRINT", "dock, ferry", "One page. Ask for part of it with Range, if the server allows that"], ["GET", "/library.json", "dock", "The shelf, if this dock has one"],
  ["GET", "/have/PRINT", "ferry", "Which pages of a release it has, one bit each, lowest bit first"], ["GET", "/who", "ferry", "The ferry’s own key"],
  ["GET", "/fleet/PRINT", "beacon", "Addresses carrying this release"], ["GET", "/spread/PRINT", "beacon", "How many copies there are, and at which companies"], ["POST", "/claim/PRINT", "beacon", "Accepts a signed claim"], ["POST", "/leave/PRINT", "beacon", "Accepts a signed goodbye"],
  ["GET", "/?follow=KEY,KEY", "news", "A live stream of new releases, as server-sent events"], ["POST", "/", "news", "Accepts a publisher’s signed notice"],
  ["POST", "/", "community", "Accepts a member’s signed message"], ["GET", "/about/PRINT", "community", "Comments, answers and faults for one release. Works from any website"], ["GET", "/wishes", "community", "Every request and its state"], ["GET", "/totals", "community", "Signed counts of wishes, with no names"], ["GET", "/", "community", "A live stream of what changed"]
]
