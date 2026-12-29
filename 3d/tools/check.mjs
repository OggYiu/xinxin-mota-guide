// Tries the 3D version out in a real browser (Google Chrome, through Playwright):
//   play    - from the title page to the end of the first floor, by mouse and by keyboard, with a step back and a reload on the way.
//             After every move, everything you see is compared with the rules (js/engine.js of the main game).
//   speed   - frames per second with the frame limit off, at 1080p and at 4K, while he walks about
//   flicker - glides the camera by a sixth of a pixel per frame, the way he walks. Lines that are fixed to a surface then brighten and fade
//             smoothly, and each step looks like the one before: about 0.3 to 0.7. Random noise gives 1.7.
//   MODULES=/path/to/a/project/with/playwright/package.json node 3d/tools/check.mjs [play|speed|flicker]
//   AT=https://oggyiu.github.io/xinxin-mota-guide/3d/ tries the published page instead of the files here.
//   SOFT=1 does it without a graphics card, in a small window. That is as slow as it gets, and has to work all the same.
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = createRequire(process.env.MODULES ?? import.meta.url)("playwright");
const root = fileURLToPath(new URL("../../", import.meta.url)), only = process.argv[2];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".mp3": "audio/mpeg", ".jpg": "image/jpeg", ".glb": "model/gltf-binary" };
const server = createServer(async (ask, answer) => {
  let path = normalize(decodeURIComponent(new URL(ask.url, "http://x").pathname));
  if (path.endsWith("/")) path += "index.html";
  const body = await readFile(join(root, path)).catch(() => null);
  answer.writeHead(body ? 200 : 404, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" }).end(body ?? "");
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const BASE = process.env.AT ?? `http://127.0.0.1:${server.address().port}/3d/`;

const soft = !!process.env.SOFT, angle = soft ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] : process.platform === "darwin" ? ["--use-angle=metal"] : [];
const launch = (more = []) => chromium.launch({ channel: "chrome", args: ["--ignore-gpu-blocklist", ...angle, ...more] });
const problems = [];
let shown = null;  // the page that is open
async function open(browser, { w = soft ? 960 : 1920, h = soft ? 540 : 1080, dpr = 1, lang = "zh", route = null } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: dpr }), page = await context.newPage();
  page.on("pageerror", (e) => problems.push(`page: ${e.stack ?? e}`));
  page.on("console", (m) => ["error", "warning"].includes(m.type()) && !m.text().includes("GPU stall") && problems.push(`console: ${m.text()}`));
  if (route) await page.addInitScript((r) => localStorage.setItem("tower-3d", r), JSON.stringify(route));
  await page.goto(`${BASE}?lang=${lang}`);
  await ready(page);
  return (shown = page);
}
const ready = (page) => page.waitForFunction(() => window.__game && window.__frames > 5 && !document.getElementById("enter").disabled, null, { timeout: 30000 });
/** The steps that lead through these tiles, worked out with the rules. */
async function route(...tiles) {
  const { MagicTowerEngine } = await import(new URL("../../js/engine.js", import.meta.url)), e = new MagicTowerEngine(JSON.parse(await readFile(join(root, "data/game_data.json"), "utf8")));
  e.reset();
  for (const [x, y] of tiles) for (const { dir } of e.findFloorPath(x, y, false)) e.step(dir);
  return e.route.filter((d) => /^(up|down|left|right)$/.test(d));
}
const HALL = await route([6, 7], [6, 3], [6, 2], [3, 2], [3, 2]);  // the west end of the first floor

// ---------------------------------------------------------------- play

/** What the page shows, compared with the rules. Returns what is wrong. */
const compare = (page) => page.evaluate(() => {
  const { engine: e, world: w } = window.__game, wrong = [], $ = (id) => document.getElementById(id).textContent, KIND = { enemys: "foe", items: "item", npcs: "person" };
  if (w.id !== e.floor) wrong.push(`shows ${w.id}, not ${e.floor}`);
  for (let y = 0; y < 13; y++) for (let x = 0; x < 13; x++) {
    const n = e.getBlock(e.floor, x, y), info = e.getBlockInfo(n), t = w.things.get(`${x},${y}`), door = [16, 18, 19, 68].includes(n);
    const want = door ? "door" : info.id === "thief" ? undefined : info.id === "upFloor" || info.id === "downFloor" ? "stairs" : KIND[info.cls];
    if (t?.kind !== want || (want && want !== "door" && t.id !== info.id)) wrong.push(`${x},${y}: ${t?.kind} ${t?.id} instead of ${want} ${info.id}`);
  }
  const at = w.hero.group.position, to = w.spot(e.x, e.y);
  if (at.distanceTo(to) > 0.03) wrong.push(`he stands at ${at.x.toFixed(2)},${at.z.toFixed(2)} instead of ${to.x},${to.z}`);
  for (const [id, v] of Object.entries({ hp: e.hp, exp: e.exp, atk: e.atk, def: e.def, gold: e.money, "key-yellow": e.items.yellowKey, "key-blue": e.items.blueKey, "key-red": e.items.redKey })) if ($(id) !== String(v)) wrong.push(`${id} says ${$(id)} instead of ${v}`);
  for (const l of document.querySelectorAll("#labels .cheap, #labels .costly, #labels .deadly")) if (!/^(×|0|−\d+)$/.test(l.textContent)) wrong.push(`label ${l.textContent}`);
  return wrong;
});
const idle = (page) => page.waitForFunction(() => { const g = window.__game; return !g.busy && !g.leg && !g.path.length && g.hp === g.shown.hp; }, null, { timeout: 12000, polling: 40 });
const state = (page) => page.evaluate(() => { const e = window.__game.engine; return `${e.floor} ${e.x},${e.y} hp ${e.hp}`; });

