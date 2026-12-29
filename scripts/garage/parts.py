"""What of the workshop goes out, and what it wears. Places are the scene's metres: X right, Y into the building, Z up."""


def run(name, n):
    return [f"{name} {i + 1}" for i in range(n)]


# ---- the groups
BUILDING = [
    "Side wall left", "Side wall right", "Back wall", "Front wall left", "Front wall right", "Front wall above door",
    "Front gable", "Back gable", "Roof left", "Roof right", *run("Roof truss", 4), "Roof purlins", "Door lintel",
    "Workshop floor", "Rails", *run("Window", 4), "Crew door", "Back door",
    "Hall lamp", "Hall lamp flex", "Bench lamp", "Bench lamp flex", "Seat lamp", "Seat lamp head",
    "Blind behind the crew door", "Blind behind the back door", "Blind over the left wall", "Blind over the right wall",
    "Crew door lamp", "Crew door lamp head", "Work lamp left", "Work lamp left head", "Work lamp right", "Work lamp right head",
]
FURNITURE = [
    "Table crate", "Folding chair", "Folding stool", "Upturned bucket", *run("Bench crate", 2), "Plank seat",
    "Fire drum", "Coals", "Stove", "Kettle", *run("Mug", 3), *run("Boot", 2),
    "Crate by the track", "Hammer on the crate", "Spanner on the crate", *run("Fuel can", 3),
    "Workbench", "Vice", "Oil can", "Oil tin", "Hammer", "Spanner", "Pipe wrench", "Toolbox", "Crowbar", "Tray of bolts",
    "Tool board", "Hacksaw", "Pipe wrench on the board", *run("Spanner on the board", 3), "Hammer on the board",
    "Crowbar on the board", "Hacksaw on the board 2", "Drill bench", "Pillar drill", "Stool",
    "Shelf", *run("Tin on the shelf", 8), *run("Crate", 3), *run("Oil drum", 4), *run("Tyre", 3), "Bucket", "Broom",
    "Blanket", *run("Shell", 8), "Chain hoist", "Chains on the wall",
]
GROUPS = {"building": BUILDING, "furniture": FURNITURE}
SHIPS = ["building"]        # the furniture stays behind: the room is built without it first
# ---- where each thing that goes out hangs or stands: the game does not draw a side the eye is past. The floor is always there.
# A loose piece of TIMBER that lies on a slope of the roof goes with that slope: a rafter, a purlin
SIDES = {
    "left": ["Side wall left", "Window 1", "Window 2", "Crew door", "Blind behind the crew door", "Crew door lamp", "Crew door lamp head"],
    "right": ["Side wall right", "Window 3", "Window 4"],
    "back": ["Back wall", "Back gable", "Back door", "Blind behind the back door"],
    "front": ["Front wall left", "Front wall right", "Front wall above door", "Front gable", "Door lintel"],
    "left-slope": ["Roof left", "Blind over the left wall"],
    "right-slope": ["Roof right", "Blind over the right wall"],
    "ties": [*run("Roof truss", 4), "Roof purlins", "Hall lamp", "Hall lamp flex", "Bench lamp", "Bench lamp flex", "Seat lamp", "Seat lamp head"],
    "floor": ["Workshop floor", "Rails", "Work lamp left", "Work lamp left head", "Work lamp right", "Work lamp right head"],
}
TIMBER = [*run("Roof truss", 4), "Roof purlins"]


def side(name):
    return next(s for s, names in SIDES.items() if name in names)


# ---- what stays behind, and why
LEFT_OUT = {
    "Door leaf left": "outside, all but unseen", "Door leaf right": "outside, all but unseen",
    "Door stop left": "outside", "Door stop right": "outside",
    "Door lamp": "outside, never seen", "Door lamp head": "outside, never seen",
    "Yard work lamp": "outside, never seen", "Yard work lamp head": "outside, never seen",
    "Ladder": "leans on the Tiger", "Jacket on the hull": "lies on the Tiger",
    "Mud off the tracks": "lies round the Tiger's belts",
    "Fire light": "burns in the fire drum: a lamp of room.ron again when the furniture ships",
}
LEFT_OUT_COLLECTIONS = {"Yard": "yard_bake.py paints it", "Tank": "the game brings the tank"}

# ---- dark boards the exporter adds on the walls' outer faces, so no slit round a side door or under the roof looks out: corners
BLINDS = {
    "Blind behind the crew door": [(-4.71, 3.4, 0), (-4.71, 4.6, 0), (-4.71, 4.6, 2.15), (-4.71, 3.4, 2.15)],
    "Blind over the left wall": [(-4.71, .3, 4.36), (-4.71, 14, 4.36), (-4.71, 14, 4.46), (-4.71, .3, 4.46)],
    "Blind over the right wall": [(5.61, 14, 4.36), (5.61, .3, 4.36), (5.61, .3, 4.46), (5.61, 14, 4.46)],
    "Blind behind the back door": [(4.05, 14.31, 0), (2.85, 14.31, 0), (2.85, 14.31, 2.15), (4.05, 14.31, 2.15)],
}

