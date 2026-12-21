"""Bundle a compact outline map from Natural Earth 1:110m (public domain)."""

import json
from pathlib import Path
from urllib.request import urlopen

BASE = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/"
LAYERS = [
    ("L", "ne_110m_land"),
    ("W", "ne_110m_lakes"),
    ("B", "ne_110m_admin_0_boundary_lines_land"),
]


def coordinates(points):
    compact = []
    for lon, lat in points:
        point = f"{lon:.2f},{lat:.2f}"
        if not compact or compact[-1] != point:
            compact.append(point)
    return " ".join(compact)


def features(kind, geometry):
    shape = geometry["coordinates"]
    geometry_type = geometry["type"]
    if geometry_type in ("Polygon", "LineString"):
        shape = [shape]
    for item in shape:
        if kind == "B":
            yield f"B {coordinates(item)}"
        else:
            yield kind + " " + "|".join(coordinates(ring) for ring in item)


def main():
    lines = ["# Natural Earth v5.1.2 • 1:110m land, lakes, and country outlines"]
    for kind, name in LAYERS:
        with urlopen(f"{BASE}{name}.geojson", timeout=30) as response:
            data = json.load(response)
        for feature in data["features"]:
            lines.extend(features(kind, feature["geometry"]))
    destination = Path(__file__).resolve().parents[1] / "assets" / "world.txt"
    destination.parent.mkdir(exist_ok=True)
    destination.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
