"""Blender's AgX as the table Bevy's `Tonemapping::AgX` reads: the approved pictures went through it, and Bevy's own table
is another AgX, some 6 steps of 255 off on the average and paler. Runs in Blender's Python."""
import os
import numpy as np

# How `applyAgXLog` finds its place in the table, bevy_core_pipeline 0.20.1 `tonemapping.wesl`: linear Rec.709 through INSET,
# then stops over or under middle grey, LOW at the first texel and HIGH at the last.
SIDE, GREY, LOW, HIGH = 32, .18, -10.0, 6.5
INSET = np.array([(.84247906, .0784336, .07922375), (.04232824, .87846864, .07916613), (.04237565, .0784336, .87914297)])


def blender(rgb):
    """Linear Rec.709 as Blender's sRGB display shows it under its AgX view: 0 to 1, encoded."""
    import bpy
    import PyOpenColorIO as ocio
    folder = bpy.utils.system_resource("DATAFILES", path="colormanagement")
    config = ocio.Config.CreateFromFile(os.path.join(folder, "config.ocio"))
    view = ocio.DisplayViewTransform(src="Linear Rec.709", display="sRGB", view="AgX")
    out = np.array(rgb, np.float32).reshape(-1, 3)
    config.getProcessor(view).getDefaultCPUProcessor().applyRGB(out)
    return np.clip(out, 0, 1).reshape(np.shape(rgb))


def table(srgb_to_linear):
    """Indexed blue, green, red; linear light, which the screen encodes."""
    q = GREY * 2 ** np.linspace(LOW, HIGH, SIDE)
    b, g, r = np.meshgrid(q, q, q, indexing="ij")
    seen = np.stack([r, g, b], -1) @ np.linalg.inv(INSET).T
    return srgb_to_linear(blender(np.maximum(seen, 0)))
