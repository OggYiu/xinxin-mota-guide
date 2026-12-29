/**
 * The engraver's hand, in GLSL. Brought over from the make-me-sick project, where it was made to look like Gustave Doré's plates.
 *
 * His blocks start black and light is cut into them, so everything here is about WHITE lines. A surface brings its tone W
 * (0 = solid ink, 1 = bare paper) and a coordinate u that runs across the lines. The shader decides how many lines fit, how wide
 * each one is at this point, and where it breaks into flecks, so that the average of the pattern is W.
 *
 * What a surface writes: red and green = a thin wash of colour (0.5 = none), blue = how much of a figure it is, alpha = W cut into lines.
 */
export const NOISE = /* glsl */ `
uint bits(uint x) { x ^= x >> 16u; x *= 0x7feb352dU; x ^= x >> 15u; x *= 0x846ca68bU; return x ^ (x >> 16u); }
float rnd(int a, int b) { return float(bits(uint(a) * 0x9E3779B1U ^ bits(uint(b) * 0x85EBCA77U + 0x165667B1U))) / 4294967295.0; }
float n1(float x, int id) {
  float i = floor(x), f = x - i;
  f = f * f * (3.0 - 2.0 * f);
  return mix(rnd(int(i), id), rnd(int(i) + 1, id), f);
}
float n2(vec2 p, int id) {
  vec2 i = floor(p), f = p - i;
  f = f * f * (3.0 - 2.0 * f);
  int x = int(i.x), y = int(i.y) * 7919 + id;
  return mix(mix(rnd(x, y), rnd(x + 1, y), f.x), mix(rnd(x, y + 7919), rnd(x + 1, y + 7919), f.x), f.y);
}
`;

const INK = /* glsl */ `
// Share of a pixel (width a) covered by a line of half-width h at distance x. Exact, so thin lines fade instead of flickering.
float ink(float x, float h, float a) { return (clamp(x + 0.5 * a, -h, h) - clamp(x - 0.5 * a, -h, h)) / a; }
`;

