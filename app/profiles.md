# Keep personal source changes separate

Use a source profile when you change Ferry’s code yourself and want to try those changes on another revision. Work in a trusted checkout with the full local history. Use Node 24.8 or later and Git with `merge-tree --write-tree --merge-base` support.

## Rebuild two changes

The [example](profile.example.json) uses two changes already in Ferry. Run these commands from the repository root. Each output directory must be new.

```sh
node app/profile.mjs app/profile.example.json ../both
node app/profile.mjs ../both/profile.lock.json ../again
cmp ../both/changes.patch ../again/changes.patch
node app/profile.mjs ../both/profile.lock.json ../keys --without catalogue.details
node app/profile.mjs ../both/profile.lock.json ../updated --onto "$(git rev-parse b253e93)"
```

The first command stages the keyboard and catalogue changes. The second recreates the same patch from the lock. The third command checks the bytes. The fourth keeps just the keyboard change. The last uses an upstream revision that already contains both changes, so its patch is empty. The lock still tracks both intentions.

## Describe your change

Copy the example. Use UTF-8 JSON with two-space indentation and a final newline. The top-level base is the revision to build on. Each change has its own original base and tip. Use full commit IDs. Keep the change ID stable across revisions. Describe the intent, origin, author, licence and expected permissions. Set upstream to local, proposed or accepted. The permissions are for human review. Building arbitrary source can give it all the access your user has.

Use requires for IDs that must be present first. Each dependency points to another entry with its own pinned commits. Use conflicts to disallow combinations. Include at least one check per change. Each check looks for literal text in a regular tracked file. Choose text that captures your intent. The tool runs these checks against each original tip, after applying it and again on the combined tree. These checks can catch lost edits. Run your behavioral tests before trusting a build.

## Review an update

Git performs three-way merges in a temporary repository with a separate index. The tool reapplies the exported patch there to verify that it reconstructs the proposed tree. The checkout, installed app and library stay untouched. Nothing is downloaded, built, installed or sent. If a dependency is missing, a merge conflicts or an intent check fails, keep the previous version. Review the conflict in a separate checkout, commit the correction and prepare a new profile.

Keep both the lock and the referenced commits. The lock covers the pinned metadata, resulting tree and patch bytes. It detects drift when replaying a trusted copy. It cannot prove authorship or grant access. A patch can contain private code. Review it before sharing. To reverse a removal, rerun the earlier lock in a new directory.
