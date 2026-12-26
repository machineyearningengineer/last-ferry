// A small community can keep a private, signed snapshot after every accepted change.
// Callers supply their own identity. The database never contains the signing key.
import { DatabaseSync } from "node:sqlite"
import { openSync, closeSync } from "node:fs"
import { community, restoreBackup } from "./community.mjs"
import { sha } from "./pack.mjs"

export async function openCommunity(file, key, options = {}, { create = false, expected, from } = {}) {
  if (from && (!create || !expected)) throw Error("Migration needs a fresh destination and the trusted ledger fingerprint")
  const trusted = () => typeof expected === "function" ? expected() : expected
  // A missing drive must not silently turn into a new group with empty bans.
  closeSync(openSync(file, create ? "wx" : "r+", 0o600))
  const db = new DatabaseSync(file)
  try {
    db.exec("PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA busy_timeout=2000")
    if (create) db.exec("CREATE TABLE snapshot (id INTEGER PRIMARY KEY CHECK(id=1), content TEXT NOT NULL, ledger TEXT NOT NULL, pin TEXT NOT NULL)")
    const current = db.prepare("SELECT * FROM snapshot WHERE id=1").get()
    let pin = current?.pin
    const update = db.prepare("UPDATE snapshot SET content=?, ledger=?, pin=? WHERE id=1 AND pin=?")
    function save(content, ledger) {
      const next = sha(ledger)
      if (update.run(content, ledger, next, pin).changes !== 1) throw Error("Community changed in another process. Reopen it")
      pin = next
    }
    const opts = { ...options, save }
    let room
    if (create) {
      const head = trusted()
      room = from ? await restoreBackup(key, opts, from.content, from.ledger, head) : community(key, opts)
      if (from && trusted() !== head) throw Error("The ledger changed during migration")
      const ledger = room.ledger()
      pin = sha(ledger)
      db.prepare("INSERT INTO snapshot VALUES(1,?,?,?)").run(room.backup(), ledger, pin)
    } else {
      if (!current) throw Error("Missing community records")
      room = await restoreBackup(key, opts, Buffer.from(current.content), Buffer.from(current.ledger), trusted() ?? pin)
    }
    function snapshot() {
      // Return the exact signed bytes that produced the saved fingerprint. Signing again can change it.
      const saved = db.prepare("SELECT content, ledger FROM snapshot WHERE id=1 AND pin=?").get(pin)
      if (!saved) throw Error("Reopen the community before taking a backup")
      return { content: Buffer.from(saved.content), ledger: Buffer.from(saved.ledger) }
    }
    return { room, snapshot, get fingerprint() { return pin }, close: () => db.close() }
  } catch (e) { db.close(); throw e }
}
