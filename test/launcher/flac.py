#!/usr/bin/env python3
# Writes a FLAC file with tags and no sound: flac.py FILE SECONDS [COVER.png] [KEY=VALUE ...]
import struct, sys
path, seconds, *rest = sys.argv[1:]
tags = [r for r in rest if "=" in r]
def block(kind, data, last=False):
    return bytes([kind | (last << 7)]) + len(data).to_bytes(3, "big") + data
info = struct.pack(">HH", 4096, 4096) + bytes(6) + ((44100 << 44) | (1 << 41) | (15 << 36) | int(seconds) * 44100).to_bytes(8, "big") + bytes(16)
text = struct.pack("<I", 4) + b"test" + struct.pack("<I", len(tags)) + b"".join(struct.pack("<I", len(t.encode())) + t.encode() for t in tags)
out = b"fLaC" + block(0, info)
for cover in (r for r in rest if "=" not in r):
    data = open(cover, "rb").read()
    out += block(6, struct.pack(">II", 3, 9) + b"image/png" + struct.pack(">IIIIII", 0, 0, 0, 0, 0, len(data)) + data)
open(path, "wb").write(out + block(4, text, True))
