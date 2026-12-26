# Import interruption model

[Import.tla](Import.tla) checks one operation with two destination fields, one possible source revision change and one later edit per field. A later edit can write the same visible value as the import. A separate optional progress send can be acknowledged or left uncertain. The model allows pausing between field writes, after a write but before acknowledgement, and between undo steps.

A field’s operation identity, value and durable marker commit atomically. Resume reconciles a written marker before trying another field. A user edit invalidates the destination precondition. Undo checks that edit history, so an identical later value survives too. Cancelling stops further application. Disconnect revokes future requests and retains local results. Undo remains local. A new source revision requires review and clears permission to send.

Run `sh research/proofs/check.sh` from the repository root. For an offline run set `WORK` to a temporary directory containing the pinned `tla2tools.jar` from [tlc.sh](tlc.sh). The checker discovers the following configurations automatically.

| Configuration | Expected result |
|---|---|
| [Import](Import.cfg) | All invariants and action properties hold, including preview purity and disconnect preservation |
| [Import1](Import1.cfg) | Forget a durable write on resume, then apply twice. Violates `Once` |
| [Import2](Import2.cfg) | Undo over a later edit. Violates `Preserved` |
| [Import3](Import3.cfg) | Apply after the source changes without another review. Violates `Fresh` |
| [Import4](Import4.cfg) | Send without permission. Violates `Explicit` |
| [Import5](Import5.cfg) | Retry an uncertain write. Violates `NoReplay` |

The [Mihon CLI test](../../ferry/mihon.test.mjs) checks preview, changed inputs, partial application, repeat resume, later edits and partial undo. The [Kavita CLI test](../../ferry/kavita.test.mjs) checks explicit progress transfer and disconnect. They exercise related behavior separately. No refinement proof links their code or a database implementation to the model. Atomicity, durable identities and reliable detection of superseding edits are assumptions. This checks bounded safety, with no guarantee of eventual completion, remote behavior or recovery from arbitrary storage faults.
