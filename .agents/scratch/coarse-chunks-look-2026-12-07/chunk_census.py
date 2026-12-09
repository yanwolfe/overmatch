"""Each house_1 bake's chunks by spec part (the game's destruction model, game state only).

python3 chunk_census.py <bake.construction.ron>...  > chunk-census.txt

Walls are the Brick elements (piers, sills, lintels, gables), plates the `wall_plate` elements and
roof the `roof` boards. Per part: chunks, mean and median mass (kg) and mean volume (L), each chunk's
mass as the bake wrote it (volume x the material's density); the edge of a cube of the mean volume
(m). Buried foundation chunks count with the walls."""
import re
import statistics
import sys

ELEMENT = re.compile(r'Element\(name: "([^"]+)", part: "([a-z_]+)", component: \d+, material: (\d+)')
CHUNK = re.compile(r'Chunk\(element: (\d+), material: \d+, hull: \[.*?\], volume_m3: ([0-9.e-]+), '
                   r'centroid: \([^)]*\), mass_kg: ([0-9.e-]+)\)')

for path in sys.argv[1:]:
    text = open(path).read()
    elements = ELEMENT.findall(text)
    groups = {}
    for element, volume, mass in CHUNK.findall(text):
        _, part, material = elements[int(element)]
        group = 'walls' if material == '0' else 'plates' if part == 'wall_plate' else part
        groups.setdefault(group, []).append((float(volume), float(mass)))
    total = sum(len(v) for v in groups.values())
    print(f'== {path}: {len(elements)} elements, {total} chunks, {len(text.encode())} bytes')
    for group in ('walls', 'plates', 'roof'):
        rows = groups[group]
        masses = [m for _, m in rows]
        volume = statistics.mean(v for v, _ in rows)
        print(f'  {group}: {len(rows)} chunks, mass mean {statistics.mean(masses):.1f} kg, '
              f'median {statistics.median(masses):.1f} kg, max {max(masses):.1f} kg; '
              f'volume mean {volume * 1e3:.2f} L (cube edge {volume ** (1 / 3):.3f} m)')
