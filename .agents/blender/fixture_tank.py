"""The game's damage-model tooling fixture: crew are HP pools at stations.

fixture_tank.py — the synthetic trio the door's end-to-end suite runs against.

    blender --background --factory-startup \\
      --python .agents/blender/fixture_tank.py -- --dir <workdir> [--defect <name>]

Writes a whole asset under `<workdir>`, in the layout the door derives every path from:

    assets/materials/materials.blend    the canonical substance library, linked from below
    assets/materials/materials.ron      its numeric half, which the consumer contract is handed
    assets/testbed/testbed.blend        the model: a hull with a bracket, a collision proxy, a turret with a
                                        gun, two roadwheels a side on their arms, and the
                                        textured shoe its belts are made of
    assets/testbed/testbed.tank.ron     the spec sheet those nodes are declared in
    assets/testbed/testbed.livery.ron   its one paint and its number
    assets/testbed/testbed.words.ron    what its parts are called
    assets/testbed/testbed.history.ron  what is known of its one variant and its paint
    assets/testbed/testbed_*.png        one texture per colour role, so the chain has work to do

It is the smallest thing that is a TANK to every stage of the door and the build: the source pass
finds a clean source, the consumer contract finds watertight ballistic wheels and a usable collision
proxy, the texture derivation finds a colour map, a normal map and a data map to bake — one per role,
which is what makes the derivation's role, transfer and tangent laws apply to it at all — and the
game, asked how the tank stands, finds a belt that closes round the wheels and a gun its gunner can
lay. Nothing here is Tiger-shaped — the door is generic, so its fixture is a second vehicle.

The admission sheet states a nominal construction. Its sourced masses and inertias are `Derived`
from the design inputs in their notes. `Fixture` is reserved for inline Rust test data; the ordinary
door refuses it in files, including this generated sheet.

`--defect` builds the same trio with exactly one thing wrong, which is how the suite proves that a
refusal at each stage leaves the tracked glb untouched.
"""

import argparse
import os
import shutil
import sys

import bpy

#: This work tree: `<root>/.agents/blender/fixture_tank.py`.
_REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

#: A unit cube, wound outward: eight welded corners and six quads. Watertight, positive volume,
#: every directed edge once — what the consumer contract requires of a ballistic primitive.
CUBE_VERTICES = (
    (-0.5, -0.5, -0.5), (0.5, -0.5, -0.5), (0.5, 0.5, -0.5), (-0.5, 0.5, -0.5),
    (-0.5, -0.5, 0.5), (0.5, -0.5, 0.5), (0.5, 0.5, 0.5), (-0.5, 0.5, 0.5),
)
CUBE_FACES = (
    (0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7),
)

#: One face's UV corners, repeated per face: a square each, so no sampled UV triangle is collapsed.
FACE_UV = ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0))

#: The substances the wheels wear, linked out of the library — real registry keys, because the
#: consumer contract classifies a primitive by the material name the glTF carries.
SUBSTANCES = ("RHA", "MildSteel", "Flesh")

