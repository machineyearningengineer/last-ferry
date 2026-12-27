// Compare two trusted, locally built Ferry.app bundles without launching or modifying either one.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { createReadStream, cpSync, lstatSync, mkdtempSync, readdirSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"

const sign = (...args) => execFileSync("/usr/bin/codesign", args, { stdio: ["ignore", "pipe", "pipe"] })
const verify = path => sign("--verify", "--strict", "--deep", path)
async function files(root, dir = "", result = new Map()) {
  for (const entry of readdirSync(join(root,dir), { withFileTypes:true })) {
    const name = join(dir,entry.name)
    if (entry.isDirectory()) await files(root,name,result)
    else {
      if (!entry.isFile()) throw Error("Expected a regular file in the Ferry bundle")
      const path = join(root,name)
      const hash = createHash("sha256")
      for await (const chunk of createReadStream(path)) hash.update(chunk)
      result.set(name, (lstatSync(path).mode & 0o7777) + "-" + hash.digest("hex"))
    }
  }
  return result
}
function differences(left,right) {
  const names = new Set([...left.keys(),...right.keys()])
  return [...names].filter(name => left.get(name) !== right.get(name)).sort()
}
async function measure(path, copy) {
  if (!lstatSync(path).isDirectory()) throw Error("Choose a Ferry.app directory")
  const signed = await files(path)
  if (!signed.has("Contents/MacOS/Ferry")) throw Error("Missing Ferry executable")
  verify(path)
  cpSync(path,copy,{ recursive:true, force:false, errorOnExist:true })
  verify(copy)
  sign("--remove-signature",copy)
  const payload = await files(copy)
  if (payload.has("Contents/_CodeSignature/CodeResources") ||
      payload.get("Contents/MacOS/Ferry") === signed.get("Contents/MacOS/Ferry"))
    throw Error("Could not separate the signature from the payload")
  return { signed, payload }
}
export async function compare(left,right) {
  const temp = mkdtempSync(join(tmpdir(),"ferry-compare-"))
  try {
    const first = await measure(resolve(left),join(temp,"first.app"))
    const second = await measure(resolve(right),join(temp,"second.app"))
    return {
      signedDifferences: differences(first.signed,second.signed),
      payloadDifferences: differences(first.payload,second.payload),
    }
  } finally { rmSync(temp,{ recursive:true, force:true }) }
}
if (import.meta.main) {
  if (process.argv.length !== 4) throw Error("Use node app/compare-mac.mjs FIRST.app SECOND.app")
  const result = await compare(...process.argv.slice(2))
  console.log(JSON.stringify(result,null,2))
  if (result.payloadDifferences.length) process.exitCode = 1
}
