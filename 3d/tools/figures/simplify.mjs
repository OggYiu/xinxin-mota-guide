// Takes a sculpture of 1.5 million triangles and picks the few thousand that matter.
//   node simplify.mjs in.glb out.bin 16000
// out.bin: the length of a JSON header, the header, and the arrays it lists. "keep" are the triangles of the small version. It uses
// points of the big one, so whatever is worked out on the big one (its fine shape, its colour) can be looked up for the small one.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const { MeshoptSimplifier } = createRequire(process.env.MODULES ?? import.meta.url)("meshoptimizer");

const [src, dst, target] = process.argv.slice(2);
const file = readFileSync(src), length = file.readUInt32LE(12), doc = JSON.parse(file.subarray(20, 20 + length)), bin = file.subarray(28 + length);
const TYPES = { 5121: [Uint8Array, 1], 5123: [Uint16Array, 2], 5125: [Uint32Array, 4], 5126: [Float32Array, 4] }, SIZE = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };
function read(i) {
  const a = doc.accessors[i], v = doc.bufferViews[a.bufferView], [Type, bytes] = TYPES[a.componentType], n = SIZE[a.type], stride = v.byteStride ?? n * bytes, out = new Type(a.count * n);
  const at = (v.byteOffset ?? 0) + (a.byteOffset ?? 0), view = new DataView(bin.buffer, bin.byteOffset + at);
  const get = { 5121: (o) => view.getUint8(o), 5123: (o) => view.getUint16(o, true), 5125: (o) => view.getUint32(o, true), 5126: (o) => view.getFloat32(o, true) }[a.componentType];
  for (let k = 0; k < a.count; k++) for (let c = 0; c < n; c++) out[k * n + c] = get(k * stride + c * bytes);
  return out;
}
const prim = doc.meshes[0].primitives[0], pos = read(prim.attributes.POSITION), nor = read(prim.attributes.NORMAL), uv = read(prim.attributes.TEXCOORD_0), raw = Uint32Array.from(read(prim.indices));
await MeshoptSimplifier.ready;
// points that lie in the same place become one
const weld = MeshoptSimplifier.generatePositionRemap(pos, 3), all = raw.map((i) => weld[i]);
const [keep, error] = MeshoptSimplifier.simplifyWithAttributes(all, pos, 3, nor, 3, [0.35, 0.35, 0.35], null, 3 * +target, 0.05, ["Permissive"]);
const image = doc.images[doc.textures[doc.materials[prim.material].pbrMetallicRoughness.baseColorTexture.index].source], iv = doc.bufferViews[image.bufferView];
const arrays = { pos, nor, uv, all, keep, weld, picture: new Uint8Array(bin.subarray(iv.byteOffset ?? 0, (iv.byteOffset ?? 0) + iv.byteLength)) };
const head = Buffer.from(JSON.stringify(Object.entries(arrays).map(([name, a]) => [name, a.constructor.name, a.length])));
const size = Buffer.alloc(4);
size.writeUInt32LE(head.length);
writeFileSync(dst, Buffer.concat([size, head, ...Object.values(arrays).map((a) => Buffer.from(a.buffer, a.byteOffset, a.byteLength))]));
console.log(`${src}: ${raw.length / 3} -> ${keep.length / 3} triangles, off by ${(100 * error).toFixed(2)}%`);
