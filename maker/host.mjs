// Kept self-contained so the offline reader can embed the exact same contract.
export function createPresetHost(schema) {
  const fields = Object.keys(schema.properties.settings.properties)
  function fail(code, field, message) {
    throw Object.assign(new Error(message), {code, field})
  }
  function parse(raw) {
    if (typeof raw !== "string" || raw.length > 65536 || new TextEncoder().encode(raw).length > 65536)
      fail("size", "$", "Choose a JSON file up to 64 KiB.")
    let doc
    try { doc = JSON.parse(raw) }
    catch { fail("json", "$", "Check that the file contains valid JSON.") }

    // JSON.parse checks grammar but silently keeps the last occurrence of a key.
    // Decode each quoted key before comparing, including Unicode escapes.
    const stack = []
    for (const [token] of raw.matchAll(/"(?:[^"\\]|\\.)*"\s*:?|[{}\[\]]/g)) {
      if (token === "{" || token === "[") stack.push(new Set())
      else if (token === "}" || token === "]") stack.pop()
      else if (token.endsWith(":")) {
        const name = JSON.parse(token.slice(0,-1)), keys = stack.at(-1)
        if (keys.has(name)) fail("duplicate", "$", "Remove repeated field names.")
        keys.add(name)
      }
      if (stack.length > 4) fail("depth", "$", "Use a flat preset with one settings object.")
    }
    return doc
  }
  function check(rule, value, path) {
    if (Object.hasOwn(rule, "const")) {
      if (value !== rule.const) fail("version", path, "Use " + rule.const + " for " + path + ".")
    } else if (rule.enum) {
      if (!rule.enum.includes(value)) fail("choice", path, "Choose " + rule.enum.join(" or ") + " for " + path + ".")
    } else if (rule.type === "object") {
      if (!value || typeof value !== "object" || Array.isArray(value)) fail("object", path, "Use an object for " + path + ".")
      if (Object.keys(value).length < rule.minProperties) fail("empty", path, "Choose at least one setting.")
      for (const key of rule.required ?? []) {
        if (!Object.hasOwn(value,key)) fail("missing", path+"."+key, "Include " + key + ".")
      }
      for (const [key, item] of Object.entries(value)) {
        if (!Object.hasOwn(rule.properties,key)) fail("unknown", path, "Remove extra fields from " + path + ".")
        check(rule.properties[key],item,path+"."+key)
      }
    } else if (rule.type === "array") {
      if (!Array.isArray(value)) fail("list", path, "Use a list for " + path + ".")
      if (rule.maxItems === 0 && value.length) fail("authority",path,"Presets cannot request access. Leave requires empty.")
      if (value.length > rule.maxItems || new Set(value).size !== value.length)
        fail("list", path, "List up to eight different optional features.")
      value.forEach((item,i)=>check(rule.items,item,path+"["+i+"]"))
    } else if (rule.type !== "string" || typeof value !== "string" ||
        [...value].length > rule.maxLength || !new RegExp(rule.pattern).test(value)) {
      fail("format", path, "Check " + path + " against the example preset.")
    }
  }
  function validate(raw) {
    const doc = parse(raw)
    check(schema,doc,"$")
    return doc
  }
  let active = null, pending = null
  function restore(current) {
    const result = {...current}
    for (const {field,before,after} of active?.changes ?? []) {
      if (result[field] === after) result[field] = before
    }
    return result
  }
  function changes(from,to) {
    return fields.filter(k=>from[k] !== to[k]).map(field=>({field,before:from[field],after:to[field]}))
  }
  return {
    parse, validate,
    active: () => active?.id ?? null,
    review(raw,current) {
      pending = null
      const {id,version,settings,optional} = validate(raw)
      const base = restore(current), result = {...base,...settings}
      const review = {id,version,changes:changes(current,result),skipped:optional,replacing:active?.id ?? null}
      pending = {review,id,from:{...current},result,changes:changes(base,result)}
      return review
    },
    apply(review,current) {
      const plan = pending
      pending = null
      if (!plan || review !== plan.review || changes(current,plan.from).length)
        fail("stale","settings","Settings changed. Preview the preset again.")
      active = {id:plan.id,changes:plan.changes}
      return {...plan.result}
    },
    edited(field) {
      pending = null
      if (active) active.changes = active.changes.filter(c=>c.field !== field)
    },
    undo(current) {
      const restored = restore(current)
      active = pending = null
      return restored
    }
  }
}
