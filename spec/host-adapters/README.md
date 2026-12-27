# Reviewed host adapters, experimental v0

This contract describes the typed operations a reviewed build can offer. The [public wire profile](../integrations/README.md) describes what an independent server sends. Check these contracts separately. Installing a JSON document cannot run code, connect a server or grant access.

Run `node spec/host-adapters/check.mjs` at the repository root with Node and Rust installed. Pass additional local JSON files as arguments to validate candidate offers. The runner uses the pinned [schema](descriptor.schema.json), compiles the [host policy](../../core/integrations/src/lib.rs) into a disposable local executable and tests all 16 combinations of host support, provider offer, connection grant and current choice. The policy receives only fixed example identifiers. No network or package installation is needed.

## How a host reads an offer

1. Read a UTF-8 object of at most 64 KiB. Require the closed schema. The local validator implements only its pinned keywords. Authentication names describe input kinds. Supply secrets separately through the host’s protected connection or file selection. No credentials, addresses, executable UI, consent fields or paths belong in a descriptor.
2. Match the stable profile ID and contract major. From minor 1, a descriptor or capability can include a `descriptions` object with new descriptive keys, for example `{"publisher.label":"Example catalogue"}`. Each object holds up to 32 single-line strings of at most 512 Unicode code points each. Hosts ignore this text during negotiation and never use it to grant permissions, choose a destination, or supply consent. Minor zero retains its original fields. Other unknown fields remain errors. Extra optional features use the extension list or optional capability entries. An unknown profile, a different major or an unsupported required effect or capability version stops inspection. Ignore unknown optional extensions and skip unsupported optional effects. Repeated effects are ambiguous and fail. A new adapter implementation increments its own version independently.
3. Require the reviewed input kind, help key, authentication and inspection capability. Each version-zero operation has one named permission matching its effect. Check the local change, remote change, preview flag and result against the reviewed definition. A server cannot make a progress write into a preview by describing it as a read.
4. For each operation intersect compatible host effects, the offered subset, permission for that exact source and the person’s current action. No default permission follows from connecting, inspecting or keeping. A progress write needs its own confirmation and a comparison before sending. Separate the immutable provider ID, private connection identity, source record ID, edition, signed release and local item. A title is display text.
5. Returning a candidate or proposed change gives the host no authority to commit it. Bind approval to the selection, source revision, destination and effects. If any change, review again. A remote timeout leaves an uncertain outcome. Reconcile with a new comparison before retrying. Revoking access leaves private copies and personal history in place.

## Examples and limits

| Reviewed input | What preview can do | Separate actions |
| --- | --- | --- |
| [Kavita OPDS link](kavita.json) | Read one catalogue page after permission | Fetch one temporary image, keep a private copy, compare a position, send an advance |
| [Mihon backup](mihon.json) | Inspect a selected local file and propose matches | Apply approved history or undo unchanged imported fields |

The result vocabulary names data returned to the host. A catalogue contains navigation and opaque item handles. An image is temporary. Copy receipts report local outcomes. Progress comparisons and receipts keep local and remote positions separate. History reviews identify choices and the exact changes proposed. History receipts identify the operation, committed, skipped and conflicting entries. The [Kavita fixture](../integrations/journey.json) separately pins example HTTP payloads.

The runner checks structure, declared effects and policy. Production journeys use reviewed built-in adapters and the Rust effect ceiling. They do not consume arbitrary descriptors at runtime. The descriptors alone do not demonstrate persistence, delivery after crashes, exact server behaviour, conformance by an outside author or safe migration across a breaking revision. Keep the prior adapter available until an explicit migration and rollback have been tested. A future breaking revision needs a new reviewed major and renewed consent for changed effects.