/** Cuts lines along a surface coordinate. Needs NOISE and INK. */
const STROKES = /* glsl */ `
// The tone along one white line. It swells and tapers like a burin stroke, and breaks into flecks near black or into
// black dots near white, while its average stays W.
float stroke(float W, int id, float v, float fv, float period) {
  if (W >= 1.0) return 1.0;
  float L = -log2(max(fv, 1e-6) * period * 2.6);
  float m = floor(L), t = L - m, k = exp2(m);
  float s = v * k + rnd(id, 5) * 64.0;
  float e = smoothstep(0.0, 1.0, t);
  float q = 0.62 * mix(n1(s, id), n1(s * 2.0 + 13.7, id + 1), e) + 0.38 * mix(n1(s * 3.3 + 5.1, id + 2), n1(s * 6.6 + 29.3, id + 3), e);
  q = clamp((q - 0.5) * 1.6 + 0.5, 0.0, 1.0);
  float A = 0.12 + 0.12 * smoothstep(0.24, 0.05, W) + 0.14 * smoothstep(0.62, 0.95, W);
  float c = W;
  if (W < A) c = 2.0 * sqrt(A * W) - A;
  else if (1.0 - W < A) c = 1.0 - (2.0 * sqrt(A * (1.0 - W)) - A);
  return clamp(c + A * (2.0 * q - 1.0), 0.0, 1.0);
}

// The graver lifts: long lines have a gap here and there, and in shadow they become dashes, then rows of round dots.
// Every line breaks at its own places. Returns (spacing of the breaks in line periods, share of the line they take away).
vec2 lifts(float W, float crossed) {
  float dots = max(smoothstep(0.42, 0.20, W), smoothstep(0.92, 1.0, crossed));  // crossed = 1: rows of dots at any depth
  float spacing = mix(7.0, 1.05, dots);
  float share = mix(0.34 * smoothstep(0.86, 0.60, W) / spacing, 1.0 - sqrt(clamp(W, 0.02, 1.0)), dots * dots);  // as long as they are wide
  return vec2(spacing, min(crossed * 1.05, 1.0) * share);
}
float lifted(int id, vec2 uv, float fv, float period, vec2 cut) {
  float L = -log2(max(fv, 1e-6) * period * cut.x);
  float n = floor(L), t = L - n, k = exp2(n), a = max(fv, 1e-6) * k;
  float loose = smoothstep(1.0, 2.6, cut.x);
  float x = (uv.y + 0.22 * uv.x) * k + mix(0.34, 1.0, loose) * (rnd(id, 11) - 0.5) + mix(0.5, 1.3, loose) * (n1(uv.y * k * 0.31 + rnd(id, 12) * 9.0, id) - 0.5);
  float i = floor(x + 0.5), j = floor(x), w = 0.5 * cut.y / (1.0 + t);
  float wi = w * mix(1.0, 2.0 * rnd(id, int(i) + 100), loose), wj = w * t * mix(1.0, 2.0 * rnd(id, int(j) + 5000), loose);
  return 1.0 - clamp(ink(x - i, wi, a) + ink(x - j - 0.5, wj, a), 0.0, 1.0);
}

float engrave(float W, vec2 uv, float fu, float fv, float period, float crossed, int seed) {
  W = clamp(W, 0.0, 1.0);
  vec2 cut = lifts(W, crossed);
  float T = min(W / (1.0 - cut.y), 1.0);

  // As a surface comes closer, new lines open between the old ones, so spacing on the page stays the same.
  fu = max(fu, 1e-6);
  float L = min(-log2(fu * period), 11.0);
  float n = floor(L), t = L - n, k = exp2(n), a = max(fu * k, 0.02);
  float x = uv.x * k;
  float i = floor(x + 0.5), j = floor(x) + 0.5;
  float key = exp2(12.0 - n);  // a line keeps its own shape when the count doubles
  int idi = int(i * key) + seed * 131, idj = int(j * key) + seed * 131;
  float w = 1.0 / (1.0 + t);
  // No two lines are spaced or weighted quite alike.
  float ci = ink(x - i - 0.13 * (rnd(idi, 3) - 0.5) * w, 0.5 * w * stroke(T * (0.88 + 0.24 * rnd(idi, 4)), idi, uv.y, fv, period), a);
  float cj = t > 0.01 ? ink(x - j - 0.13 * (rnd(idj, 3) - 0.5) * w, 0.5 * w * t * stroke(T * (0.88 + 0.24 * rnd(idj, 4)), idj, uv.y, fv, period), a) : 0.0;
  if (cut.y > 0.002) {
    if (ci > 0.0) ci *= lifted(idi, uv, fv, period, cut);
    if (cj > 0.0) cj *= lifted(idj, uv, fv, period, cut);
  }
  return clamp(ci + cj, 0.0, 1.0);
}
`;

export const CUT = /* glsl */ `
uniform float uFocal;   // focal length in pixels
uniform float uPeriod;  // pixels from one white line to the next
uniform int uMode;      // 0 engraving, 1 light only, 2 lines at an even tone
uniform float uTime;
uniform vec4 uOpen;     // where the plate is being cut from (x, z), how far that has got, and how ragged its edge is
${NOISE}
${INK}
${STROKES}
// How much a surface coordinate changes per pixel, from its gradient g on a surface with normal n at camera-space P.
float perPixel(vec3 g, vec3 n, vec3 P) {
  float d = max(-P.z, 0.05);
  vec3 r = P / d;
  float nr = dot(n, r);
  nr = nr > 0.0 ? max(nr, 0.07) : min(nr, -0.07);
  return length(g.xy - n.xy * dot(g, r) / nr) * d / uFocal;
}
// A new floor is cut into the block from where he stands outwards.
float opened(vec3 p) {
  if (uOpen.z > 100.0) return 1.0;  // all of it has been cut
  float d = length(p.xz - uOpen.xy) + 0.5 * p.y;
  return smoothstep(0.0, 1.0, (uOpen.z - d) / uOpen.w + 0.9 * (n2(p.xz * 2.3 + p.y, 71) - 0.5));
}
vec4 cutInto(float line, vec2 wash, float figure) { return vec4(0.5 + 0.5 * wash, figure, line); }
`;

