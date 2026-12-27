# How large is a reading history?

Run from the repository root with Python, uv, protoc 36.2 and flatc 26.12.11. The script pins its own Python libraries. Generated bindings live in a temporary directory.

```sh
uv run --no-project research/encodings/compare.py > /tmp/ferry-sizes.csv
diff -u research/encodings/sizes.csv /tmp/ferry-sizes.csv
FERRY_LARGE_SYNC=1 cargo test -p ferry-engine one_change_among -- --nocapture
```

[Results in bytes](sizes.csv) sum the unsealed fact batches in the [folder test](../../engine/src/ours.rs) before the edit. Each row holds a chapter fingerprint, the word `place`, slot zero, the text `123` and the same millisecond timestamp. Each group includes shape 1. The script checks every decoded field, plus a withdrawal and a Unicode device name. It also tests both sides of each partition boundary.

JSON uses Ferry's compact positional arrays. Each binary format gets two passes, one with the same hexadecimal identifiers and one with the corresponding raw bytes. CBOR uses arrays. The generated Protocol Buffers and FlatBuffers schemas use a repeated record with byte identifiers, two strings and two signed 64-bit integers. Zero slots can use defaults. No shared string pool, compression or special coding of repeated values.

For 20,000 facts, changing the identifier representation alone saves 640,000 bytes in each binary format. The raw CBOR and Protocol Buffers totals differ by just two bytes per piece. FlatBuffers spends space on offsets and alignment for direct access. This test reads every field, so it cannot establish a speed advantage for any format.

These synthetic rows represent saved places only. The totals exclude the group index, sealing, notices, file metadata and caching. They cannot predict bytes transferred for a single edit or time to first page. Measure whole-action latency, peak memory, rows touched and compatibility on mixed histories before changing a protocol. An alternative local cache must also beat indexed SQLite on the same query.

Further reading includes [Viotti and Kinderkhedia’s cross-format benchmark](https://arxiv.org/abs/2201.03051), [Kubernetes content negotiation](https://kubernetes.io/docs/reference/using-api/api-concepts/), [Meta’s Android reader workload](https://engineering.fb.com/2015/07/31/android/improving-facebook-s-performance-on-android-with-flatbuffers/) and [deterministic CBOR](https://www.rfc-editor.org/rfc/rfc8949.html#section-4.2).
