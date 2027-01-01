# Measurements and models

| File | What it asks | Runs on |
|---|---|---|
| [`proofs/`](proofs) | Can copying, repair and syncing go wrong, in any order? | Models in TLA+ and Lean |
| [`carry.mjs`](carry.mjs) | Who replaces a missing copy when nobody’s in charge? | A pretend network |
| [`shards.mjs`](shards.mjs) | Do any 4 of 12 pieces rebuild a page, and how much safer is that than three copies? | Real arithmetic, made-up losses |
| [Redundant storage](redundancy.md) | When can six providers restore a chapter after four failures? | TLA+ and a separate [decoder experiment](shards-providers.md) |
| [`near-ferry-test.py`](near-ferry-test.py) | If ferries passed things on for strangers, how often could somebody watching work out what you read? | A pretend network. [See below](#passing-things-on-for-strangers) |
| [Server pages](server-pages.md) | Does streaming a page change reading progress? | Local Komga and Kavita servers and an iPhone simulator with a test catalogue |
| [`search.py`](search.py) | Does the real program find a name that was typed badly? | The real program, made-up titles |
| [`metal/`](metal) | What can Linux do for storing, checking and sending pages? | Linux, in a virtual machine on one Mac |
| [`pictures/`](pictures) | Which picture format is smallest when it looks the same? | Real pages from a free comic |
| [`panels/`](panels/README.md) | Does Ferry find the panels on a page, and in the right order? | Pages it draws itself, and some from a free comic |

## Passing things on for strangers

**This is about something that isn’t built.** Today a ferry only answers people it invited, or anybody if its shelf is public. [Privacy](../docs/privacy.md) has both, kept apart.

[`near-ferry-test.py`](near-ferry-test.py) compares ways of getting a chapter from a stranger’s home through other ferries, to see how often a watcher could link addresses to chapters. The [current results](near-ferry-pieces.results.txt) differ from the [original run](near-ferry-test.results.txt) in two rows, “second -1” and “2” in section J. In those cases, each piece gets a fresh second ferry. The earlier run charged a whole chapter to a single ferry. The correction changes the sequence of random draws too.

| What | In this test |
|---|---|
| Homes | 4,000, made up |
| Time | Three years, ten chapters a month, average of four runs |
| Somebody watching | Runs 30 ferries, about 1 in 20 of those that pass things on. They’re always on, and can always match what two of them saw |
| Rates | Made up: who sleeps when, who leaves, who can be reached, who says yes to helping |
| The real core | **Not used.** It’s arithmetic about who is next to whom |

**What the words mean**

- **Caught** counts readers whose nearest helper was watching and could match at least two pieces of a chapter at the far end, at least once in three years. **Seen** counts those chapters out of all 360 planned per home, including ones that waited.
- **Narrowed** counts readers for whom a watching second relay linked a chapter to the nearest helper’s address at least once. The original **among** column counts homes using that helper during one chapter round of about three days. It says nothing about who was online at the same moment.
- **Waits** counts chapters that cannot start because either relay stage lacks an available helper.
- **Fast** and **Friends only** are proposed settings. The earlier output labels Friends only as “private”.

### How much the assumptions matter

[The extra runs](near-ferry-limits.results.txt) use the same four seeds. Percentages pool the counts from all four runs, except **watching**, the mean share of listed relays controlled by the watcher.

- **Severity** is the fraction of planned chapters seen among readers caught at least once. On Fast this was 52.0%. It is undefined when nobody was caught.
- **Hits** counts requests linked to a neighbour by the second relay. **Alone** counts the share of those hits with no other home on that neighbour in the same hour. We assign each home an independent day of the three-day round and keep its simulated hour. On Fast, 90.6% stood alone. The watcher still sees the helper’s address.
- **Friends only** originally assumes every friend is trustworthy. In a separate run, each home independently has a 5% chance of reporting to the watcher whenever used as a friend for the entire run. The result was 4.5% of readers caught.
- **Network size** changes the watcher’s share when its six ferries are fixed. The last four rows instead add one watcher per 19 listed homes, rounded to whole ferries. Across 300 to 12,000 homes the share caught ranged from 9.7% to 12.5%. Four seeds per size cannot establish a trend.

**What it can’t tell you**

- How fast anything downloads. The eight-hour head start repeats the same availability as zero because all homes in a time zone share a waking schedule. A full day can reach another time zone.
- What a publisher’s own dock sees. On Fast you’d go straight to it, and it sees you.
- Whether a helper could match page sizes or timing to a public chapter. The model uses no real traffic, and even a single helper could learn more than it predicts.

```sh
python3 -m venv /tmp/near && /tmp/near/bin/pip install numpy==2.5.5
/tmp/near/bin/python research/near-ferry-test.py | diff research/near-ferry-pieces.results.txt -
/tmp/near/bin/python research/near-ferry-test.py --limits | diff research/near-ferry-limits.results.txt -
```

Both commands were verified with Python 3.14.6 and NumPy 2.5.5. The extra runs also matched on Python 3.15.2.

**Still to read in full.** We’ve only seen summaries of these, so [the paper](../paper/last-ferry.pdf) doesn’t cite them yet:

- [Tor’s shared random value](https://spec.torproject.org/rend-spec/shared-random.html) and [Trawling for Tor Hidden Services](https://orbilu.uni.lu/handle/10993/17181)
- One Fast Guard for Life, and [Guard Sets](https://www.petsymposium.org/popets/2015/popets-2015-0017.php)
- [OneSwarm](https://homes.cs.washington.edu/~arvind/papers/oneswarm.pdf), and [the attack on it](https://people.cs.umass.edu/~liberato/home/publication/forensic-investigation-of-the-oneswarm)
- [Spotting downloaders in Freenet](https://people.cs.umass.edu/~liberato/home/publication/statistical-detection-of-downloaders-in-freenet), and [Freenet’s reply](https://www.hyphanet.org/the-discredited-levine-2017-approach-is-still-used.html)
- [Tribler](https://arxiv.org/abs/1507.00245)
- [Hiding files on IPFS](https://arxiv.org/abs/2307.12212)
- [Erasure coding or copies](https://pmg.csail.mit.edu/pubs/IPTPS05-abstract.html)
- [The Anonymity Trilemma](https://eprint.iacr.org/2017/954)
- [Popcorn](https://www.usenix.org/conference/nsdi16/technical-sessions/presentation/gupta-trinabh)

[Distribution](proofs/Distribution.tla) models one edition on three hosts. Two hosts
must have it online before publication. One host can then go offline while a
copy remains available. Withdrawal takes effect locally when notice arrives.
An uninformed host can still share, and a private copy can remain. The model
checks all 368 reachable states. [The negative control](proofs/Distribution2.cfg)
forgets withdrawals and lets a delayed listing restore an offer. These are
protocol rules. The model assumes intact storage and does not test a deployed service.