/** The light in the tower. It is worked out once per frame on the plan of the floor (light.js), and looked up here. */
export const LIGHT = /* glsl */ `
precision highp sampler2DShadow;
uniform sampler2D tField;         // on the plan: where the light comes from (xyz) and how much there is (w)
uniform sampler2D tPlan;          // on the plan: how close walls and corners are (r)
uniform sampler2DShadow tShade;   // what the slanting light sees
uniform mat4 uShade;
uniform vec3 uKey;                // where the slanting light comes from
uniform float uDim;               // the light that is everywhere
uniform float uBright;
vec2 onPlan(vec2 xz) { return (xz + 0.5) / 13.0; }
float shaded(vec3 p, vec3 n) {
  vec4 q = uShade * vec4(p + 0.012 * n + 0.010 * uKey, 1.0);
  q.xyz = 0.5 * q.xyz + 0.5;
  if (any(lessThan(q.xy, vec2(0.0))) || any(greaterThan(q.xy, vec2(1.0)))) return 1.0;
  vec2 px = 1.3 / vec2(textureSize(tShade, 0));
  float s = 0.0;
  for (int i = 0; i < 5; i++) s += texture(tShade, vec3(q.xy + px * vec2(i == 1 ? 1.0 : i == 2 ? -1.0 : 0.0, i == 3 ? 1.0 : i == 4 ? -1.0 : 0.0), q.z));
  return 0.2 * s;
}
// The light that falls on a spot. open: how much of its surroundings it sees.
float falls(vec3 p, vec3 n, float open, float dark, float fill) {
  vec4 f = texture(tField, onPlan(p.xz + 0.16 * n.xz));
  float high = max(p.y - 1.15, 0.0);
  f *= 1.0 / (1.0 + 1.1 * high * high);
  float key = max(0.22 + 0.78 * dot(n, uKey), 0.0), near = max(0.25 * f.w + 0.75 * dot(n, f.xyz), 0.0);
  return uBright * (f.w * key * dark * 1.55 + 0.62 * fill * f.w + 1.05 * near * (0.45 + 0.55 * dark) + uDim * (0.45 + 0.55 * max(dot(n, uKey), 0.0))) * open;
}
`;

/** Everything that was built by tools/kit or tools/figures. FIGURE: it moves about, and stands out against what is behind it. */
export const CUT_VERTEX = /* glsl */ `
#include <common>
#include <skinning_pars_vertex>
attribute vec2 _line;
attribute vec4 _grad;  // xyz: which way u grows, w: bare paper
attribute vec4 _mat;   // how light it is, how much its lines break, a number of its own, how fine its lines are
attribute vec4 _more;  // how open it is, how much colour it takes, how much it shines, how much it glows
#ifdef USE_INSTANCING
attribute vec4 look;   // a number of its own, how light, and a wash of colour
#endif
uniform vec4 uLook;
varying vec3 vP;
varying vec3 vN;
varying vec3 vG;
varying vec3 vW;
varying vec3 vNw;
varying vec2 vLine;
varying vec4 vMat;
varying vec4 vMore;
varying vec4 vLook;
varying float vPaper;
void main() {
  vec3 objectNormal = normal, transformed = position, grad = _grad.xyz * 1.6;
  vLook = uLook;
#include <skinbase_vertex>
#ifdef USE_SKINNING
  mat4 bent = mat4(0.0);
  bent += skinWeight.x * boneMatX + skinWeight.y * boneMatY + skinWeight.z * boneMatZ + skinWeight.w * boneMatW;
  bent = bindMatrixInverse * bent * bindMatrix;
  transformed = (bent * vec4(transformed, 1.0)).xyz;
  objectNormal = mat3(bent) * objectNormal;
  grad = mat3(bent) * grad;
#endif
  mat4 m = modelMatrix;
#ifdef USE_INSTANCING
  m = m * instanceMatrix;
  vLook = look;
#endif
  vec4 world = m * vec4(transformed, 1.0), p = viewMatrix * world;
  mat3 turn = mat3(m);
  float s2 = dot(turn[0], turn[0]);
  vP = p.xyz;
  vW = world.xyz;
  vNw = turn * objectNormal;
  vN = mat3(viewMatrix) * vNw;
  vG = mat3(viewMatrix) * (turn * grad) / s2;
#ifdef PANEL
  mat3 back = transpose(inverse(turn));  // it is stretched to fit the window
  vNw = back * objectNormal;
  vG = mat3(viewMatrix) * (back * grad);
#endif
  vLine = _line + vLook.x * vec2(3.7, 11.3);
  vMat = _mat;
  vMore = _more;
  vPaper = _grad.w;
  gl_Position = projectionMatrix * p;
}
`;

