import sys

path, name, data = sys.argv[1:]
content = open(data, "rb").read()
image = bytearray(open(path, "rb").read())
sector = int.from_bytes(image[11:13], "little")
cluster = image[13] * sector
first = (int.from_bytes(image[14:16], "little") + image[16] * int.from_bytes(image[36:40], "little")) * sector
starts = [n for n in range(2, (len(image) - first) // cluster + 2) if image[first + (n - 2) * cluster:first + (n - 2) * cluster + 512] == content[:512]]
stem, ext = name.split(".")
entry = image.find(stem.ljust(8).encode() + ext.ljust(3).encode())
own = int.from_bytes(image[entry + 20:entry + 22], "little") << 16 | int.from_bytes(image[entry + 26:entry + 28], "little")
live = next(n for n in starts if n != own)
image[entry + 20:entry + 22] = (live >> 16).to_bytes(2, "little")
image[entry + 26:entry + 28] = (live & 0xFFFF).to_bytes(2, "little")
open(path, "wb").write(image)
