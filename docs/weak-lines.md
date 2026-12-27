# One bar of signal

**Before you lose signal, save the chapters you want to read.** A title on your shelf can still be waiting for its pages.

## How much to copy

| What you want | What to do | What travels |
|---|---|---|
| Search without telling a source what you typed | [Search a saved catalogue](fitting-in.md#save-a-signed-catalogue) locally | No request leaves your device. Anyone with the saved files can read the titles |
| Browse a shelf now and get pages later | `ferry copy 'LINK' Books --opened` | The lists come first. When you open a listed chapter, the app can also fetch up to two chapters ahead |
| Open a [chapter or page link](fitting-in.md#portable-comic-links) in the Apple app | Choose **Open** to check this device first | A saved chapter opens without contacting a source. If it’s missing, only **Copy and open** asks for it. That fetches the whole chapter |
| Keep a shelf for a trip | `ferry copy 'LINK' Books`, then check `ferry coming Books` | More data and disk space up front. [Complete copies still open](../ferry/survival.test.mjs) after the source leaves |

Use `ferry hold Books` to pause downloads and keep what’s arrived. Ask for the rest with `ferry resume Books`. By default, Ferry checks that copying leaves 2 GB free on disk. To control how much goes **out** to guests, see [sharing controls](clients.md#seeing-it-on-your-shelf).

## Who can see a request

A page link tells your reader where to start. Ferry doesn’t send the page parameter to the source. A source may still infer which page you’re reading from the order of requests.

To avoid sending a fresh request each time you start a chapter, save the series before you read. On the series page, choose **Save all** or **Save … more**. For a listed series you can also run `ferry resume Books --id SERIES_ID`. This uses more space. Sources can still see which files you fetched and when. Reading a saved chapter offline needs no page request.

Several sources can send different pages at once. That can shorten the wait, and each source you contact can see your address, the files you request and when. Ferry checks [which shelves listed the chapter](../ferry/listed.test.mjs) before asking for its pages. A private line protects the transfer from people along the way. It still tells the source what to send.

If a publisher is unreachable, an exact link can use a [saved mirror](../research/portable-copy.md) that listed that release by that publisher. The mirror then sees the request. A failed check of the publisher’s answer stops the copy. See [who learns what](privacy.md#portable-comic-links).

## What’s been tried

| Rule | State |
|---|---|
| Stop a stalled transfer | The browser checks both idle time and total elapsed time. Lists get 8 seconds idle and 30 seconds total. For pages, the idle allowance grows on retries and the total is 15 seconds plus one millisecond per byte |
| Resume a transfer | The program can resume from saved partial bytes after a restart. The browser can retry from bytes still in memory while the page stays open |
| Read what’s here while the rest arrives, and fetch the page you’re on first | **Tested** in the program, and in the app |
| On a far line, ask for up to six parts of a long shelf at once. On a slow one, one at a time | **Tested** in the web client |
| Use more than one source and lean on the quickest | [Tested with two](../ferry/arrive.test.mjs) among known sources |
| Switch to somebody quicker halfway through a page | [Tested](../ferry/arrive.test.mjs). The new source can start where the last one left off |
| Ask for the current page and the next one first, or just the cover in the background. Then prefer pages with the fewest sources | [Tested locally](../ferry/arrive.test.mjs) with up to four page requests per source and sixteen per chapter at once |
| When a source comes back, carry on without being asked | Built into the app. It tries after 5 seconds, then less and less often, up to every 5 minutes |
| Wait a little longer after each failure, with some randomness | **Tested** |
| Saved pages open with no signal at all | [Tested in the program](../ferry/survival.test.mjs) and between browser tabs |
| Limits on size and requests, checked on every change | **Tested** by `prototype/budget.test.mjs` |
| Try the route that worked last time first | Step 1 |
| Keep the old connection until the new one works | Step 1 |
| Don’t believe a phone that says it’s offline. Try anyway | Step 1 |
| Save what you write on the device first. Send it later, with an id so it can’t count twice | Step 2, with comments and requests |
| Always say when a list was last checked | Step 1 |

## Web reader test limits

These [checks](../prototype/budget.test.mjs) use a 40-page sample. A long shelf in parts or a retry can take more requests.

| What | Limit |
|---|---|
| Requests before the first page | 3 |
| Lists for a 40-page chapter | 24,000 bytes |
| Web client and keys together, compressed | 6,144 bytes |
| Additional verifier for browsers that need it, compressed | 16,384 bytes |

To raise a limit, change the test and say why in the pull request.

## Where this comes from

Much of it is learned from [T3 Code](https://github.com/pingdotgg/t3code), which is open source. Its notes on [connections](https://github.com/pingdotgg/t3code/blob/main/docs/internals/09_connection-runtime.md) and on [keeping things fast](https://github.com/pingdotgg/t3code/blob/main/docs/internals/16_performance-regressions.md) are worth reading in full.