export const CUT_FRAGMENT = /* glsl */ `
uniform float uFigure;
uniform float uTold;     // 1 when the pointer is on it
uniform vec3 uHurt;      // a blow lands: how hard (x), how much of it is gone (y)
varying vec3 vP;
varying vec3 vN;
varying vec3 vG;
varying vec3 vW;
varying vec3 vNw;
varying vec2 vLine;
varying vec4 vMat;
varying vec4 vMore;
varying vec4 vLook;
varying float vPaper;
${CUT}
${LIGHT}
void main() {
#ifdef UNDER
  if (vW.y > UNDER) discard;  // a gate goes up into its frame
#endif
  vec3 N = normalize(vN), Nw = normalize(vNw), V = normalize(vP);
  float albedo = vMat.x * vLook.y, fine = vMat.w, open = vMore.x, shine = vMore.z;
#ifdef PANEL
  const float dark = 1.0;
  float light = (0.24 + 1.15 * max(dot(Nw, normalize(vec3(-0.46, 0.66, 0.60))), 0.0)) * open * (1.0 - 0.62 * smoothstep(3.5, 9.5, abs(vW.x))), x = albedo * light;
#else
  float dark = dot(Nw, uKey) > -0.2 ? shaded(vW, Nw) : 0.0;
#ifdef GROUND
  open *= texture(tPlan, onPlan(vW.xz)).r;
#endif
  float fill = max(dot(N, normalize(vec3(-0.25, 0.10, 1.0))), 0.0) * min(2.0 * uFigure, 1.0);  // some light from your side, so that faces can be read
  float light = falls(vW, Nw, mix(open, 1.0, 0.12), dark, fill * fill) + 0.10 * min(2.0 * uFigure, 1.0) * open * (0.4 + 0.6 * max(dot(Nw, uKey), 0.0)), x = albedo * light;
#endif
  float W = 1.0 - exp(-x), soot = 1.0 - smoothstep(0.03, 0.09, vMat.x);
  // Cloth and skin are cut in three steps: rows of dots in the shadow, hatching, and bare paper in the light.
  W = mix(W, 0.12 * (1.0 - soot) + 0.38 * smoothstep(0.13, 0.42, W) + 0.50 * smoothstep(0.50, 0.72, W), 0.92 * fine);
  float lit = smoothstep(0.05, 0.35, light);
  W = max(W, mix(0.035, 0.12, lit) * (1.0 - soot));  // a shadow is never solid ink: only soot, creases and the gaps between stones are
  float rim = smoothstep(0.55, 0.92, 1.0 - abs(dot(N, V)));
  W += fine * rim * smoothstep(0.25, 1.1, light) * 0.5;  // an edge that faces the light is left as bare paper
  // metal and glass: hard lights in the dark
  vec3 H = normalize(mat3(viewMatrix) * uKey - V);
  float glint = pow(max(dot(N, H), 0.0), 38.0) * smoothstep(0.1, 0.8, light) * (0.3 + 0.7 * dark);
  W = mix(W, smoothstep(0.10, 0.80, W), 0.6 * shine);
  W = mix(W, 1.0, clamp(1.6 * shine * glint, 0.0, 1.0));
  W = mix(W, 1.0, min(1.4 * vPaper, 1.0) * smoothstep(0.35, 1.5, light));
  W = max(W, vMore.w * (0.35 + 0.65 * smoothstep(0.02, 0.5, light)));
  vec2 wash = vLook.zw * vMore.y;
#ifdef TALL
  W *= 1.0 - 0.94 * smoothstep(1.5, 3.05, vW.y);  // the walls go up into the dark
#endif
#ifdef SINKS
  W *= smoothstep(-0.55, 0.12, vW.y);  // and down into it
#endif
  W = mix(W, 1.0, 0.85 * uHurt.x);
#ifndef PANEL
  W *= opened(vW);
#endif
  if (uMode == 1 || W < 0.004) { gl_FragColor = cutInto(uMode == 1 ? W : 0.0, wash, uFigure * (1.0 + uTold)); return; }
  if (uMode == 2) W = 0.45;
  float g = length(vG), period = uPeriod * mix(1.0, 0.74, fine);
  float fu = perPixel(vG, N, vP), fv = perPixel(cross(N, vG / max(g, 1e-4)), N, vP);
  vec2 uv = vLine;
  uv.x += 0.012 * (n2(vec2(uv.y * 2.3, uv.x * 1.1), 3) - 0.5) + 0.0045 * (n2(vec2(uv.y * 14.0, uv.x * 9.0), 4) - 0.5);  // no line is quite straight
  gl_FragColor = cutInto(engrave(W, uv, fu, fv, period, vMat.y, int(vMat.z * 255.0 + 0.5)), wash, uFigure * (1.0 + uTold));
}
`;

