"""Side-by-side picture of a screen: the old app on the left, the Rust app on the right (same method as
docs/plan/v6/ui-parity/driver/compose.py, but the Rust picture comes from `cargo xtask e2e --suite layout_parity`
(target/parity/rust/<id>.<theme>.png) and the result goes to docs/plan/v6/ui-parity-fix/evidence/<id>.<theme>.jpg).

Usage (from the repository root, with PIL available): python3 docs/plan/v6/ui-parity-fix/driver/compose.py s-com-05 [s-com-01 ...]
"""
import os
import sys

from PIL import Image, ImageDraw

# Folders are found from this file's place, so the script runs from anywhere
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
OLD = os.path.join(ROOT, "docs", "old_screenshot")
RUST = os.path.join(ROOT, "target", "parity", "rust")
OUT = os.path.join(HERE, "..", "evidence")


def fit(image, max_w=760, max_h=560):
    # Never enlarge: a small window stays small, a big one is scaled down to fit the sheet
    scale = min(max_w / image.width, max_h / image.height, 1.0)
    return image.resize((max(1, int(image.width * scale)), max(1, int(image.height * scale))))


def compose(screen, theme):
    old_path = os.path.join(OLD, f"{screen}.{theme}.png")
    rust_path = os.path.join(RUST, f"{screen}.{theme}.png")
    # A missing picture is said on the sheet, not skipped silently
    if not (os.path.exists(old_path) and os.path.exists(rust_path)):
        print(f"{screen}.{theme}: missing {'old' if not os.path.exists(old_path) else 'rust'} picture")
        return
    old = Image.open(old_path).convert("RGB")
    rust = Image.open(rust_path).convert("RGB")
    a, b = fit(old), fit(rust)
    sheet = Image.new("RGB", (a.width + b.width + 30, max(a.height, b.height) + 24), (90, 90, 90))
    sheet.paste(a, (5, 20))
    sheet.paste(b, (a.width + 25, 20))
    draw = ImageDraw.Draw(sheet)
    draw.text((5, 4), f"OLD {old.size}", fill=(255, 255, 255))
    draw.text((a.width + 25, 4), f"RUST {rust.size}", fill=(255, 255, 255))
    os.makedirs(OUT, exist_ok=True)
    sheet.save(os.path.join(OUT, f"{screen}.{theme}.jpg"), quality=88)
    print(f"{screen}.{theme}: old {old.size} rust {rust.size}")


for screen in sys.argv[1:]:
    for theme in ("dark", "light"):
        compose(screen, theme)