SPEC = """\
#![enable(implicit_some)]
// Nominal construction for the asset door. The sourced assembly fields state their design inputs
// and derivations; this generated sheet crosses the ordinary, non-test admission boundary.
TankSheet(versions: [1], varies: {}, shared: (
    display_name: "Testbed",
    mass: 1000.0,
    inertia_extents: (2.0, 1.0, 3.0),
    turret: (node: "Turret_Yaw", mass: (100.0, Derived("nominal cuboid design: 100 kg/m^3 density x 1 m^3 volume = 100 kg")), inertia_extents: ((1.0, 1.0, 1.0), Derived("nominal uniform one-metre cube")), traverse_gear: (left_m: (0.3, Derived("nominal turret design: the gear on its left")), up_m: (0.0, Derived("nominal turret design: the gear at the ring")), ahead_m: (0.0, Derived("nominal turret design: the gear beside the axis")))),
    gunner: (
        yaw: "Turret_Yaw",
        pitch: "Gun_Pitch",
        sight: (
            lens: (
                left_m: (0.3, Derived("nominal gun design: the lens 0.3 m left of the bore")),
                up_m: (0.05, Derived("nominal gun design: the lens 0.05 m above the bore")),
                ahead_m: (0.1, Derived("nominal gun design: the lens 0.1 m ahead of the trunnions")),
            ),
            instrument: "tzf_9b",
        ),
        requires: [Commander],
    ),
    commander: (
        field_deg: (60.0, Taste("nominal view; nobody plays this sheet")),
        eyes: (
            left_m: (0.0, Derived("nominal turret design: a hatch in the middle of its roof")),
            up_m: (2.0, Taste("nominal view; nobody plays this sheet")),
            ahead_m: (0.0, Derived("nominal turret design: a hatch in the middle of its roof")),
        ),
        requires: [],
    ),
    hull_keeps_out_db: (20.0, Unknown("nominal; nobody hears this sheet")),
    track: (
        pin_plane_x: (left: -1.0, right: 1.0),
        shoes: [(node: "Link", pin_start: "Pin_Start", pin_end: "Pin_End", mass: (4.0, Derived("nominal link design: 20 kg/m linear mass x 0.2 m length = 4 kg")))],
        substance: "RHA",
        // DERIVED from the axles `build` places: taut, the belt is 11.75 m round the wheels at rest and
        // 11.93 m with them hanging on their springs, so 59 links of 0.2 m close and stop the droop.
        link_count: 59,
        hinge_torque: 1.0,
        link_angle: (inward_deg: 40.0, outward_deg: 10.0),
        sprocket: (spin_inertia_kgm2: ((left: 4.0, right: 4.0), Derived("nominal rotating design: two 8 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 4 kg m^2")), first_shoe_rad: (left: 0.0, right: 0.0), teeth: 12, nodes: (left: "Sprocket_L", right: "Sprocket_R")),
        idler: (spin_inertia_kgm2: ((left: 4.0, right: 4.0), Derived("nominal rotating design: two 8 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 4 kg m^2")), radius: (left: 0.4, right: 0.4), nodes: (left: "Idler_L", right: "Idler_R")),
        powertrain: (
            transmission: (
                engine: (
                    idle_rpm: (600.0, Derived("nominal engine design: idles at a quarter of its rated speed")),
                    governed_rpm: (2000.0, Derived("nominal engine design: governed at five sixths of its rated speed")),
                    crank_limit_rpm: (2400.0, Unknown("provisional nominal crank ceiling; a design overspeed limit would settle it")),
                    rated_rpm: (2400.0, Derived("nominal engine design: the speed the gear speeds are quoted at")),
                    cylinders: (1, Derived("nominal engine design: one cylinder")),
                    fuel: (Petrol, Derived("nominal engine design: petrol")),
                    exhaust: (notes_hz: ((40.0, 80.0, 160.0), Derived("nominal engine design: a pipe that rings at 40 Hz and its octaves")), silenced: (false, Derived("nominal engine design: an open pipe")), nodes: ["Engine"]),
                    fans: ["Engine"],
                    torque_curve: ([(700.0, 1000.0), (2000.0, 1200.0), (2400.0, 1100.0)], Derived("nominal engine design: 1200 N m at the governor, less on either side")),
                    drag_fraction: (0.25, Derived("nominal engine design: motoring takes a quarter of peak torque mid-band")),
                    // Synthetic crank admission uses the delivered torque slope, including fuel cut.
                    inertia_kgm2: (4.0, Derived("nominal rotating design: two 8 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 4 kg m^2")),
                    clutch_capacity_nm: (1600.0, Derived("nominal clutch design: 1.33 of the 1200 N m peak")),
                ),
                gearbox: (
                    forward_speeds_kmh: ([5.0, 8.0], Derived("nominal gearbox design: 5 and 8 km/h at the rated engine speed")),
                    reverse_speeds_kmh: ([5.0], Derived("nominal gearbox design: reverse has first gear's speed")),
                    launch_gears: (2, Derived("nominal gearbox design: either of the two forward gears may start from rest")),
                    max_step: (1, Derived("nominal gearbox design: one selector event moves one gear")),
                    shift_secs: (0.3, Derived("nominal gearbox design: a shift uncouples the drive for 0.3 s")),
                ),
                sings: (WithCrank(20), Derived("nominal gearbox design: a wheel of 20 teeth on the crank's side")),
                steering: Geared(
                    radii: ([(4.0, 12.0), (6.4, 19.2)], Derived("nominal steering design: 4 m and 12 m in first gear, scaled by the gear speeds 5 and 8 km/h")),
                    reverse_radii: ([(4.0, 12.0)], Derived("nominal steering design: reverse has first gear's speed, so its radii")),
                    capacity: (1.0, Unknown("nominal testbed steering-gear rating; no yaw resistance measured, settled by a rating for a built chassis")),
                    radius_rounding_share: (0.01, Resolution("relative radius-table rounding bound: one percent")),
                    neutral_hold: None,
                ),
                brakes: (
                    rating: RatedSlope((30.0, Unknown("nominal testbed climbing grade; no physical chassis measurement, settled by a measured climbing rating for a built chassis"))),
                    static_factor: (1.5, Unknown("missing static to dynamic brake ratio; settled by measured breakaway and sliding torque")),
                ),
            ),
        ),
        suspension: (
            ride_frequency: 1.2,
            damping_ratio: 0.4,
            bump_stop: 0.1,
            engage: 0.02,
        ),
    ),
    servos: {
        "Turret_Yaw": (
            role: Yaw,
            drive: Powered(
                power: Engine(share: (0.01, Unknown("provisional nominal pump share; pump design data would settle it"))),
                stall_torque: (100.0, Unknown("provisional nominal motor N m; motor design data would settle it")),
                bearing_friction: (10.0, Unknown("provisional nominal bearing N m; bearing-drag measurements would settle it")),
                moving_inertia_kgm2: (10.0, Unknown("provisional nominal driven-frame kg m^2; the frame's mass distribution would settle it")),
                hand_rate: (1.0, Unknown("provisional nominal degrees/s; handwheel design data would settle it")),
            ),
            travel: Continuous,
            requires: [],
        ),
        "Gun_Pitch": (
            role: Pitch,
            drive: Hand(hand_rate: (1.0, Unknown("provisional nominal degrees/s; handwheel design data would settle it"))),
            travel: Limited(min: -5.0, max: 10.0),
            requires: [],
        ),
    },
    volumes: {
        "Turret": (main: true),
        "Wheel_L_Front": (external: true),
        "Wheel_L_Rear": (external: true),
        "Wheel_R_Front": (external: true),
        "Wheel_R_Rear": (external: true),
        "Driver": (crew: Driver),
        "Commander": (crew: Commander),
        "Engine": (hp: 80, function: Engine, supply: Whole),
        "Transmission": (hp: 80, function: Transmission, supply: Held),
        "Breech": (hp: 80, function: Breech, supply: Held),
    },
    compartments: {"Crew_Compartment": Crew},
    colliders: [(node: "Hull_Collider", substance: "RHA")],
    shadow_proxies: [],
    flexible: [],
    roadwheels: [
        (node: "Wheel_L_Front", arm: "Arm_L_Front", side: Left, spin_inertia_kgm2: (8.0, Derived("nominal rotating design: two 16 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 8 kg m^2")), tread: (radius: 0.5, spans: [(-0.25, 0.25)])),
        (node: "Wheel_L_Rear", arm: "Arm_L_Rear", side: Left, spin_inertia_kgm2: (8.0, Derived("nominal rotating design: two 16 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 8 kg m^2")), tread: (radius: 0.5, spans: [(-0.25, 0.25)])),
        (node: "Wheel_R_Front", arm: "Arm_R_Front", side: Right, spin_inertia_kgm2: (8.0, Derived("nominal rotating design: two 16 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 8 kg m^2")), tread: (radius: 0.5, spans: [(-0.25, 0.25)])),
        (node: "Wheel_R_Rear", arm: "Arm_R_Rear", side: Right, spin_inertia_kgm2: (8.0, Derived("nominal rotating design: two 16 kg point masses at 0.5 m from the axis; I = sum(m*r^2) = 8 kg m^2")), tread: (radius: 0.5, spans: [(-0.25, 0.25)])),
    ],
    weapons: {
        "Gun": (
            trigger: Primary,
            muzzle: "Muzzle",
            bore_length: (1.0, Derived("nominal gun design: one metre of bore")),
            gun: "kwk36_l56",
            fire_mode: Single(
                stowage: [(round: "88mm_AP", count: (1, Derived("nominal gun design: one shell")))],
                shell: (radius: (0.05, Derived("nominal gun design: a shell a tenth of a metre through")), substance: "Ammunition"),
                places: [(
                    racks: ([(on: "Turret", places: [((-0.4, 0.0, 0.0), (0.4, 0.0, 0.0))])], Derived("nominal gun design: one place, across the turret")),
                    load_secs: (3.0, Unknown("nominal; nobody loads this gun")),
                )],
            ),
            fire: [],
            load: [],
        ),
    },
    capabilities: {Drive: [Engine, Transmission]},
    drive_controls: NotRequired,
))
"""