/** Only its shape, for the shadow it throws. */
export const SHADE_VERTEX = /* glsl */ `
#include <common>
#include <skinning_pars_vertex>
void main() {
  vec3 transformed = position;
#include <skinbase_vertex>
#include <skinning_vertex>
  mat4 m = modelMatrix;
#ifdef USE_INSTANCING
  m = m * instanceMatrix;
#endif
  gl_Position = projectionMatrix * viewMatrix * m * vec4(transformed, 1.0);
}
`;
export const SHADE_FRAGMENT = /* glsl */ `void main() { gl_FragColor = vec4(1.0); }`;

/** Prints the block: ink on paper, a dark rim round every figure, outlines where one thing passes in front of another. */
export const PRINT_VERTEX = /* glsl */ `
varying vec2 vUv;
void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }
`;

/** Spreads the figures out a little, so that the print knows where their rims are. */
export const RIM_FRAGMENT = /* glsl */ `
uniform sampler2D tFrom;
uniform vec2 uStep;
uniform bool uFirst;
varying vec2 vUv;
void main() {
  float s = 0.0, m = 0.0, all = 0.0;
  for (int i = -4; i <= 4; i++) {
    float w = exp(-float(i * i) / 7.0);
    vec2 c = texture2D(tFrom, vUv + uStep * float(i)).bg;
    s += w * min(c.x * 2.0, 1.0); m = max(m, w * (uFirst ? max(c.x * 2.0 - 1.0, 0.0) : c.y)); all += w;
  }
  gl_FragColor = vec4(0.0, m, 0.5 * s / all, 1.0);
}
`;

export const PRINT_FRAGMENT = /* glsl */ `
uniform sampler2D tCut;
uniform sampler2D tDepth;
uniform sampler2D tRim;
uniform vec2 uRes;
uniform vec2 uNearFar;
uniform vec2 uPanelFar;   // the same for the panel, which has a camera of its own
uniform float uScale;     // pixels of the screen per pixel of the page
uniform float uOutline;
uniform float uFade;      // 0: the page is black
uniform float uPanel;     // height of the panel at the bottom, in pixels
uniform float uVignette;  // how dark the edges of the page get
uniform vec2 uRing;       // the colour of the ring round what the pointer is on
uniform vec4 uVeil;       // a red veil when he is hurt (x), poisoned (y)
uniform int uMode;
varying vec2 vUv;
${NOISE}
float invZ(vec2 p, vec2 nf) {  // 1/depth: straight across any flat surface, so only real edges bend it
  return mix(1.0 / nf.x, 1.0 / nf.y, texture2D(tDepth, p).r);
}
// The colours of the washes: red and green on one scale, yellow and blue on the other.
vec3 washed(vec2 c) {
  vec3 m = vec3(1.0);
  m *= mix(vec3(1.0), vec3(0.95, 0.47, 0.36), max(c.x, 0.0)) * mix(vec3(1.0), vec3(0.76, 0.87, 0.57), max(-c.x, 0.0));
  m *= mix(vec3(1.0), vec3(0.97, 0.79, 0.38), max(c.y, 0.0)) * mix(vec3(1.0), vec3(0.50, 0.68, 0.88), max(-c.y, 0.0));
  return m;
}
void main() {
  vec2 px = 1.0 / uRes, q = vUv * uRes;
  vec4 cut = texture2D(tCut, vUv);
  float W = cut.a, ring = 0.0, panel = step(abs(cut.b - 0.4), 0.03);  // that is how the panel marks itself
  if (uMode == 0) {
    vec2 rim = texture2D(tRim, vUv).bg;
    float self = min(cut.b * 2.0, 1.0);
    W *= 1.0 - (1.0 - panel) * 0.96 * smoothstep(0.05, 0.46, 2.0 * rim.x) * (1.0 - self);  // the block stays black around a figure
    ring = (1.0 - self) * (1.0 - panel) * smoothstep(0.22, 0.34, rim.y) * smoothstep(0.66, 0.54, rim.y);
    W = max(W, ring);
    if (uOutline > 0.0) {
      vec2 o = px * max(1.0, uScale);
      vec2 nf = mix(uNearFar, uPanelFar, panel);
      float c = invZ(vUv, nf);
      float h = invZ(vUv + vec2(o.x, 0.0), nf) + invZ(vUv - vec2(o.x, 0.0), nf) - 2.0 * c;
      float v = invZ(vUv + vec2(0.0, o.y), nf) + invZ(vUv - vec2(0.0, o.y), nf) - 2.0 * c;
      W *= 1.0 - uOutline * (1.0 - ring) * smoothstep(0.035, 0.12, max(h, v) / (c * c));  // the ink sits on the thing behind
    }
  }
  float s = max(uRes.y / 1026.0, 0.6);
  float fibre = n2(q / s * vec2(0.35, 0.9), 11) * 0.6 + n2(q / s * 0.11, 12) * 0.4;
  vec3 paper = vec3(0.992, 0.957, 0.878) - 0.030 * fibre;
  vec3 black = vec3(0.105, 0.066, 0.046) + 0.045 * n2(q / s * 0.45, 13) + 0.015 * fibre;
  if (uMode == 1) { gl_FragColor = vec4(vec3(W), 1.0); return; }
  vec2 e = abs(vec2(vUv.x, (q.y - uPanel) / max(uRes.y - uPanel, 1.0)) - 0.5) * 2.0;
  W *= mix(1.0 - uVignette * smoothstep(0.78, 1.08, length(e * vec2(0.86, 0.82))), 1.0, panel);
  W *= mix(uFade, 1.0, panel);
  vec2 wash = (cut.rg - 0.5) * 2.0;
  wash = mix(wash, uRing, ring);
  wash = mix(wash, vec2(1.0, 0.15), clamp(uVeil.x * smoothstep(0.35, 1.1, length(e)), 0.0, 1.0) * (1.0 - panel));
  gl_FragColor = vec4(mix(black, paper * washed(wash), W), 1.0);
}
`;