async function play() {
  const browser = await launch(), page = await open(browser);
  const agree = async (what) => { const wrong = await compare(page); if (wrong.length) problems.push(`${what}: ${wrong.join("; ")}`); };
  /** Clicks on a tile where it is on the screen, and waits until he has done what there is to do. */
  const click = async (x, y) => {
    const [px, py] = await page.evaluate(([x, y]) => { const g = window.__game, k = `${x},${y}`, t = g.world.things.get(k), p = g.eye.clone().set(x, t?.view ? 0.72 * t.view.high : t ? 0.1 : 0, y).project(g.camera); return [(p.x * 0.5 + 0.5) * innerWidth, (0.5 - p.y * 0.5) * innerHeight]; }, [x, y]);
    await page.evaluate(() => { window.__game.goal = null; });
    await page.mouse.click(px, py);
    const goal = await page.evaluate(() => { const g = window.__game; return g.goal && `${g.goal.x},${g.goal.y}`; });
    if (goal !== `${x},${y}`) problems.push(`a click on ${x},${y} (${px.toFixed(0)}, ${py.toFixed(0)}) went to ${goal}`);
    const was = await state(page);
    await page.waitForTimeout(60);
    if (await page.evaluate(() => window.__game.mode) === "end") return;
    await page.waitForFunction(() => { const g = window.__game; if (g.hud.goOn) g.hud.goOn(); return !g.busy && !g.leg && !g.path.length && g.hp === g.shown.hp; }, null, { timeout: 12000, polling: 40 });
    await agree(`after a click on ${x},${y}`);
    if (process.env.TELL) console.log(`${x},${y}: ${was} -> ${await state(page)} ${await page.evaluate(() => document.getElementById("words").innerText.replace(/\n+/g, " | "))}`);
  };
  await agree("title page");
  await page.click("#enter");
  await page.waitForTimeout(900);
  await click(6, 7);  // the gate
  await click(6, 3);  // a slime
  const before = await state(page);
  await page.keyboard.press("KeyZ");
  await page.waitForTimeout(80);
  await agree("after a step back");
  const back = await state(page);
  if (back === before) problems.push("the step back did nothing");
  await click(6, 3);
  await click(6, 2);  // up
  // by keyboard along the corridor to the west
  await page.keyboard.down("ArrowLeft");
  await page.waitForFunction(() => window.__game.engine.x === 3, null, { timeout: 12000 });
  await page.keyboard.up("ArrowLeft");
  await idle(page);
  await agree("by keyboard");
  const here = await state(page);
  // the page is closed and opened again
  await page.reload();
  await ready(page);
  await page.click("#enter");
  await page.waitForTimeout(700);
  await agree("after a reload");
  if (await state(page) !== here) problems.push(`came back at ${await state(page)} instead of ${here}`);
  await click(3, 3);
  await click(2, 2);  // the old man
  await click(3, 7);  // the blue door
  await click(3, 7);
  await click(2, 8);
  await click(2, 9);  // a potion
  await click(2, 10);  // a red gem
  await click(3, 10);  // a yellow key
  await click(6, 5);
  await click(7, 7);  // the yellow door
  await click(9, 4);
  await click(9, 3);  // a bat
  await click(9, 2);
  const last = await page.evaluate(() => { const e = window.__game.engine; return [e.hp, e.atk, e.def, e.steps].map(String); });
  await click(8, 2);  // the stairs to the second floor
  await page.waitForFunction(() => document.body.classList.contains("on-end"), null, { timeout: 12000 });
  const told = await page.evaluate(() => ["hp", "atk", "def", "steps"].map((k) => document.getElementById(`end-${k}`).textContent));
  if (told.join() !== last.join()) problems.push(`the end says ${told} instead of ${last}`);
  await page.waitForTimeout(1500);
  await page.click("#end-again");
  await page.waitForTimeout(500);
  await agree("after starting again");
  if (await state(page) !== "main0 6,11 hp 1000") problems.push(`starts again at ${await state(page)}`);
  await browser.close();
  console.log(`play: the whole level by mouse and keyboard, left with ${told[0]} life and attack ${told[1]}`);
}

// ---------------------------------------------------------------- speed

