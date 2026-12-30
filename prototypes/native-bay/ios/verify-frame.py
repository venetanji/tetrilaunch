"""Check the last Rust surface against the simulator's physical display."""
import re
import struct
import sys
from pathlib import Path

log = Path(sys.argv[1]).read_text()
if "Tetrilaunch window attached to UIKit scene" not in log:
    raise SystemExit("The renderer never attached to a visible UIKit scene")
sizes = re.findall(r"(?:Render surface|presented first frame) (\d+)x(\d+) px", log)
if not sizes:
    raise SystemExit("No render dimensions in the simulator log")
surface = tuple(map(int, sizes[-1]))
# simctl can encode the PNG in the device's native portrait orientation.
with open(sys.argv[2], "rb") as image:
    if image.read(8) != b"\x89PNG\r\n\x1a\n":
        raise SystemExit("Expected a PNG screenshot")
    image.seek(16)
    dimensions = struct.unpack(">II", image.read(8))
screen = (max(dimensions), min(dimensions))
if any(abs(actual - expected) > 1 for actual, expected in zip(surface, screen)):
    raise SystemExit(f"Landscape surface {surface} does not fill the screen {screen}")
print(f"Tetrilaunch presented a full-screen landscape frame at {surface}")
