"""How open each point of a mesh is to the light around it, baked by Blender. Also run on its own for the figures:
blender -b --factory-startup --python bake.py -- meshes.npz out.npz      (arrays pos_<name> and tri_<name> in, open_<name> out)
"""
import sys

import numpy as np


def openness(meshes, ground, done, samples=96):
    """meshes: name -> (points, triangles). ground(name): whether it stands on a floor. done(name, values) gets the result."""
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = True
        s.cycles.device = "GPU"
    except TypeError:
        pass  # no Metal here: the processor does it
    s.cycles.samples, s.cycles.use_adaptive_sampling = samples, False
    s.cycles.max_bounces = s.cycles.diffuse_bounces = 2
    s.render.bake.target = "VERTEX_COLORS"
    s.world = bpy.data.worlds.new("w")
    s.world.use_nodes = True
    s.world.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    mat = bpy.data.materials.new("m")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    d, o = nt.nodes.new("ShaderNodeBsdfDiffuse"), nt.nodes.new("ShaderNodeOutputMaterial")
    d.inputs["Color"].default_value = (0.45, 0.45, 0.45, 1)
    nt.links.new(d.outputs[0], o.inputs["Surface"])

    def add(name, pos, tri, at):
        co = (np.asarray(pos) + at).astype(np.float32)
        co = np.stack([co[:, 0], -co[:, 2], co[:, 1]], 1)
        me = bpy.data.meshes.new(name)
        me.vertices.add(len(co))
        me.vertices.foreach_set("co", co.ravel())
        me.loops.add(tri.size)
        me.loops.foreach_set("vertex_index", tri.astype(np.int32).ravel())
        me.polygons.add(len(tri))
        me.polygons.foreach_set("loop_start", np.arange(0, tri.size, 3, dtype=np.int32))
        me.update(calc_edges=True)
        me.polygons.foreach_set("use_smooth", np.ones(len(tri), bool))
        ob = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(ob)
        me.materials.append(mat)
        return ob

    todo = []
    for i, (name, (pos, tri)) in enumerate(meshes.items()):  # far apart, each on a floor of its own
        at = np.array([12.0 * (i % 8), 0, 12.0 * (i // 8)])
        ob = add(name, pos, tri, at)
        ob.data.color_attributes.active_color = ob.data.color_attributes.new("bake", "FLOAT_COLOR", "POINT")
        if ground(name):
            g = 2.5
            add(name + "_ground", np.array([[-g, -0.002, -g], [g, -0.002, -g], [g, -0.002, g], [-g, -0.002, g]]), np.array([[0, 2, 1], [0, 3, 2]]), at)
        todo.append((name, ob, len(pos), tri))
    for _, ob, _, _ in todo:
        ob.select_set(True)
        bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, target="VERTEX_COLORS")
    for name, ob, n, tri in todo:
        buf = np.zeros(n * 4, np.float32)
        ob.data.color_attributes["bake"].data.foreach_get("color", buf)
        v = buf.reshape(-1, 4)[:, :3].mean(1).astype(float)
        e = np.concatenate([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
        acc, cnt = v.copy(), np.ones(n)
        np.add.at(acc, e[:, 0], v[e[:, 1]])
        np.add.at(cnt, e[:, 0], 1)
        done(name, np.clip(acc / cnt, 0, 1))


if __name__ == "__main__":
    src, dst = sys.argv[sys.argv.index("--") + 1:][:2]
    z, out = np.load(src), {}
    openness({k[4:]: (z[k], z["tri_" + k[4:]]) for k in z.files if k.startswith("pos_")}, ground=lambda n: True, done=lambda n, v: out.__setitem__("open_" + n, v))
    np.savez(dst, **out)