async function speed(name, dpr) {
  const browser = await launch(["--disable-gpu-vsync", "--disable-frame-rate-limit"]), page = await open(browser, { dpr, route: HALL });
  await page.click("#enter");
  await page.waitForTimeout(2500);
  const times = await page.evaluate(async () => {
    const gl = document.getElementById("stage").getContext("webgl2"), one = new Uint8Array(4), out = [], g = window.__game;
    const frame = async () => { await new Promise(requestAnimationFrame); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one); };  // waits for the card
    for (let k = 0; k < 5; k++) await frame();
    let last = performance.now();
    for (let i = 0, end = last + 5000; last < end; i++) {
      if (!g.leg) g.go(...(g.engine.x === 3 ? [5, 2] : [3, 2]));  // up and down the corridor
      await frame();
      const now = performance.now();
      out.push(now - last);
      last = now;
    }
    return { all: out.sort((a, b) => a - b), size: [gl.drawingBufferWidth, gl.drawingBufferHeight] };
  });
  const t = times.all, at = (q) => t[Math.min(t.length - 1, Math.floor(t.length * q))];
  console.log(`speed ${name} (${times.size.join("x")}): ${(1000 / at(0.5)).toFixed(0)} fps typical, ${(1000 / at(0.99)).toFixed(0)} fps in the slowest 1% (${t.length} frames)`);
  await browser.close();
}

// ---------------------------------------------------------------- flicker

async function flicker() {
  const browser = await launch(), page = await open(browser, { route: HALL });
  await page.click("#enter");
  await page.waitForTimeout(6000);
  const rows = await page.evaluate(async () => {
    const c = document.getElementById("stage"), s = document.createElement("canvas"), g = s.getContext("2d", { willReadFrequently: true }), out = [];
    const game = window.__game, cam = game.camera, base = cam.position.clone(), step = 1 / 6 / game.scale / 0.841;  // along an axis of the floor, as he walks
    let lean = 0;
    game.update = () => { cam.position.set(base.x + lean * step, base.y, base.z); cam.updateMatrixWorld(); };
    game.light.update = () => {};
    const spot = (x, y, z) => { const p = game.eye.clone().set(x, y, z).project(cam); return [(p.x * 0.5 + 0.5) * c.width, (0.5 - p.y * 0.5) * c.height]; };
    const parts = { floor: [spot(3, 0, 4), 90, 40], stones: [spot(5, 0.6, 3), 120, 45], "low wall": [spot(4.5, 0.3, 3.5), 70, 30], "tall wall": [spot(3.9, 0.9, 1.5), 110, 60], hero: [spot(game.engine.x, 0.7, game.engine.y), 45, 75], "all of it": [[c.width / 2, c.height * 0.43], c.width * 0.42, c.height * 0.36] };
    for (const [name, [[x, y], a, b]] of Object.entries(parts)) {
      const w = (s.width = Math.round(2 * a)), h = (s.height = Math.round(2 * b)), change = [], jump = [];
      const grab = async (to) => {
        lean = to;
        for (let k = 0; k < 2; k++) await new Promise(requestAnimationFrame);
        g.drawImage(c, Math.round(x - a), Math.round(y - b), w, h, 0, 0, w, h);
        const d = g.getImageData(0, 0, w, h).data, v = new Uint8Array(w * h);
        for (let i = 0; i < v.length; i++) v[i] = d[i * 4 + 1];
        return v;
      };
      let p = await grab(-9), q = await grab(-8);
      for (let i = -7; i <= 9; i++) {
        const d = await grab(i);
        let m = 0, n = 0;
        for (let k = 0; k < d.length; k++) { m += Math.abs(d[k] - q[k]); n += Math.abs(d[k] - 2 * q[k] + p[k]); }
        change.push(m / d.length / 2.55);
        jump.push(n / d.length / 2.55);
        p = q; q = d;
      }
      const mid = (v) => [...v].sort((i, j) => i - j)[v.length >> 1];
      out.push([name, mid(change), Math.max(...change) / mid(change), mid(jump) / mid(change)]);
    }
    return out;
  });
  await browser.close();
  console.log("part        change per frame   worst/typical   flicker");
  for (const [name, step, worst, much] of rows) console.log(`${name.padEnd(10)} ${step.toFixed(2).padStart(13)} %  ${worst.toFixed(2).padStart(14)}  ${much.toFixed(2).padStart(8)}`);
}

const tell = async (e) => {
  problems.push(String(e.stack ?? e));
  if (!shown || shown.isClosed()) return;
  const file = join(tmpdir(), "tower-stuck.png");
  await shown.screenshot({ path: file });
  problems.push(`it was at: ${await shown.evaluate(() => { const g = window.__game, e = g.engine; return JSON.stringify({ floor: e.floor, x: e.x, y: e.y, hp: e.hp, shown: g.hp, mode: g.mode, busy: g.busy, leg: !!g.leg, path: g.path, talk: !!g.hud.goOn, says: document.getElementById("words").innerText }); })}, picture: ${file}`);
};
if (!only || only === "play") await play().catch(tell);
if (!only || only === "flicker") await flicker().catch(tell);
if (!only || only === "speed") for (const [name, dpr] of [["1080p", 1], ["4K", 2]]) await speed(name, dpr).catch(tell);
server.close();
await shown?.context().browser()?.close();
if (problems.length) { console.log(`${problems.length} problems:\n${problems.join("\n")}`); process.exitCode = 1; } else console.log("no problems");
