import re
import struct
import sys
import time

BUTTONS = {
    "cross": 304, "circle": 305, "triangle": 307, "square": 308,
    "l": 310, "r": 311, "l2": 312, "r2": 313,
    "select": 314, "start": 315, "home": 316,
    "up": 544, "down": 545, "left": 546, "right": 547,
}

steps = []
for arg in sys.argv[1:]:
    if re.fullmatch(r"[0-9.]+", arg):
        steps.append(([], float(arg)))
        continue
    names, _, hold = arg.partition(":")
    steps.append(([BUTTONS[name] for name in names.split("+")], float(hold or 0.08)))

devices = open("/proc/bus/input/devices").read().split("\n\n")
pad = next(d for d in devices if 'Name="PS3 Controller"' in d)
node = open("/dev/input/" + re.search(r"event\d+", pad)[0], "wb", buffering=0)


def send(codes, value):
    for code in codes:
        node.write(struct.pack("qqHHi", 0, 0, 1, code, value))
    node.write(struct.pack("qqHHi", 0, 0, 0, 0, 0))


for codes, seconds in steps:
    try:
        send(codes, 1)
        time.sleep(seconds)
    finally:
        send(codes, 0)
    time.sleep(0.15)
