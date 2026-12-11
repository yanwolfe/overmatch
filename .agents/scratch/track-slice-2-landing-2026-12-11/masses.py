"""The lightest chunks of one construction and material, with their element and part. Read-only."""
import re, sys

text = open(sys.argv[1]).read()
material = int(sys.argv[2])
count = int(sys.argv[3]) if len(sys.argv) > 3 else 10
elems = re.findall(r'Element\(name: "([^"]+)", part: "([^"]+)"', text)
rows = []
for m in re.finditer(
    r"Chunk\(element: (\d+), material: (\d+), hull: \[.*?\], volume_m3: ([0-9.e-]+), "
    r"centroid: \(([^)]*)\), mass_kg: ([0-9.e-]+)\)",
    text,
):
    e, mat, vol, cen, mass = m.groups()
    if int(mat) == material:
        rows.append((float(mass), elems[int(e)][0], elems[int(e)][1], cen))
rows.sort()
for r in rows[:count]:
    print(f"{r[0]:9.2f} kg  {r[1]:24s} {r[2]:12s} centroid ({r[3]})")
print(f"{len(rows)} chunks")
