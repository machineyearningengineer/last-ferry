import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { fileURLToPath } from "node:url"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import schema from "./preset.schema.json" with { type: "json" }
import { createPresetHost } from "./host.mjs"
import { run,sample } from "./preset.mjs"

const host = ()=>createPresetHost(schema)
const original = {layout:"covers",direction:"ltr",pages:"one"}
const change = props=>JSON.stringify({...JSON.parse(sample),...props})

test("every starting combination restores independently",()=>{
  assert.equal(run("test",{manifest:sample}).passed,8)
  const h = host(), before = Object.freeze({...original})
  const review = h.review(sample,before)
  assert.equal(h.active(),null)
  assert.equal(review.changes.length,3)
  const after = h.apply(review,before)
  assert.equal(h.active(),review.id)
  assert.deepEqual(after,JSON.parse(sample).settings)
  h.edited("layout")
  assert.deepEqual(h.undo(after),{...before,layout:"spines"})
  assert.equal(h.active(),null)
})

test("a replacement previews removal of old settings and preserves later changes",()=>{
  const h = host()
  const a = h.apply(h.review(sample,original),original)
  h.edited("pages")
  const b = h.review(change({id:"org.example.next",settings:{direction:"rtl"},optional:["index"]}),a)
  assert.deepEqual(b.skipped,["index"])
  assert.equal(b.replacing,"org.example.night-train")
  assert.deepEqual(b.changes,[{field:"layout",before:"spines",after:"covers"}])
  const actual = h.apply(b,a)
  assert.deepEqual(actual,{layout:"covers",direction:"rtl",pages:"two"})
  assert.deepEqual(h.undo(actual),{...original,pages:"two"})
})

test("stale reviews and second applies cannot change settings",()=>{
  for (const invalidate of [
    h=>h.review(sample,original),h=>h.undo(original),h=>h.edited("pages"),
    h=>assert.throws(()=>h.review("{}",original)),
    (h,r)=>h.apply(r,original),
  ]) {
    const h=host(), r=h.review(sample,original)
    invalidate(h,r)
    assert.throws(()=>h.apply(r,original),{code:"stale"})
  }
  const h=host(), review=h.review(sample,original)
  assert.throws(()=>h.apply(review,{...original,pages:"two"}),{code:"stale"})
})

test("no hooks, extra access, ambiguous documents or unsupported formats",()=>{
  const h=host()
  for (const [raw,code] of [
    [change({contract:2}),"version"],[change({version:"one"}),"format"],
    [change({requires:["history.read"]}),"authority"],[change({settings:{}}),"empty"],
    [change({optional:["pages","pages"]}),"list"],[change({id:"a/b"}),"format"],
    [change({settings:{pages:"three"}}),"choice"],[change({settings:{source:"url"}}),"unknown"],
    [change({install:"private"}),"unknown"],[change({$schema:"remote"}),"version"],
    [sample.replace('"kind"', '"kind":"preset","k\\u0069nd"'),"duplicate"],
    [sample.replace('"pages"', '"pages":"one","pages"'),"duplicate"],
    [sample.replace('"kind"', '"__proto__":{},"kind"'),"unknown"],
    ["[".repeat(5)+"]".repeat(5),"depth"],["é".repeat(32769),"size"],["{","json"],
  ]) assert.throws(()=>h.validate(raw),e=>e.code===code && !!e.field && !e.message.includes("private"),code)
  assert.equal(h.validate(change({author:'Examples of "keys": [a]'})).author,'Examples of "keys": [a]')
})

test("compare identity, exact bytes and lock metadata before sharing",()=>{
  const manifest=change({version:"1.1.0",settings:{layout:"spines"}})
  const diff=run("diff",{manifest,previous:sample})
  assert.deepEqual(diff.changes.map(c=>c.field),["version","direction","pages"])
  assert.throws(()=>run("diff",{manifest,previous:change({id:"org.example.more"})}),{code:"identity"})
  const {lock}=run("pack",{manifest})
  assert.ok(run("verify",{manifest,lock:JSON.stringify(lock)}).matched)
  for (const args of [
    {manifest:manifest+" ",lock:JSON.stringify(lock)},
    {manifest,lock:JSON.stringify({...lock,license:"MIT"})},
    {manifest,lock:JSON.stringify({...lock,dependencies:["extra"]})},
  ]) assert.throws(()=>run("verify",args),{code:"mismatch"})
})

test("CLI and shared runner agree, including the starter and exact lock",t=>{
  const cwd=mkdtempSync(join(tmpdir(),"ferry-maker-"))
  t.after(()=>rmSync(cwd,{recursive:true,force:true}))
  const cli=(...args)=>spawnSync(process.execPath,[fileURLToPath(new URL("./cli.mjs",import.meta.url)),...args],{cwd,encoding:"utf8"})
  const manifest=cli("init").stdout
  assert.equal(manifest,sample)
  const lock=JSON.stringify(run("pack",{manifest}).lock)
  for (const [name,data] of Object.entries({manifest,previous:sample,lock})) writeFileSync(join(cwd,name),data)
  for (const [op,args] of Object.entries({
    check:{manifest},test:{manifest},preview:{manifest},pack:{manifest},undo:{},diff:{manifest,previous:sample},verify:{manifest,lock},
  })) {
    const result=cli(op,...Object.keys(args))
    assert.equal(result.status,0,result.stderr)
    assert.deepEqual(JSON.parse(result.stdout),run(op,args))
  }
  for (const args of [["check","."],["check","missing"],["check","manifest","extra"],["other"]]) {
    const failure=cli(...args)
    assert.equal(failure.status,1)
    assert.ok(JSON.parse(failure.stderr).field)
  }
})

test("operation reference and the offline sharing recipe stay current",async t=>{
  const {reference} = await import("./reference.mjs")
  const {readFileSync} = await import("node:fs")
  assert.equal(readFileSync(new URL("./reference.md",import.meta.url),"utf8"),reference())
  const cwd=mkdtempSync(join(tmpdir(),"ferry-doc-"))
  t.after(()=>rmSync(cwd,{recursive:true,force:true}))
  const cli=fileURLToPath(new URL("./cli.mjs",import.meta.url))
  const input=fileURLToPath(new URL("./sample.json",import.meta.url))
  const lock=spawnSync(process.execPath,[cli,"lock",input],{cwd,encoding:"utf8"})
  assert.equal(lock.status,0,lock.stderr)
  assert.deepEqual(JSON.parse(lock.stdout),run("pack",{manifest:sample}).lock)
})
