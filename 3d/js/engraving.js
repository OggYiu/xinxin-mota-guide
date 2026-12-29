import * as T from "../vendor/three.min.js";
import { CUT_FRAGMENT, CUT_VERTEX, PRINT_FRAGMENT, PRINT_VERTEX, RIM_FRAGMENT, SHADE_FRAGMENT, SHADE_VERTEX } from "./glsl.js";

/** Where the slanting light comes from: over your left shoulder, so walls that face you on the left are lit and the others dark. */
export const KEY = new T.Vector3(-0.50, 0.92, 0.66).normalize();
const SHADE_SIZE = 2048;

/**
 * Draws a scene as a wood engraving:
 *   1. shade: what the slanting light sees, for the shadows
 *   2. cut:   every surface cuts its own white lines, as wide as the light that falls on it
 *   3. rim:   the figures, spread out a little, so that the block can stay black around them
 *   4. print: ink on paper, with outlines
 */
export class Engraving {
  uniforms = {
    uFocal: { value: 1000 },
    uPeriod: { value: 4.4 },
    uMode: { value: 0 },
    uTime: { value: 0 },
    uOpen: { value: new T.Vector4(6, 6, 100, 1.6) },
    tField: { value: null },
    tPlan: { value: null },
    tShade: { value: null },
    uShade: { value: new T.Matrix4() },
    uKey: { value: KEY },
    uDim: { value: 0.10 },
    uBright: { value: 0.86 },
  };
  /** Lines from the top of the page to the bottom, if one pixel of the page is one pixel of the screen. */
  period = 4.3;
  panelScene = null;
  panelHeight = 0;
  /** How much of the page, from below, is wall and hides everything, in pixels of the page. */
  covered = 0;

  #cut = new T.WebGLRenderTarget(1, 1, { samples: 4, depthTexture: new T.DepthTexture(1, 1) });
  #rims = [0, 1].map(() => new T.WebGLRenderTarget(1, 1, { depthBuffer: false }));
  #shade = new T.WebGLRenderTarget(SHADE_SIZE, SHADE_SIZE, { format: T.RedFormat, depthTexture: new T.DepthTexture(SHADE_SIZE, SHADE_SIZE) });
  #flat = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  #page = new T.Scene();
  #size = new T.Vector2();
  #shadeMaterials = [0, 1].map(() => new T.ShaderMaterial({ vertexShader: SHADE_VERTEX, fragmentShader: SHADE_FRAGMENT, side: T.DoubleSide, colorWrite: false }));

