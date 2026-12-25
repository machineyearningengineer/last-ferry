# Measurements and models

| File | What it asks | Runs on |
|---|---|---|
| [`proofs/`](proofs) | Can copying, repair and syncing go wrong, in any order? | Models in TLA+ and Lean |
| [`carry.mjs`](carry.mjs) | Who replaces a missing copy when nobody’s in charge? | A pretend network |
| [`shards.mjs`](shards.mjs) | Do any 4 of 12 pieces rebuild a page, and how much safer is that than three copies? | Real arithmetic, made-up losses |
| [`near-ferry-test.py`](near-ferry-test.py) | If ferries passed things on for strangers, how often could somebody watching work out what you read? | A pretend network. [See below](#passing-things-on-for-strangers) |
| [`search.py`](search.py) | Does the real program find a name that was typed badly? | The real program, made-up titles |
| [`metal/`](metal) | What can Linux do for storing, checking and sending pages? | Linux, in a virtual machine on one Mac |
| [`pictures/`](pictures) | Which picture format is smallest when it looks the same? | Real pages from a free comic |

## Passing things on for strangers

**This is about something that isn’t built.** Today a ferry only answers people it invited, or anybody if its shelf is public. [Privacy](../docs/privacy.md) has both, kept apart.

[`near-ferry-test.py`](near-ferry-test.py) compares ways of getting a chapter from a stranger’s home through other ferries, so that nobody on the way knows both who you are and what you’re reading. [`near-ferry-test.results.txt`](near-ferry-test.results.txt) is what it printed.

| What | In this test |
|---|---|
| Homes | 4,000, made up |
| Time | Three years, ten chapters a month, average of four runs |
| Somebody watching | Runs 30 ferries, about 1 in 20 of those that pass things on. They’re always on, and can always match what two of them saw |
| Rates | Made up: who sleeps when, who leaves, who can be reached, who says yes to helping |
| The real core | **Not used.** It’s arithmetic about who is next to whom |

**What the words mean**

- **Caught:** at least once in three years, the ferry next to you was theirs, and so was the one at the far end. They know your address and the chapter.
- **Narrowed:** they know the chapter, and that you’re one of a few homes.
- **Waits:** the chapter can’t start, because every ferry you keep is asleep.
- **Fast** and **private** are the two settings. “Private” is now called “Friends only”.

**What it can’t tell you**

- How fast anything downloads. It counts waiting and sending, not speed.
- What a publisher’s own dock sees. On Fast you’d go straight to it, and it sees you.
- That “friends only” is safe. Its 0% follows from what “caught” means: only a stranger’s ferry next to you can catch you, and there isn’t one. Friends still see when you fetch and how much.
- What a real network would do. With 100 homes instead of 4,000, six watching ferries caught nearly half of all readers.

```sh
python3 -m venv /tmp/near && /tmp/near/bin/pip install numpy
/tmp/near/bin/python research/near-ferry-test.py | diff research/near-ferry-test.results.txt -
```

It takes a minute or two. Run again on 25 December 2026 with Python 3.14.6 and numpy 2.5.5, it printed exactly the saved results.
