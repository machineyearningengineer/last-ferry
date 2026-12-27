# Last Ferry · Open integrations and Add to shelf

Approved direction, 26 December 2026. This is a design and execution plan, not a claim of implementation. Preserve the existing release decision, local testing and Edge only. Work alongside the other roadmap items. No stable release, user data, real credentials, public publication or third-party contact is needed for local trials.

## Resume here

Read this file, AGENTS.md, DESIGN.md, docs/words.md and spec/README.md. Check the current checkout and active work before editing. Update the work ledger below at every handoff with owner, branch, revision, evidence paths, failing cases and next action. After interruption check existing jobs and commits before starting replacements. Keep partial work distinct from tested delivery.

**Why** Someone arrives with a backup, a friend's invitation or a server address. They shouldn't need to identify a protocol, guess which boxes matter or wonder if connecting shares their collection. Maintainers should be able to replace one integration without changing the library, rebuilding a bespoke screen or locking readers out of their books.

**Existing pieces to reuse** Inspect app/app.contract, app/screens/{servers,elsewhere,piles,first,lookup}.contract, app/modules/ferry/apple/Ferry.swift, engine/src/history/{plan,lists,lookup,mihon,csv}.rs, engine/src/servers/{progress,stream,sharing}.rs, engine/src/actions.rs and research/server-pages.md. History already stages source selection, preview and uncertain matches. Lists show present and missing titles. Portable links try local copies. Existing server connection showed all three fields even when Kavita needed only the OPDS link. Existing external lookup used AniList. Preserve streaming, private keeps, reviewable sharing and explicit one-time progress transfer. Recheck current behavior before assigning gaps.

## Reader experience

One Add to shelf entry. Offer an explicit Paste a link or invitation action, From this device, From a server, From another app and Open a list. Preserve Copy a shelf and Open a link as discoverable shortcuts into the same flow, including direct invitations and deep links. Recognise supported inputs locally after deliberate paste or selection. No clipboard polling or silent network probes. A drop, share extension, camera QR scan or community catalogue should enter the same resolver as each becomes available.

Choose → Identify → Preview → Bring in → Done is the mental model. Skip unnecessary steps. Back edits the last answer, keeps safe input and invalidates dependent results. One local file can stay one action when selection clearly authorises a simple reversible add. Require review for unclear matches, potentially destructive changes, outgoing data or unexpected scope. No five-screen onboarding sequence.

- **Server** Choose Komga, Kavita, Suwayomi, OPDS catalogue or “I have a server address”. Show one relevant request with inline “Where do I find this?” help. Kavita uses a private OPDS link with no extra credentials. Komga starts with address, asks for authentication if required. Confirm destination before contacting it. Collapse accepted answers to editable summaries, masking private links. Show detected server, libraries and available counts, then Browse. Separate Read, Keep, progress comparison, sending progress and sharing. Connecting grants none of the latter by default. Show saved servers, reconnect and forget. Explain effects on pending transfers before forgetting.
- **Another app** Pick Mihon, AniList, MyAnimeList, Goodreads, Letterboxd or spreadsheet where supported. State recoverable fields and omissions before asking for a username, file or authorisation. Explain export steps inline. Preview new titles, duplicates, changed positions, skipped rows and uncertain matches. Show distinct counts, inspect rows, resolve or defer individual conflicts. Provide CSV mapping. Never assume a tracker export includes downloads. Confirm the exact action count, then show results and available undo.
- **Links, lists and files** Distinguish page, chapter, shelf invitation, catalogue and ordered list. Say what access an invitation grants. Try local resolution first. Ask separately to fetch missing data. Preserve page links and reading position. Lists preview order, existing and missing entries before making a pile. Keep native picker, drag and batch progress. Unknown formats explain how to export or choose another route.
- **Find details** Look locally first. Allow explicit selection of a connected server, catalogue, AniList or manual entry. Show what goes where before sending. Show provenance and per-field differences. Preserve personal corrections and offline use. Support community and self-hosted catalogues as capabilities mature.
- **Recovery** Keep correct answers after a bad address or password. Show supported alternatives on an unreadable backup. Preserve completed work during outages, expose retry on failed items and a receipt for partial success. Never silently retry an uncertain remote write. Saved media stays available offline.
- **Shared presentation** Use the approved motion, accessible controls, restrained transitions, reduced motion, keyboard focus and Back behavior. Show solid completed and dashed remaining stops only on longer flows. Reuse fields, sign-in, selection, match review, progress, cancellation, retry, privacy consent and results across devices. Use specific Read, Watch or Listen verbs only where supported. No fake providers.

