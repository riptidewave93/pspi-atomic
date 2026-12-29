import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

FRAMES, OUT = Path("/tmp/frames"), Path("/out")
failed = False


def check(ok, text):
    global failed
    failed |= not ok
    print(("ok: " if ok else "FAIL: ") + text)


def load(name):
    return [np.asarray(Image.open(p).convert("RGB")).astype(np.int16) for p in sorted((FRAMES / name).glob("*.png"))]


def diff(a, b):
    return np.abs(a - b)


splash = np.asarray(Image.open(FRAMES / "splash.png").convert("RGB")).astype(np.int16)
off = load("off")
seq = load("intro")
check(diff(seq[0], splash).max() <= 1, f"starts on the splash, max difference {diff(seq[0], splash).max()}")
same = [i for i in range(len(seq)) if diff(seq[i], off[i])[48:].max() == 0]
check(len(same) > 0 and len(seq) - 1 in same, "ends on the normal launcher")
end = min(i for i in same if all(j in same for j in range(i, len(seq))))
steps = [diff(a, b).mean() for a, b in zip(seq, seq[1:])]
moving = [i for i in range(end) if steps[i] > 0.02]
peak = max(steps[:end])
check(peak < 6, f"has no jump, largest step {peak:.2f} of 255 at frame {steps.index(peak) + 1}")
longest = max(b - a for a, b in zip(moving, moving[1:]))
check(longest <= 4, f"never stalls, longest still stretch {longest} frames")
print(f"{end} frames, {end / 60:.2f} s, first change at frame {moving[0] + 1}")

key, key_off = load("key"), load("key-off")
check(diff(key[-1], key_off[-1])[48:].max() == 0, "a key during the intro still moves the menu")
early = min(i for i in range(len(key)) if diff(key[i], key_off[i])[48:].max() == 0)
check(30 < early < 50, f"a key at frame 30 ends the intro by frame {early}")
check(diff(load("again")[0], off[0])[48:].max() == 0, "a restarted launcher skips the intro")
check(diff(load("bare")[0], off[0])[48:].max() == 0, "without a splash image the launcher starts normally")

font = ImageFont.load_default(14)
sheet = Image.new("RGB", (5 * 324 + 4, 3 * 218 + 4), "#181a1e")
draw = ImageDraw.Draw(sheet)
for n in range(15):
    i = round(n * end / 14)
    x, y = 4 + n % 5 * 324, 4 + n // 5 * 218
    sheet.paste(Image.fromarray(seq[i].astype(np.uint8)).resize((320, 192), Image.LANCZOS), (x, y))
    draw.text((x + 4, y + 195), f"{i / 60:.2f} s", fill="#c8ccd2", font=font)
sheet.save(OUT / "sheet.png")
sys.exit(failed)