LIVERY = """\
(
    paints: [(
        name: "Grey",
        worn: "Testbed",
        paint: (
            colour: ("#808080", Taste("livery surface appearance: a plain grey")),
            sheen: (0.1, Taste("livery surface appearance: a matte finish")),
        ),
        camouflage: None,
    )],
    unpatterned: [],
    number: (
        hand: "soviet",
        middle: (0.0, Taste("turret number: over the turret's middle")),
        foot: (0.1, Taste("turret number: low on its wall")),
        height: (0.3, Taste("turret number: large enough to read")),
        ink: ("#FFFFFF", Taste("turret number: plain white")),
        line: None,
    ),
    weathered: (0.0, Taste("weathered paint: none")),
    worn: (0.0, Taste("tank wear: none")),
    primer: ("#808080", Taste("tank wear: a plain grey")),
    dirt: (
        colour: ("#808080", Taste("tank dirt: a plain grey")),
        dust: (0.0, Taste("tank dirt: none")),
        mud: (0.0, Taste("tank dirt: none")),
        damp_albedo: (1.0, Taste("tank dirt: none to be wet")),
    ),
)
"""

# Every volume of SPEC: what a player sees of the tank is in a piece, a component within it has a part of its
# name, whose piece is its drawing.
WORDS = """\
#![enable(implicit_some)]
(
    parts: {
        "Turret": (name: "Turret", line: "Fixture", sure: 1, how: "Fixture", layers: [Armour], pieces: [["Turret"]]),
        "Wheel": (name: "Road wheel", line: "Fixture", sure: 1, how: "Fixture", layers: [Gear], pieces: [["Wheel_L_Front"], ["Wheel_L_Rear"], ["Wheel_R_Front"], ["Wheel_R_Rear"]]),
        "Link": (name: "Track link", line: "Fixture", sure: 1, how: "Fixture", layers: [Gear], pieces: [["Link"]]),
        "Driver": (name: "Driver", line: "Fixture", sure: 1, how: "Fixture", layers: [Crew], pieces: [["Driver_Inside"]]),
        "Commander": (name: "Commander", line: "Fixture", sure: 1, how: "Fixture", layers: [Crew], pieces: [["Commander_Inside"]]),
        "Engine": (name: "Engine", line: "Fixture", sure: 1, how: "Fixture", layers: [Drive], pieces: [["Engine_Inside"]]),
        "Transmission": (name: "Transmission", line: "Fixture", sure: 1, how: "Fixture", layers: [Drive], pieces: [["Transmission_Inside"]]),
        "Breech": (name: "Breech", line: "Fixture", sure: 1, how: "Fixture", layers: [Gun], pieces: [["Breech_Inside"]]),
    },
    cards: {},
)
"""