# ---- what is cut away before anything else: (axis, keep from, keep to)
HALL = [(0, -4.70, 5.60), (1, 0.30, 14.0)]       # out to the side walls' outer faces, where the roof meets them
CUT_AWAY = {"Roof left": HALL, "Roof right": HALL, "Rails": [(1, 0.0, 99)],
            "Work lamp left": [(0, -4.30, 99)], "Work lamp right": [(0, -99, 5.20)]}      # their cables, at the wall

# ---- the scene's materials -> what the game sees.
# A pack's name: the game binds that pack; the UV counts its repeats and the vertex colour tints it.
# Any other name: the material is whole in room.glb.
PACKS = {           # its maps under assets/, up to `_diff.ktx2`, and the metres of one repeat, by the pack's own published size
    "whitewashed_brick": ("garage/whitewashed_brick/whitewashed_brick", 2.15),
    "concrete_floor_damaged_01": ("garage/concrete_floor_damaged_01/concrete_floor_damaged_01", 5.0),
    "dark_planks": ("constructions/dark_planks/dark_planks", 2.0),
}
WEARS = {
    "Brick inside, old whitewash": "whitewashed_brick", "Brick outside": "whitewashed_brick",
    "Workshop floor": "concrete_floor_damaged_01",
    "Roof timber": "dark_planks", "Roof boards": "dark_planks", "Bench planks": "dark_planks",
    "Door planks": "dark_planks", "Crate wood": "dark_planks",
    "Old steel": "steel", "Rail steel": "steel", "Chain": "steel",
    "Green-grey paint": "painted", "Lamp enamel outside": "painted", "Lamp enamel inside": "painted",
    "Chipped enamel": "painted", "Shell steel": "painted", "Black rubber cable": "painted", "Boot leather": "painted",
    "Dented aluminium": "metal", "Brass": "metal",
    "Dirt in the rail groove": "matte", "Stone": "matte", "Rope": "matte", "Blanket": "matte", "Boot sole": "matte",
    "Blind": "matte",
    "Roof tiles": "matte",      # outside, never seen: only their shadow
    "Dirty window glass": "pane",
    "Bulb": "bulb", "Lit lamp glass": "lit_glass", "Stove flame": "flame", "Coals": "ember",
}
SURFACE = {         # roughness, metalness: the scene's own, averaged over what shares the material
    "steel": (.65, .45), "painted": (.45, 0), "metal": (.48, .85), "matte": (.9, 0), "pane": (.22, 0),
}
GLOWS = ("bulb", "lit_glass", "flame", "ember")     # emissive in room.glb, at 1; room.ron's `glow` says how bright
LET_THROUGH = ("pane",)     # emissive too, by what stands behind them, over a colour of their own
PROPS = "props"     # every downloaded model, on one picture

# ---- stains: how far apart the cuts lie that carry them, metres
CUTS = {
    "Brick inside, old whitewash": .25, "Workshop floor": .17, "Roof boards": .5, "Roof timber": .5,
}

# ---- triangles wanted, by mesh; every copy of a model shares one
SIMPLER = {
    "oil_tin": 240, "small_oil_can_01": 500, "wooden_broom": 450, "wooden_bucket_02": 520, "wooden_crate_01": 480,
    "old_tyre": 560, "barrel_03": 460, "metal_jerrycan_green": 640, "barrel_stove": 900, "folding_wooden_stool": 480,
    "cross_pein_hammer": 130, "combination_wrench": 110, "old_drill_press": 1500, "metal_toolbox": 640,
    "wooden_stool_01": 460, "pipe_wrench": 280, "rusted_hacksaw": 240, "bench_vice_01": 640, "crowbar_01": 90,
    "hanging_industrial_lamp": 1900,
    "Chain hoist": 4200, "Chains on the wall": 1900, "Coals": 520, "Blanket": 420, "Shell 1": 340, "Kettle": 700,
    "Stove": 420, "Mug 1": 150, "Mug 2": 150, "Mug 3": 150, "Tray of bolts": 420, "Boot 1": 420,
    "Work lamp left": 260, "Work lamp right": 260,
}

# ---- share of the full lightmap detail a thing gets, 1 where nothing is said
DETAIL = {
    "Roof left": .6, "Roof right": .6, "Roof purlins": .5, **{n: .5 for n in run("Roof truss", 4)},
    **{n: .5 for n in run("Window", 4)}, "Chain hoist": .35, "Chains on the wall": .35, "Tray of bolts": .4,
    "Hall lamp": .5, "Bench lamp": .5,
}
