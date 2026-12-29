// Takes out the triangles nobody would miss and packs the rest with meshopt, so that the page loads and runs quickly.
//   MODULES=<a package.json next to a node_modules with meshoptimizer> node tools/pack.mjs [--off 0.003] models/*.glb
// off: how far the surface, and the lines on it, may move, in tiles. A tile is about 120 pixels wide.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const { MeshoptEncoder, MeshoptSimplifier } = createRequire(process.env.MODULES ?? import.meta.url)("meshoptimizer");
const EXT = "EXT_meshopt_compression";
const TYPES = { 5120: Int8Array, 5121: Uint8Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array };
await Promise.all([MeshoptEncoder.ready, MeshoptSimplifier.ready]);
const files = process.argv.slice(2), off = files[0] === "--off" ? +files.splice(0, 2)[1] : 0.003;
/** What has to stay as it is besides the shape, and how strictly. The dark joints between stones are what goes wrong first. */
const CARE = [["_LINE", [1, 0.2]], ["_MAT", [3, 0, 0, 0.02]], ["_MORE", [1, 0.02, 0.02, 0.02]], ["_GRAD", [0.05, 0.05, 0.05, 0.2]], ["NORMAL", [0.05, 0.05, 0.05]]];

/** Keeps `bits` of a float's mantissa. Zeros in the rest are what makes it compress. */
function trim(bytes, bits) {
  const v = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4), drop = 23 - bits, mask = ~((1 << drop) - 1), half = 1 << (drop - 1);
  for (let i = 0; i < v.length; i++) v[i] = (v[i] & 0x7f800000) === 0 ? 0 : (v[i] + half) & mask;
}

/** Leaves out points as long as nothing gets further away than `off`. read(name): the numbers of an attribute, one after the other. */
function simplify(index, read) {
  if (!off) return index;
  const pos = read("POSITION"), n = pos.length / 3, scale = MeshoptSimplifier.getScale(pos, 3), columns = CARE.flatMap(([name, weights]) => { const v = read(name); return weights.map((w, c) => [v, weights.length, c, w / scale]); }), all = new Float32Array(n * columns.length);
  columns.forEach(([v, wide, c], k) => { for (let i = 0; i < n; i++) all[i * columns.length + k] = v[i * wide + c]; });
  return MeshoptSimplifier.simplifyWithAttributes(index, pos, 3, all, columns.length, columns.map((c) => c[3]), null, 0, off, ["ErrorAbsolute"])[0];
}

function pack(file) {
  const src = readFileSync(file), jsonLength = src.readUInt32LE(12), doc = JSON.parse(src.subarray(20, 20 + jsonLength).toString());
  if (doc.extensionsUsed?.includes(EXT)) return console.log(`${file} is already packed`);
  const bin = src.subarray(28 + jsonLength), out = [];
  let size = 0, plain = 0, before = 0, after = 0;
  const put = (bytes) => {
    const pad = -bytes.byteLength & 3;
    out.push(bytes, Buffer.alloc(pad));
    size += bytes.byteLength + pad;
  };
  const store = (accessor, bytes, count, stride, mode) => {
    const packed = MeshoptEncoder.encodeGltfBuffer(bytes, count, stride, mode), view = doc.bufferViews[accessor.bufferView];
    doc.bufferViews[accessor.bufferView] = {
      buffer: 1, byteOffset: plain, byteLength: bytes.byteLength, target: view.target, ...(mode === "ATTRIBUTES" ? { byteStride: stride } : {}),
      extensions: { [EXT]: { buffer: 0, byteOffset: size, byteLength: packed.byteLength, byteStride: stride, count, mode } },
    };
    plain += bytes.byteLength;
    put(Buffer.from(packed));
  };
  for (const { primitives } of doc.meshes) for (const prim of primitives) {
    const at = (a) => (doc.bufferViews[a.bufferView].byteOffset ?? 0) + (a.byteOffset ?? 0), ix = doc.accessors[prim.indices], wide = TYPES[ix.componentType].BYTES_PER_ELEMENT;
    let index = Uint32Array.from(new TYPES[ix.componentType](bin.buffer.slice(bin.byteOffset + at(ix), bin.byteOffset + at(ix) + ix.count * wide)));
    before += index.length / 3;
    index = simplify(index, (name) => {
      const a = doc.accessors[prim.attributes[name]], Type = TYPES[a.componentType], n = +a.type.at(-1), stride = doc.bufferViews[a.bufferView].byteStride, get = new Float32Array(a.count * n), most = { 5120: 127, 5121: 255 }[a.componentType] ?? 1;
      for (let i = 0; i < a.count; i++) { const from = bin.byteOffset + at(a) + i * stride, row = new Type(bin.buffer.slice(from, from + n * Type.BYTES_PER_ELEMENT)); for (let c = 0; c < n; c++) get[i * n + c] = row[c] / most; }
      return get;
    });
    after += (ix.count = index.length) / 3;
    const [remap, unique] = MeshoptEncoder.reorderMesh(index, true, true);  // also renumbers `index`
    for (const [name, id] of Object.entries(prim.attributes)) {
      const a = doc.accessors[id], stride = doc.bufferViews[a.bufferView].byteStride, from = bin.subarray(at(a), at(a) + a.count * stride), to = new Uint8Array(unique * stride);
      for (let i = 0; i < a.count; i++) if (remap[i] !== 0xffffffff) to.set(from.subarray(i * stride, (i + 1) * stride), remap[i] * stride);
      if (a.componentType === 5126) trim(to, name === "POSITION" ? 13 : name === "_LINE" ? 15 : 16);
      a.count = unique;
      store(a, to, unique, stride, "ATTRIBUTES");
    }
    ix.componentType = 5125;
    store(ix, new Uint8Array(index.buffer), ix.count, 4, "TRIANGLES");
  }
  for (const { inverseBindMatrices } of doc.skins ?? []) {
    const { bufferView } = doc.accessors[inverseBindMatrices], view = doc.bufferViews[bufferView], bytes = bin.subarray(view.byteOffset ?? 0, (view.byteOffset ?? 0) + view.byteLength);
    doc.bufferViews[bufferView] = { buffer: 0, byteOffset: size, byteLength: bytes.byteLength };
    put(bytes);
  }
  doc.buffers = [{ byteLength: size }, { byteLength: plain, extensions: { [EXT]: { fallback: true } } }];
  for (const k of ["extensionsUsed", "extensionsRequired"]) doc[k] = [...(doc[k] ?? []), EXT];
  let json = Buffer.from(JSON.stringify(doc));
  json = Buffer.concat([json, Buffer.alloc(-json.length & 3, 0x20)]);
  const head = (...n) => Buffer.from(new Uint32Array(n).buffer);
  writeFileSync(file, Buffer.concat([head(0x46546c67, 2, 28 + json.length + size), head(json.length, 0x4e4f534a), json, head(size, 0x004e4942), ...out]));
  console.log(`${file}: ${(src.length / 1048576).toFixed(2)} MB → ${((28 + json.length + size) / 1048576).toFixed(2)} MB, ${before} → ${after} triangles`);
}
files.forEach(pack);
