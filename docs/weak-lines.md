# One bar of signal

Ferry should feel the same on a train as it does at home. These are the rules, and where each one stands.

| Rule | State |
|---|---|
| Give up when nothing arrives, never because it’s slow | **Tested** |
| After a drop, a crash or a pause, carry on from the same byte, from any copy | **Tested**, in the web client and in the program |
| Read what’s here while the rest arrives, and fetch the page you’re on first | **Tested** in the program, and in the app |
| On a far line, ask for up to six parts of a long shelf at once. On a slow one, one at a time | **Tested** in the web client |
| Use every source at once, and lean on the quickest | **Tested** with two at a time, among people whose shelves you’ve copied. Finding strangers who have it is step 1 |
| Take the rest of a page to somebody quicker, halfway through | **Tested**. Every copy has the same bytes in the same places, so changing over costs nothing |
| When nobody’s reading, fetch what the fewest sources have first | **Tested**, so one of them leaving takes nothing with it |
| When a source comes back, carry on without being asked | Built into the app. It tries after 5 seconds, then less and less often, up to every 5 minutes |
| Wait a little longer after each failure, with some randomness | **Tested** |
| Saved pages open with no signal at all | **Tested** between browser tabs. Step 1 for the real reader |
| Limits on size and requests, checked on every change | **Tested** by `prototype/budget.test.mjs` |
| Try the route that worked last time first | Step 1 |
| Keep the old connection until the new one works | Step 1 |
| Don’t believe a phone that says it’s offline. Try anyway | Step 1 |
| Save what you write on the device first. Send it later, with an id so it can’t count twice | Step 2, with comments and requests |
| Always say when a list was last checked | Step 1 |

## Limits

| What | Limit |
|---|---|
| Requests before the first page | 3 |
| Lists for a 40-page chapter | 24,000 bytes |
| The web client, compressed | 6,144 bytes |

To raise a limit, change the test and say why in the pull request.

## Where this comes from

Much of it is learned from [T3 Code](https://github.com/pingdotgg/t3code), which is open source. Its notes on [connections](https://github.com/pingdotgg/t3code/blob/main/docs/internals/09_connection-runtime.md) and on [keeping things fast](https://github.com/pingdotgg/t3code/blob/main/docs/internals/16_performance-regressions.md) are worth reading in full.