  constructor(renderer) {
    this.renderer = renderer;
    renderer.autoClear = false;
    renderer.setClearColor(0x000000, 0);
    this.#shade.depthTexture.compareFunction = T.LessEqualCompare;
    this.#shade.depthTexture.minFilter = this.#shade.depthTexture.magFilter = T.LinearFilter;
    this.uniforms.tShade.value = this.#shade.depthTexture;
    this.rim = new T.ShaderMaterial({ vertexShader: PRINT_VERTEX, fragmentShader: RIM_FRAGMENT, depthTest: false, depthWrite: false, blending: T.NoBlending, uniforms: { tFrom: { value: null }, uStep: { value: new T.Vector2() }, uFirst: { value: true } } });
    this.print = new T.ShaderMaterial({
      vertexShader: PRINT_VERTEX, fragmentShader: PRINT_FRAGMENT, depthTest: false, depthWrite: false, blending: T.NoBlending,
      uniforms: {
        tCut: { value: this.#cut.texture }, tDepth: { value: this.#cut.depthTexture }, tRim: { value: this.#rims[1].texture },
        uRes: { value: new T.Vector2(1, 1) }, uNearFar: { value: new T.Vector2(1, 100) }, uScale: { value: 1 }, uOutline: { value: 0.85 }, uFade: { value: 1 }, uPanel: { value: 0 }, uPanelFar: { value: new T.Vector2(1, 100) }, uVignette: { value: 0.75 }, uRing: { value: new T.Vector2() }, uVeil: { value: new T.Vector4() }, uMode: this.uniforms.uMode,
      },
    });
    this.sheet = new T.Mesh(new T.PlaneGeometry(2, 2), this.print);
    this.sheet.frustumCulled = false;
    this.#page.add(this.sheet);
    // the light that slants down over the whole floor
    this.sun = new T.OrthographicCamera(-9.4, 9.4, 9.4, -9.4, 1, 40);
    this.sun.position.set(6, 0, 6).addScaledVector(KEY, 20);
    this.sun.lookAt(6, 0, 6);
    this.sun.updateMatrixWorld();
    this.sun.updateProjectionMatrix();
    this.uniforms.uShade.value.multiplyMatrices(this.sun.projectionMatrix, this.sun.matrixWorldInverse);
  }

  /** Whether the edges of things are smoothed. Old graphics cards are quicker without. */
  get smooth() { return this.#cut.samples > 0; }
  set smooth(on) { this.#cut.samples = on ? 4 : 0; this.#cut.dispose(); }

  /** A material for what tools/kit and tools/figures have made. */
  material(defines = {}, more = {}) {
    return this.shader(CUT_VERTEX, CUT_FRAGMENT, defines, { uFigure: { value: 0 }, uTold: { value: 0 }, uHurt: { value: new T.Vector3() }, uLook: { value: new T.Vector4(0, 1, 0, 0) }, ...more });
  }

  /** Any other engraved surface. It shares the light and the lines with the rest. */
  shader(vertexShader, fragmentShader, defines = {}, uniforms = {}, more = {}) {
    return new T.ShaderMaterial({ vertexShader, fragmentShader, defines, uniforms: { ...this.uniforms, ...uniforms }, blending: T.NoBlending, ...more });
  }

  #pass(target, scene, camera) {
    this.renderer.setRenderTarget(target);
    this.renderer.clear();
    this.renderer.render(scene, camera);
  }

  #sheetPass(target, material) {
    this.sheet.material = material;
    this.renderer.setRenderTarget(target);
    this.renderer.render(this.#page, this.#flat);
  }

  /** casters: what throws shadows. It is drawn again from where the light is. */
  render(scene, camera, casters) {
    const { uniforms: u, renderer } = this, size = renderer.getDrawingBufferSize(this.#size), scale = renderer.getPixelRatio();
    if (this.#cut.width !== size.x || this.#cut.height !== size.y) {
      this.#cut.setSize(size.x, size.y);
      for (const r of this.#rims) r.setSize(Math.ceil(size.x / 2), Math.ceil(size.y / 2));
      this.print.uniforms.uRes.value.copy(size);
    }
    // 1. the shadows
    const kept = [];
    for (const o of casters) o.traverse((m) => { if (m.isMesh && !m.userData.airy) { kept.push([m, m.material]); m.material = this.#shadeMaterials[m.isSkinnedMesh ? 1 : 0]; m.layers.enable(1); } });
    this.sun.layers.set(1);
    renderer.setClearColor(0x000000, 0);
    this.#pass(this.#shade, scene, this.sun);
    for (const [m, material] of kept) { m.material = material; m.layers.disable(1); }
    // 2. the cut
    u.uFocal.value = (camera.projectionMatrix.elements[5] * size.y) / 2;
    u.uPeriod.value = this.period * (1 + (scale > 1 ? 0.36 : 0.45) * (scale - 1));  // finer on a fine screen, and not too coarse on a rough one
    this.print.uniforms.uNearFar.value.set(camera.near, camera.far);
    this.print.uniforms.uScale.value = scale;
    this.print.uniforms.uPanel.value = this.panelHeight * scale;
    renderer.setClearColor(0x808000, 0);
    const hidden = Math.floor(this.covered * scale);
    this.#cut.scissorTest = hidden > 0;
    this.#cut.scissor.set(0, hidden, size.x, size.y - hidden);
    this.#pass(this.#cut, scene, camera);
    this.#cut.scissorTest = false;
    if (this.panelScene) {
      renderer.setRenderTarget(this.#cut);
      renderer.clearDepth();
      u.uFocal.value = (this.panelCamera.projectionMatrix.elements[5] * size.y) / 2;
      this.print.uniforms.uPanelFar.value.set(this.panelCamera.near, this.panelCamera.far);
      renderer.render(this.panelScene, this.panelCamera);
    }
    // 3. the rims, about 9 pixels of the page wide
    const step = 1.4 * scale;
    this.rim.uniforms.tFrom.value = this.#cut.texture;
    this.rim.uniforms.uStep.value.set(step / size.x * 1.6, 0);
    this.rim.uniforms.uFirst.value = true;
    this.#sheetPass(this.#rims[0], this.rim);
    this.rim.uniforms.tFrom.value = this.#rims[0].texture;
    this.rim.uniforms.uStep.value.set(0, step / size.y * 1.6);
    this.rim.uniforms.uFirst.value = false;
    this.#sheetPass(this.#rims[1], this.rim);
    // 4. the print
    this.#sheetPass(null, this.print);
  }
}