/** An eyeball, as on the ogre: a black disc with a glint, a white ring round it, and evenly spaced rings out to the lids. */
export const EYE_VERTEX = /* glsl */ `
varying vec3 vE;  // this spot, as the eye sees it: z is where it looks
varying vec3 vN;
varying vec3 vW;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vE = position;
  vN = mat3(modelMatrix) * position;
  vW = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;
export const EYE_FRAGMENT = /* glsl */ `
uniform vec3 uFace;    // the way the face points: the lids throw their shadow round it
uniform float uShut;   // 0 open, 1 gone
uniform float uFigure;
uniform float uTold;
varying vec3 vE;
varying vec3 vN;
varying vec3 vW;
const float DISC = 0.44, RING = 0.125;  // as shares of the eye's radius
${CUT}
${LIGHT}
void main() {
  vec3 N = normalize(vN), E = normalize(vE), V = normalize(cameraPosition - vW), L = uKey;
  float turn = acos(clamp(E.z, -1.0, 1.0)), off = turn < 1.15 ? sin(turn) : 0.9128 + 0.4085 * (turn - 1.15), px = max(length(vec2(dFdx(off), dFdy(off))), 1e-4);
  float light = smoothstep(0.02, 0.55, texture(tField, onPlan(vW.xz)).w), lids = smoothstep(0.02, 0.26, dot(N, uFace));
  float bright = max(dot(N, normalize(L + vec3(0.0, 0.42, 0.0))), 0.0);
  float W = (0.52 + 0.45 * bright) * lids * mix(0.45, 1.0, light);
  vec3 H = normalize(L + V), across = normalize(cross(H, V)), g = N - H;
  float glint = length(vec2(dot(g, across) / 0.17, dot(g, cross(across, H)) / 0.12));
  glint = clamp((1.0 - glint) * 0.14 / px + 0.5, 0.0, 1.0);
  float x = (off - DISC) / RING - 0.5, a = px / RING, i = floor(x + 0.5);
  if (i < 0.5) W = max(W, 0.72 * lids);  // the ring next to the disc is always there
  float white = W >= 1.0 ? 1.0 : mix(ink(x - i, 0.5 * W, a), W, smoothstep(0.55, 0.95, a));
  W = mix(glint, max(white, glint), clamp((off - DISC) / px + 0.5, 0.0, 1.0));
  gl_FragColor = cutInto(clamp(W, 0.0, 1.0) * opened(vW) * (1.0 - uShut), vec2(0.0), uFigure * (1.0 + uTold));
}
`;
