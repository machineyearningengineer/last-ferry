"""Generate two tiny PNGs and local comic archives. No downloads or real books."""
from pathlib import Path
from struct import pack
from subprocess import run
from sys import argv
from zlib import compress, crc32

root = Path(argv[1])
def png(colour):
    def chunk(name, data):
        return pack(">I", len(data)) + name + data + pack(">I", crc32(name + data))
    header = pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", compress(b"\0" + colour)) + chunk(b"IEND", b""))

def rar(name, entries, solid=False):
    # A RAR 4 file in store mode. Each header has its own low 16 bits of CRC32.
    def block(kind, flags, fields):
        body = pack("<BHH", kind, flags, len(fields) + 7) + fields
        return pack("<H", crc32(body) & 65535) + body
    with (root / name).open("wb") as archive:
        archive.write(b"Rar!\x1a\x07\x00" + block(0x73, 8 if solid else 0, bytes(6)))
        for index, (path, data) in enumerate(entries):
            title = path.encode()
            fields = pack("<IIBIIBBHI", len(data), len(data), 3, crc32(data), 0, 20, 0x30, len(title), 0o100644)
            archive.write(block(0x74, 0x8010 if solid and index else 0x8000, fields + title) + data)
        archive.write(block(0x7b, 0, b""))

def rar5(name, entries):
    # RAR 5 uses variable-length unsigned fields and a full CRC on each header.
    def vint(n):
        return bytes([n]) if n < 128 else bytes([(n & 127) | 128]) + vint(n >> 7)
    def header(fields):
        body = vint(len(fields)) + fields
        return pack("<I", crc32(body)) + body
    with (root / name).open("wb") as archive:
        archive.write(b"Rar!\x1a\x07\x01\x00" + header(bytes([1, 0, 0])))
        for path, data in entries:
            title = path.encode()
            fields = bytes([2, 2]) + vint(len(data)) + vint(4) + vint(len(data)) + vint(0o100644)
            fields += pack("<I", crc32(data)) + bytes([0, 1]) + vint(len(title)) + title
            archive.write(header(fields) + data)
        archive.write(header(bytes([5, 0, 0])))

red, blue = png(b"\xff\0\0"), png(b"\0\0\xff")
entries = [("10.png", blue), ("2.png", red), ("note.txt", b"skip me")]
for name, data in entries:
    (root / name).write_bytes(data)
rar("Night.CBR", entries)
rar("Solid.cbr", entries, solid=True)
rar5("Dusk.cbr", entries)
rar("Traversal.cbr", [("ok.png", red), ("../escaped.png", blue)])
rar("Damaged.cbr", [("ok.png", red), ("2.png", b"not a picture")])
rar("TooMany.cbr", [(f"{i}.png", red) for i in range(501)])
rar("Empty.cbr", [("note.txt", b"words")])
rar("Duplicate.cbr", [("1.png", red), ("1.png", blue)])
(root / "BadCRC.cbr").write_bytes((root / "Night.CBR").read_bytes().replace(blue, red))
(root / "Link.png").symlink_to(root / "2.png")
for name, paths in [("Day.cb7", ["10.png", "2.png", "note.txt"]), ("Linked.cb7", ["2.png", "Link.png"])]:
    run(["/usr/bin/tar", "--format", "7zip", "-cf", name, *paths], cwd=root, check=True)
(root / "Wrong.cbr").write_bytes((root / "Day.cb7").read_bytes())
with (root / "Large.cb7").open("wb") as file:
    file.truncate(128 * 1024 * 1024 + 1)
