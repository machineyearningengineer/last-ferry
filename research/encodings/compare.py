# /// script
# dependencies = ["cbor2==6.3.0", "flatbuffers==26.12.11", "protobuf==7.37.1"]
# ///
"""Compare unsealed fact payload sizes. Run with uv, flatc and protoc."""
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import cbor2
import flatbuffers


def bindings(folder):
    # One batch per piece, with the same explicit shape number as Ferry.
    proto = folder / "history.proto"
    proto.write_text('''syntax = "proto3";
message Fact { bytes about=1; string what=2; int64 spot=3; string value=4; int64 at=5; }
message History { uint32 shape=1; repeated Fact facts=2; }
''')
    fbs = folder / "history.fbs"
    fbs.write_text('''table Fact { about:[ubyte]; what:string; spot:long; value:string; at:long; }
table History { shape:uint; facts:[Fact]; }
root_type History;
''')
    subprocess.run(["protoc", "-I.", "--python_out=.", proto.name], cwd=folder, check=True)
    subprocess.run(["flatc", "--python", "--gen-object-api", fbs.name], cwd=folder, check=True)
    sys.path.insert(0, str(folder))
    import history_pb2
    import Fact
    import History
    return history_pb2, Fact, History


def protobuf(rows):
    message = pb.History(shape=1)
    for key, kind, spot, value, at in rows:
        message.facts.add(about=key, what=kind, spot=spot, value=value, at=at)
    payload = message.SerializeToString()
    copy = pb.History.FromString(payload)
    assert copy.shape == 1
    assert [[f.about, f.what, f.spot, f.value, f.at] for f in copy.facts] == rows
    return len(payload)


def flat(rows):
    batch = History.HistoryT()
    batch.shape, batch.facts = 1, []
    for row in rows:
        f = Fact.FactT()
        f.about, f.what, f.spot, f.value, f.at = row
        batch.facts.append(f)
    builder = flatbuffers.Builder(1024)
    builder.Finish(batch.Pack(builder))
    payload = builder.Output()
    copy = History.HistoryT.InitFromObj(History.History.GetRootAs(payload))
    assert copy.shape == 1
    assert [[bytes(f.about), f.what.decode(), f.spot, f.value.decode(), f.at]
            for f in copy.facts] == rows
    return len(payload)


def sizes(rows):
    text = [1, [[key.hex(), *fields] for key, *fields in rows]]
    compact = json.dumps(text, separators=(",", ":"), ensure_ascii=False).encode()
    assert json.loads(compact) == text
    result = [len(compact)]
    for binary in (False, True):
        data = rows if binary else [[key.hex().encode(), *fields] for key, *fields in rows]
        batch = [1, data] if binary else text
        encoded = cbor2.dumps(batch)
        assert cbor2.loads(encoded) == batch
        result.extend([len(encoded), protobuf(data), flat(data)])
    return result


def pieces(count):
    # Mirror engine/src/ours.rs, including the two partition boundaries.
    rows = sorted([hashlib.sha256(i.to_bytes(4, "little")).digest(), "place", 0, "123",
                   1_800_000_000_000] for i in range(count))
    shift = 8 if count <= 256 else 4 if count <= 8192 else 0
    return [list(part) for _, part in itertools.groupby(rows, lambda row: row[0][0] >> shift)]


with tempfile.TemporaryDirectory() as tmp:
    pb, Fact, History = bindings(Path(tmp))
    sizes([[bytes(32), "mark", 7, "", 1], [bytes(16), "name", 0, "海", 2]])
    print("facts,pieces,json,cbor_hex,proto_hex,flat_hex,cbor_raw,proto_raw,flat_raw")
    for n in (1, 256, 257, 8192, 8193, 20000):
        parts = pieces(n)
        totals = map(sum, zip(*(sizes(part) for part in parts)))
        print(n, len(parts), *totals, sep=",")
