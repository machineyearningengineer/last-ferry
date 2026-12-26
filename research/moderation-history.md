# When two copies of a group's rules disagree

Run from the repository root.

```sh
cargo build --release -p ferry
node research/moderation-history.mjs
```

Set `FERRY` to an absolute executable path to test a different build. Each
command starts a separate process with an explicit temporary library and
private data directory. The test creates its own group and removes everything
it created on exit.

The [test](moderation-history.mjs) sets a quiet policy, then takes a snapshot
of the discussion and its owner's private data. Two isolated copies of that
owner change the same policy in different ways. Each new decision adds one
file and leaves every previous decision byte for byte intact.

- Two separate readers must accept the two branches individually. A third
  reader with no prior history must reject the folder containing both. A reader
  who saw one branch must refuse to switch to the other, even at the same length.
- A reader sees three successive decisions. Omitting the middle file must
  fail even for a new reader who has no saved position.
- The old folder replaces the current one at the same path. A fresh reader
  can accept its valid first decision. A returning reader must reject the
  rollback, then accept the original complete folder when it is put back.

## Checking a new reader's first copy

Obtain the `latest` ID from the JSON returned by a trusted reader's `rules`
command. Pass that ID separately from the folder being checked.

```sh
ferry rules "$GROUP" Talk Books --expect "$ID" --json
```

The test rejects an intact older folder when it lacks that decision, accepts
the current folder, and also accepts later decisions that extend the trusted
one. A rejected first attempt must leave the reader free to open the right
branch. Changing a signed decision's preset fails verification even if the
latest decision ID is exactly the one expected.

This checks a single owner's signed policy history. It does not choose a
winner after a fork. Without a trusted ID or previously saved history,
a new reader cannot recognise an intact older folder as stale. An ID from the
same untrusted folder gives no independent assurance of freshness.

The last check moves the public folder and restores only the owner's private
`groups` and `discussion` directories into a fresh home. The original group key
must match. The restored owner signs a new decision that a returning reader
accepts against the original checkpoint. No live library is used.