# An entry for each version of SPEC and each paint of LIVERY.
HISTORY = """\
(
    variants: {"1": (name: "Testbed", facts: (rows: [("Maker", "Fixture")], sources: ["Fixture"], photographs: []))},
    paints: {"Grey": (rows: [("Colour", "Plain grey")], sources: ["Fixture"], photographs: [])},
)
"""


def purge():
    """Empty the session, libraries first — linked datablocks are freed by their library."""
    for library in list(bpy.data.libraries):
        bpy.data.libraries.remove(library)
    for collection in (bpy.data.objects, bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for datablock in list(collection):
            collection.remove(datablock)


def cube(name, faces=CUBE_FACES, uv=False, size=(1.0, 1.0, 1.0)):
    """One box mesh datablock, a unit cube unless `size` says otherwise, optionally unwrapped a face at
    a time."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([[at * along for at, along in zip(corner, size)] for corner in CUBE_VERTICES],
                     [], list(faces))
    mesh.update()
    if uv:
        layer = mesh.uv_layers.new(name="UVMap")
        for index in range(len(mesh.loops)):
            layer.uv[index].vector = FACE_UV[index % 4]
    return mesh


def place(scene, name, mesh, location, material=None, parent=None):
    """One object at `location` in its parent's frame: a part of `mesh`, or a bare frame for `None`."""
    obj = bpy.data.objects.new(name, mesh)
    obj.location = location
    obj.parent = parent
    if material is not None:
        mesh.materials.append(material)
    scene.collection.objects.link(obj)
    return obj


def png(name, directory, colour):
    """One 8x8 PNG stored beside the blend, in the colour space its slot is read in."""
    image = bpy.data.images.new(name, 8, 8)
    image.filepath_raw = os.path.join(directory, name + ".png")
    image.file_format = "PNG"
    image.colorspace_settings.name = colour
    image.save()
    return image


def painted(name, directory):
    """A material sampling one image per ROLE — colour, direction and scalar data — because the
    derivation derives its encoder flags from the slot and the roles must not collide. The normal
    map is also what makes `D.TANGENTS` apply to this fixture's shoe.
    """
    material = bpy.data.materials.new(name)
    tree = material.node_tree
    tree.nodes.clear()
    output = tree.nodes.new("ShaderNodeOutputMaterial")
    shader = tree.nodes.new("ShaderNodeBsdfPrincipled")
    tree.links.new(shader.outputs["BSDF"], output.inputs["Surface"])

    for slot, colour, socket in (
        ("testbed_base", "sRGB", "Base Color"),
        ("testbed_rough", "Non-Color", "Roughness"),
    ):
        texture = tree.nodes.new("ShaderNodeTexImage")
        texture.image = png(slot, directory, colour)
        tree.links.new(texture.outputs["Color"], shader.inputs[socket])

    texture = tree.nodes.new("ShaderNodeTexImage")
    texture.image = png("testbed_normal", directory, "Non-Color")
    tangent_space = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(texture.outputs["Color"], tangent_space.inputs["Color"])
    tree.links.new(tangent_space.outputs["Normal"], shader.inputs["Normal"])
    return material


def write_library(path):
    """The canonical material library, BOTH halves: one datablock per substance at the path the
    source pass identifies a substance by, and the registry the door hands the consumer contract as
    `--registry` beside it.

    The registry is THIS repository's copy rather than numbers of the fixture's own: the substances
    the wheels wear are real registry keys, and a fixture with its own vocabulary would be testing
    one nothing else uses.
    """
    purge()
    donors = {bpy.data.materials.new(name) for name in SUBSTANCES}
    for material in donors:
        assert material.name in SUBSTANCES, "the donor was renamed to {}".format(material.name)
        material.use_backface_culling = True
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.data.libraries.write(path, donors, fake_user=True)
    shutil.copyfile(
        os.path.join(_REPO, "assets", "materials", "materials.ron"),
        os.path.join(os.path.dirname(path), "materials.ron"),
    )
    return path


def link(path, name):
    with bpy.data.libraries.load(path, link=True) as (_source, target):
        target.materials = [name]
    material = target.materials[0]
    assert material is not None and material.library is not None, "{} came back local".format(name)
    return material


#: The shoe: 0.2 m from pin to pin.
SHOE = (0.5, 0.2, 0.1)


def build(directory, library, defect):
    """The tank blend: an art hull, a collision proxy, a compartment round the crew, a turret and gun on their servo frames, two
    ballistic roadwheels a side on their arms between a sprocket's axle and an idler's, and the shoe,
    the one drawn part that keeps a material and textures of its own. It faces +Y, and its parts stand
    in a row along it."""
    purge()
    scene = bpy.context.window.scene
    hull = place(scene, "Hull", cube("Hull"), (0.0, 0.0, 1.0), link(library, "MildSteel"))
    # Half sunk into the rear wall: a seam runs round it, and rain drips from its foot.
    place(scene, "Bracket", cube("Bracket", size=(0.3, 0.1, 0.1)), (0.0, -0.5, 1.2), link(library, "MildSteel"))
    place(scene, "Hull_Collider", cube("Hull_Collider"), (0.0, 0.0, 1.0),
          bpy.data.materials.new("Mat_Collider"))
    place(scene, "Crew_Compartment", cube("Crew_Compartment", size=(1.5, 4.5, 1.5)), (0.0, 0.0, 1.0),
          bpy.data.materials.new("Mat_Compartment"))
    place(scene, "Center_Of_Mass", None, (0.0, 0.0, 1.0))
    # An explicit actuator frame exercises the same Powered schema as shipped construction.
    yaw = place(scene, "Turret_Yaw", None, (0.0, 0.0, 1.6))
    place(scene, "Turret", cube("Turret"), (0.0, 0.0, 0.5), link(library, "MildSteel"), yaw)
    pitch = place(scene, "Gun_Pitch", None, (0.0, 0.5, 0.5), parent=yaw)
    place(scene, "Muzzle", None, (0.0, 1.0, 0.0), parent=pitch)
    # An open shell is what the consumer contract refuses on the RAW candidate: no source law
    # measures watertightness, so this defect passes L1 and stops the chain before the encode.
    wheel_faces = CUBE_FACES[:-1] if defect == "open-wheel" else CUBE_FACES
    for side, across in (("L", -1.0), ("R", 1.0)):
        place(scene, "Sprocket_" + side, None, (across, 2.2, 0.5))
        for end, along in (("Front", 1.0), ("Rear", -1.0)):
            name = "Wheel_{}_{}".format(side, end)
            place(scene, name, cube(name, faces=wheel_faces, size=(0.5, 1.0, 1.0)),
                  (across, along, 0.0), link(library, "MildSteel"))
            # Each arm's pivot stands half a metre behind its axle and level with it.
            place(scene, "Arm_{}_{}".format(side, end), None, (across, along - 0.5, 0.0))
        place(scene, "Idler_" + side, None, (across, -2.2, 0.5))
    for name, along, matter in (("Breech", 3.75, "MildSteel"), ("Transmission", 2.5, "MildSteel"), ("Driver", 1.25, "Flesh"),
                                ("Commander", -1.25, "Flesh"), ("Engine", -2.5, "MildSteel")):
        place(scene, name, cube(name), (0.0, along, 1.0), link(library, matter))
    # The shoe the sheet lists, on its two pin markers, with the box that says how far its faces lie
    # from them.
    shoe = place(scene, "Link", cube("Link", uv=True, size=SHOE), (6.0, 0.0, 0.0),
                 painted("Mat_Link", directory))
    place(scene, "Link_Box", cube("Link_Box", size=SHOE), (0.0, 0.0, 0.0), parent=shoe)
    for name, offset in (("Pin_Start", -0.5), ("Pin_End", 0.5)):
        place(scene, name, None, (0.0, offset * SHOE[1], 0.0), parent=shoe)
    if defect == "modifier":
        hull.modifiers.new(name="Bevel", type="BEVEL")

    path = os.path.join(directory, "testbed.blend")
    for kind, text in (("tank", SPEC), ("livery", LIVERY), ("words", WORDS),
                       ("history", HISTORY)):
        with open(os.path.join(directory, "testbed.{}.ron".format(kind)), "w", encoding="utf-8") as handle:
            handle.write(text)
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return path


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(prog="fixture_tank.py", allow_abbrev=False)
    parser.add_argument("--dir", required=True, help="where the assets/ tree is written")
    parser.add_argument("--defect", default="none", choices=("none", "modifier", "open-wheel"),
                        help="build the trio with exactly one thing wrong")
    arguments = parser.parse_args(argv)

    library = write_library(
        os.path.join(arguments.dir, "assets", "materials", "materials.blend")
    )
    directory = os.path.join(arguments.dir, "assets", "testbed")
    os.makedirs(directory, exist_ok=True)
    print("FIXTURE {}".format(build(directory, library, arguments.defect)), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