## Open contract and precedents

Publish a versioned, language-independent specification in the repository with documented reuse terms, examples, fixtures and an offline conformance runner. No central registration service or mandatory Ferry account. Distinguish independent servers speaking existing protocols from code running inside Ferry. Begin with reviewed built-in adapters. Do not download executable plugins from catalogues. Future external plugins need separate isolation, permissions, updates, revocation and compatibility review.

| Reference | Adopt | Boundary |
|---|---|---|
| [OPDS 1.2](https://specs.opds.io/opds-1.2) and [OPDS 2.0](https://specs.opds.io/opds-2.0) | Catalogue navigation, acquisition links, pagination, publication metadata | Preserve deployed Atom feeds. Pin a tested JSON profile of the living 2.0 spec. Document extensions such as page streaming separately. |
| [Web Linking, RFC 8288](https://www.rfc-editor.org/rfc/rfc8288.html) | Link relations and typed destinations | Recognising a relation confers no permission to follow it. |
| [HTTP semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) | HTTP methods, validators, conditional requests and retry semantics | Distinguish safe transport expectations from provider side effects. Test Kavita saveProgress=false on page requests. |
| [JSON Schema 2020-12](https://json-schema.org/draft/2020-12) | Machine-checkable descriptors and example records | Pin schemas offline. Validate semantics and authority separately. Follow Ferry's existing format generation rules. |
| [Native OAuth, RFC 8252](https://www.rfc-editor.org/rfc/rfc8252.html) and [OAuth security BCP, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) | System browser, authorisation code and PKCE when offered | Use maintained libraries. Do not require OAuth for local archives or invent login protocols. |
| [Problem Details, RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) | Stable problem types and structured HTTP failures | Map errors locally to what happened, what's safe and the next action. Never display raw private URLs or server responses. |

These are design inputs. Do not advertise compatibility until fixtures and an independent implementation demonstrate it. Avoid a popularity ranking without adoption evidence.

## Review decisions

The review covered the plan, not the implementation. Adopted below. Keep v0 experimental until both journeys work. These requirements govern the broader roadmap below.

**Two contracts.** The public wire profile describes the exact OPDS editions, media types, link relations, requests, responses, supported extensions and failure behavior used by independent servers. Pin example payloads and revisions. A compatible server can join without a new app release. The separate host adapter interface describes local requirements, authority and results for reviewed code. A new proprietary integration still needs a reviewed build. A descriptor is neither a plugin loader nor proof of wire compatibility. Keep the two conformance claims separate. Stabilise only capabilities exercised by the journeys and validated by a second implementation.

**Before shipping affected operations**

- Declare local and remote effects per operation, including reads that advance position. Keep preview limited to known non-mutating requests after permission. Skip unknown operations and explain why. If needed, offer a separately confirmed action outside preview. Never infer safety from GET alone.
- Bind secrets to exact scheme, host and port plus approved connection. Never forward credentials to another origin through redirects, cover images, acquisition or pagination. Strip private tokens from exported page links and list data. Treat deliberate private invitation sharing as a distinct action. Use trusted HTTPS by default. A local HTTP exception requires a clear per-connection warning and explicit opt-in, with no automatic downgrade or reusable credentials over plaintext. Reject invalid TLS, pause on a changed pinned identity, and require verified reconnection without bypassing trust checks.
- Persist operation states selected → inspecting → awaiting approval → applying → complete, with paused, cancelled, partial and failed outcomes. Track pending, staged, committed, uncertain and failed per item. Use a stable operation ID and per-item idempotency key. Bind to explicit source revision or a canonical digest of selected records, plus per-item destination preconditions. On restart reconcile receipts before retry, revalidate changed records, and ask again for changed effects. Retain protected staged copies or durable file access with cleanup on expiry. If access is lost, ask to reselect and verify the same input. Pause for reauthorisation on expiry. A remote timeout stays uncertain until reconciled.
- Journal before and after values per field. Undo only if the current value still matches the imported value and no later edit superseded it. Preserve later edits, report skipped conflicts, and test interrupted undo. Avoid deleting shared media references. Explain non-reversible actions before confirmation.
- First model apply, resume and undo, with crash injection before and after durable commits and tests for server-side progress effects. Expand formal coverage and adapter migration after the initial journeys. External author trial precedes declaring interoperability. Community catalogues and third-party executable plugins remain later work.

## What Ferry must define

1. A descriptor declares stable namespaced ID, contract major/minor, adapter version, input types, authentication methods, capability versions, required permissions, optional extensions and help keys. Keep provider, connection, remote record, work, edition, release and local identity separate. Use stable IDs scoped to the source, with fingerprints as supporting evidence. Titles alone never justify merging.
2. Capabilities include recognise, inspect, browse, stream, keep, history import, metadata lookup, progress read and progress write. Sharing is separate. Effective actions intersect host support, provider offer, connection grants and current user choice. Unknown optional capabilities are ignored. Unknown mandatory requirements or unsupported major versions stop with an explanation. Require explicit migration for breaking changes, rollback tests and documented deprecation.
3. The host composes typed requirements and results into the journey. Providers return data and proposed changes only. No executable UI, direct writes, arbitrary URLs with inherited authority or provider-controlled consent. Keep credentials and token-bearing URLs in protected storage, out of logs, manifests, previews, analytics and fixtures. Restrict outgoing requests to approved destinations, recheck redirects and require consent for scope changes. Bound archive expansion, response size, pagination and time. No automatic background uploads or progress sync.
4. Pure core laws govern matching, plan generation, permissions and effects. Async I/O stays at the engine edge. Use existing action registration, generated surfaces and sensitive-action exclusions. Never expose privileged actions through generated agent tools. CLI and app should use identical decisions. Keep old APIs and saved libraries readable.
5. Preview is read-only for library data. Bind approval to the source, selection, snapshot, destination, permissions and exact changes. Recompute and reapprove if stale. Journal durable operation and item IDs, checkpoints and receipts. Commit changes and corresponding receipts atomically where possible. Retry safely, reconcile ambiguous outcomes, cancel between items and never promise exactly-once remote writes. Undo only reversible effects, respect intervening edits and explain the rest. Disabling a source revokes future access without deleting saved works or personal data.
6. First example journey to specify and test: Kavita OPDS link → inspect → browse → read one page → optionally keep privately. Second: offline Mihon backup → preview → resolve one ambiguous match → apply → interrupt → resume → undo. Demonstrate that a new independent catalogue can join without modifying common screens. Include request, response and error examples, pagination, field semantics, conformance levels and version negotiation in the normative spec.

## Parallel work ledger

See the checkpoint for verified work. Main owns integration, shared files and work allocation. Agree the minimum shared types and fixture names first. Use isolated ownership for code edits and converge on one vertical slice early.

| Lane | First deliverable | Completion evidence |
|---|---|---|
| A · Core and standard | Core laws, descriptor, capability negotiation, state transitions and migration contract | Generated schemas, positive and negative vectors, old/new reader tests |
| B · Reader experience | Reuse the history preview, build adaptive Add screens against fixtures | Mac, iPhone and Duo captures with keyboard, large text, Back, cancellation, offline recovery and reduced motion |
| C · Servers | Wrap existing Komga, Kavita, Suwayomi and generic OPDS behavior behind the contract | Local fixture matrix plus real local Komga and Kavita, no unintended progress or sharing, redirects and reconnect covered |
| D · Imports and matching | Wrap file, history, CSV, lists, invitations and metadata paths | Source-specific results, duplicates across pages, private corrections, provenance, interruption, resume, undo and provider removal |
| E · Independent conformance | Public examples and runner, second implementation outside production parser, formal models | Cross-implementation traces, failure vectors and documented limits, actual proof and CI logs |

A and E can agree on examples while B–D inventory existing flows and develop against fixtures. Integrate the two journeys before broad migration. One owner edits app/app.contract, action registry and format generation. No mass rewrite. Follow repo gate, app tests, CLI/integration suites, relevant performance and release checks. Keep compatibility and migration receipts. Record which platforms and versions actually ran.

Model interruption, stale approval, cancellation, retry, partial apply and removal in TLA+. Use Kani on bounded core transitions. Check preview purity, no duplicate local effects, no silent transmission, preservation on disconnect and restricted undo. State bounds and assumptions, add failing counterexamples and connect model traces to implementation tests. Neither proves an arbitrary external service behaves correctly.

**Finish line** An unfamiliar person can use the right source without guessing a protocol. A maintainer can add, change, disable or replace an adapter without changing unrelated flows or losing imported media. Test both claims with a first-time reader and an independent adapter author before declaring the standard ready. Keep hardware, third-party and release gaps explicit.

## Restart checkpoint

26 December 2026, 18:25 UTC. Branch `main`, baseline `6cb00ff`. The main integrator owns shared app, schema registration, tests and delivery. The evidence below is from the local changes following that baseline. Recheck the current revision with `git log -1 -- docs/open-integrations-plan.md`.

| Lane | Owner | Local evidence | Next check |
|---|---|---|---|
| A | Main integrator and server maintainer | [Built-in contract](../spec/host-adapters/README.md), `node spec/host-adapters/check.mjs`, `cargo test -p ferry-integrations`, `cargo kani -p ferry-integrations` | Expand runtime grants and revocation before adding external adapters. Kani covers batch boundaries only. |
| B | Main integrator | [App checks](../app/app.test.contract) include a 390 by 844 layout. [Bridge fixtures](../app/tests/fixtures.mjs) exercise local review and receipts | Check native keyboard, accessible recovery and reader comprehension. Import history uses shelf receipts even without a remembered operation ID. |
| C | Server maintainer | `node ferry/kavita.test.mjs` verifies strict origin, browsing, reading and private keep. [Reader steps](fitting-in.md#connect-a-private-kavita-catalogue) | Confirm a real deployment and an independent server. Named profile only. General server support still uses the legacy connector. |
| D | History maintainer | `node ferry/mihon.test.mjs`, eight process exits in [receipt tests](../engine/src/shelf/receipts.rs), [reader steps](fitting-in.md#review-a-mihon-backup) | Resume uses a whole-history precondition. Any intervening history change requires new review. Extend to other sources after reader trials. |
| E | Conformance maintainer | [Wire profile](../spec/integrations/README.md) with 45 offline cases and [recovery model](../research/proofs/Import.md) with 18,036 states and five negative controls | Independent implementation, live server verification and first-time reader trial remain outstanding. |

Keep tests local and stay on Edge. No public plugin loading, automatic progress sends or stable release. Neither the synthetic server nor the offline reference checker counts as an independent author.

## Independent trials still needed

Use isolated test shelves, invented titles and disposable fixture values. Record the build revision, device, language, task, first point of confusion, assistance given and observed outcome. Leave names, private links, file paths, keys and reading history out of the report. A coached retry is useful evidence but does not count as an unassisted first attempt.

1. Give a first-time reader a test catalogue link. Ask them to read one page, keep the book for a train journey and explain who can see it. Before they connect, ask which server will receive anything. Check the request trace for silence before confirmation, no progress write and no public sharing. Disconnect and reopen the kept chapter offline.
2. On a separate shelf, give the reader a synthetic backup with two same-name matches, an existing later position and one removed title. Ask them to keep the right match, stop partway, reopen and finish. Change a position after import. Ask them to undo the import and show which edit survived. Repeat the interaction with the keyboard and screen reader.
3. Give an independent implementer just the [wire profile](../spec/integrations/README.md) and its public fixtures. Ask for a fresh server with different IDs, pagination and a disabled optional effect. Run the checker against its generated fixture directory, then use the unchanged client against that server on loopback. Record unsupported or ambiguous behavior and any client changes needed. Keep this evidence separate from the host descriptor checks.

## Integration research follow-ups

1. Require review for title-only identity matches across all import and restore paths, including removed entries.
2. Check Kavita progress effects by server version. Warn before streaming on older or unknown deployments.
3. Specify a neutral OPDS page-streaming profile alongside the named Kavita variant.
4. Allow new descriptive fields in compatible minor revisions while enforcing authority and effect checks.
5. Replace whole-history resume invalidation with per-item preconditions.

Plan repeat imports, remembered match decisions, an unmatched queue, reauthentication, address changes, disable and removal, independent receipts and undo, progress semantics, export round trips, explicit mapping loss and a second overlapping operation in Import.tla. Keep community adapters separate from v0.
