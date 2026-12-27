# Reading one page without moving a bookmark

On 26 December 2026, we ran the Ferry debug CLI against two disposable Linux arm64 servers. Each had one synthetic four-page CBZ and a new account. Both ran on internal Docker networks on one Mac, reached through a loopback relay. We checked the server's progress API independently of Ferry's local reading records.

| Check | Komga 1.30.3 | Kavita 0.9.2.0 |
|---|---|---|
| Browse and stream before keeping | Pages 1 and 4 matched the original PNG bytes | Pages 1 to 4 decoded at 750 × 1100 |
| Progress after streaming | Absent | Zero on every request after the fix below |
| Keep the book | One local copy, unread | One local copy, unread |
| Read to page 2 locally and compare | Server still unread | Server still unread |
| Send, then compare again | Both on page 2 | Both on page 2 |
| Take a later place | Advanced the server to page 3 and took it in Ferry | Reset only the local copy and recovered page 2 from Kavita |
| Stream page 4 again | Both stayed on page 3 | Both stayed on page 2 |

## Why the image request matters

Kavita's [image endpoint](https://github.com/Kareadita/Kavita/blob/v0.9.2/Kavita.Server/Controllers/OPDSController.cs#L677-L701) saves progress by default. The catalogue omitted that option. With the unmodified link, opening page 2 moved the server from zero-based 3 to 1. Asking for page 4 with only `markAsRead=false` moved it back to 3. The same endpoint with `saveProgress=false` preserved the existing value.

Ferry now sends one `saveProgress=false` on that route, replacing any existing values. We repeated the Kavita trial above after this change. A server still sees every image request and can keep its own history.

This result covers Kavita 0.9.2.0 in that trial. [Kavita issue 5092](https://github.com/Kareadita/Kavita/issues/5092) describes the older behavior. A catalogue name or matching endpoint does not establish the deployed version. Ferry treats it as unknown and warns before the first image request. The loopback fixture also models a deployment that ignores the flag. In that case opening page one rewinds the server bookmark without a progress API write.

## Repeating the checks

Use a disposable library with a numbered CBZ. Connect the server and use [the page and progress commands](../docs/fitting-in.md#read-one-page-from-a-server). Compare the stored page in the server's own interface or API after each request. Never reset a real reader's history for this test.

The [loopback tests](../ferry/progress.test.mjs) reproduce the API behavior without containers. They cover catalogue changes, page bounds, progress options, comparison and explicit transfers. The [Apple cache checks](../app/tests/stream.sh) use a temporary directory.

A separate iPhone 17 simulator running iOS 27.3 opened a three-page test catalogue. The server logged requests for images 1 and 2. With the server stopped, advancing to 3 showed a retry button and cleared the previous image. After restart, retry loaded image 3. Back returned to the catalogue. The comics folder stayed empty and the temporary directory contained three images. No archive was requested.

These trials cover the named server versions via CLI and the simulator with a local fixture. Physical phones, other server versions and independent networks still need testing.
