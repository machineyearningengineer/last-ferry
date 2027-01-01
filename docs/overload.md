# Overload and spam

**The idea: no source has to be big.** A page never changes and its name is its fingerprint, so anyone can hold it, any cache can keep it for ever, and nobody has to be trusted.

| What happens | What we do | State |
|---|---|---|
| Everyone wants a new chapter at once | Pages pass between ferries as they arrive, if they can ask each other. Strangers can’t yet, so a public dock serves them alone | The [JavaScript prototype](../prototype/results/swarm.txt) sent about three copies from the source to 40 ferries on one computer. The [Rust reader test](../ferry/arrive.test.mjs) checks request order and limits with local sources |
| Thirty people ask one home for pages at the same time | Two pages go out at a time, and more once it’s their lines that are slow and not yours. Whoever is being sent the least goes next. Somebody slow stops holding up the others after 5 seconds. If everybody who’s being sent one has stopped reading, the next goes after a second | **Tested** |
| A few guests, or apps with your password, read enormous pages slowly | Each address gets one at a time, or several small enough to share its part of the memory. Somebody else’s page still goes out. If there’s no room after 4 seconds it says “busy”, and the reader asks again | **Tested** |
| A source is full | It says “busy” straight away. The reader asks the next one, or waits for a place if there’s nobody else. Each wait is longer and a different length for everybody | **Tested** |
| One address opens hundreds of connections | It gets 32 places of 256. The rest are refused at the door | **Tested** |
| Thousands of addresses do that | A home can’t absorb that alone. Put a cache in front | Not solved by us |
| Slow or endless requests | 8 KB and 15 seconds to ask, then goodbye. The clock runs underneath the encryption, so a private line gets no longer | **Tested** |
| Someone drains your internet | `ferry limit --gigabytes 20`. Nobody can have more than what’s left for everybody else, so one person never takes more than half. There’s no limit until you set one. Hellos and refusals aren’t counted | **Tested** |
| One chapter on a shelf can’t be read | It’s left out and named, and the rest still come. It’s looked for again next time | **Tested** |
| Fake pages | The fingerprint is wrong, so it’s thrown away and that ferry is dropped | **Tested** |
| Somebody in the middle | They’d have two lines, and the ferry signs only its own. The other end hangs up | **Tested** |
| A tunnel or a web server on your computer passes strangers’ calls to Ferry | They’re strangers. Your own page needs the secret in its link, which `ferry share` prints | **Tested** |
| Strangers find the way in from other homes | They get 96 places of their own, so they can’t take one from anybody near. Half are only for people who’ve been invited. Nothing is said in the open, and typed codes don’t work there | **Tested** |
| Something on your network pretends to be your router | It gets a few seconds and 128 KB, and can only send Ferry to itself. The worst it can do is not help, or send your guests to somebody who can’t prove they’re you | **Tested** |
| A helper is flooded | 256 callers in all, 64 for each home and 32 from each address. Somebody who hasn’t shown who they are has 10 seconds. A line with nothing on it is closed after a minute. It never calls anybody, so it can’t be used to reach something else | **Tested** for who gets in and who doesn’t. No live flood |
| A helper sends nonsense, or asks for too much | Every message is 64 bytes and exactly one of six. A home calls back at most 32 at once | **Tested** |
| Another account on your computer looks in Ferry’s own folder, to see what you read | Only you can open it, and one an older version left open is shut. A folder you named with `--data` is left as you had it, so shut that one yourself with `chmod 700` | **Tested** |
| Several Ferry programs start in a new folder at once | They take turns making what’s in it | **Tested** |
| Somebody guesses at your devices’ notes | They’d need a name only your devices know, on a private line. Without it, a ferry says it has nothing there. A pairing link works once, for ten minutes | **Tested** |
| Fake ferries in a beacon | It calls back before believing one. It still needs a limit for each address | Prototype only |
| Spam comments and requests | A community chooses who may post: anyone, people with a pass, or invited | Invited only works today. The others are [prototype rules](../prototype/community.test.mjs), with no live spam test |
| A member sends forged, oversized or endless comments | The size is checked before it’s read, and a comment has to be signed by the one writer that link is for. Each member gets 256 in a chapter and 4,096 in all, so one person can’t fill either. One bad message never stops the rest | Forged and oversized ones are **tested** |
| Somebody uses a link meant for somebody else | The host sees two people with one name, and can remove either one without touching the other | **Tested** |
| Whoever keeps a community goes quiet | Each community gets 30 seconds of its own, so the others carry on. What you wrote is sent next time | **Tested** |

## Sitting behind Cloudflare

It works, because a dock is only files and `ferry` marks pages as never changing. Two things to know:

- On ordinary plans, Cloudflare can limit you for [serving mostly pictures through its cache](https://www.cloudflare.com/service-specific-terms-application-services/). Keeping the pages in its own storage, R2, is the allowed way.
- Readers who only use a browser don’t share, so a big crowd of them still lands on the source or its cache.
