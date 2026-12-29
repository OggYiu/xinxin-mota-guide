# The Tower in 3D

**Play it: https://oggyiu.github.io/xinxin-mota-guide/3d/**

The entrance and the first floor of Xinxin Mota as a wood engraving that you can walk through. The lines are cut the way Gustave Doré cut his plates, with the
shader of the make-me-sick project. The view, the light and the panel follow the first Diablo. The rules are those of the 2D version: `js/engine.js` of the main
game decides what a step does, and nothing in this folder changes a number.

No build step: serve the repository (`python -m http.server 8080`) and open `http://127.0.0.1:8080/3d/`. It needs a browser with WebGL 2. `?lang=zh` and `?lang=en`
pick the language.

## The page

| File | What it does |
| --- | --- |
| `js/main.js` | Loads everything, reads mouse, keys and fingers, and draws the frames. A slow computer first loses smooth edges, then resolution |
| `js/game.js` | The game as you see it: asks the rules for every step, then plays walking, fights, doors, talks and stairs. Camera, saved game, end of the level |
| `js/world.js` | One floor with everybody on it, and what the pointer is on |
| `js/floor.js` | Builds a floor from nothing but its map: flagstones, low walls, gothic walls at the back, torches, candles, skulls |
| `js/figures.js`, `js/rig.js` | The hero, the monsters and the people, and how they breathe, walk, strike and die. All movement is worked out, no animation files |
| `js/things.js` | Keys, gems, flasks, doors, flames, lava, splinters, stains, the mark on the ground |
| `js/glsl.js`, `js/engraving.js` | The engraver's hand. Every surface cuts its own white lines, as wide as the light that falls on it. Then the print: ink, paper, outlines, the black rim round a figure |
| `js/light.js` | The light of all torches, worked out on the plan of the floor. Any number of them costs the surfaces nothing |
| `js/hud.js`, `css/style.css` | The stone panel with the two globes, the words, the numbers under the monsters |
| `js/text.js` | Every word, in Chinese and English. **After a change, run `tools/build.sh fonts`: the fonts hold only the characters that are used** |
| `test.html` | A bench for one figure at a time: `test.html?show=hero,zombie&act=strike&scale=300` |

## The next floor

The level ends at the stairs of the floor called `LAST` in `js/game.js`. The second floor would need three more monsters: `skeletonCaptain`, `yellowKnight`, and
`redBat`, for which the bat in red would do. What there is to do for any new floor:

1. Set `LAST` to it, and give it a name, a plate number and a goal in `js/text.js`. The floor itself is built from its map.
2. Whoever lives there and has no figure yet needs one (below), a line in `KINDS` (`js/figures.js`), a line in `FIGHT` (`js/game.js`) and a name in `js/text.js`.
   A creature that isn't in `KINDS` isn't shown, but the rules still know it is there!
3. New things to pick up go into `ITEMS` (`js/things.js`), new doors into `DOORS` (`js/floor.js`). Shops are not made yet.
4. Walk through it with `tools/check.mjs`: add the clicks to `play()`.

## What the tools make

`tools/build.sh` without arguments lists what it can build. It needs Node.js and [uv](https://docs.astral.sh/uv/), and for the kit and the figures
[Blender](https://www.blender.org/) as well (5.3 was used).

**The tower** (`build.sh kit`): `tools/kit/kit.py` builds every stone by hand, 53 pieces from flagstones to the panel. Blender only works out how open each spot is to
the light around it. Every point also carries the direction of its lines and how light its material is: `tools/kit/kitlib.py` explains the format.

**The figures** (`build.sh hero`, `zombie`, `skeleton`, `slime`, `bat`, `oldman`, `merchant`): each began as a picture of a clay statue, `tools/figures/clay/`, made with
GPT Image 2.6 from the words in `tools/figures/prompts/`. No picture of the original game was used. A sculptor turned that picture into a shape of 1.5 million
triangles, and `tools/figures/figure.py` picks the few thousand that matter, finds folds, plates and muscles, gives each its own lines, and hangs it on joints.

```bash
# on Higgsfield, run from 3d/. The clay picture costs 2 credits, the shape 9 (December 2026)
higgsfield generate create gpt_image_2_6 --aspect_ratio 1:1 --resolution 2k --quality high --prompt "$(cat tools/figures/prompts/zombie-front.txt)" --wait --json
higgsfield generate create tripo_h3_1_image_to_3d --image <id of that picture> --texture true --pbr false --wait --json
```

The shape goes to `tools/.cache/sculptures/<name>.glb`. That folder is not in git (40 MB each): on another computer, fetch them again from the Higgsfield library.
The hero had three pictures, from the front, the left and the back, and `tripo_h3_1_multiview_to_3d`. To find where the joints of a new figure are, use
`tools/figures/sheet.py`; the figure then gets an entry in `FIGURES`.

**Packing** (`tools/pack.mjs`, part of both): takes out triangles as long as nothing moves by more than a third of a pixel. 14 MB become 2.8, and
less than half of the triangles are left to draw.

**The sounds** (`build.sh sounds <folder>`): the orders are in `tools/sound/sounds.txt`, for Mirelo SFX 2.0 and ElevenLabs Music 2.5 on Higgsfield.

**The fonts** (`build.sh fonts <folder>`): IM Fell English, UnifrakturCook and Noto Serif SC from Google Fonts, all under the SIL Open Font License.

## Checks

```bash
cd 3d/tools && npm install && cd ../..      # once. Uses the Google Chrome that is installed
node 3d/tools/check.mjs play                # the whole level by mouse and keyboard, compared with the rules after every move
node 3d/tools/check.mjs speed               # alone, or the numbers mean nothing
node 3d/tools/check.mjs flicker             # do the lines stay calm while he walks?
SOFT=1 node 3d/tools/check.mjs play         # the same without a graphics card
AT=https://oggyiu.github.io/xinxin-mota-guide/3d/ node 3d/tools/check.mjs play      # the published page
```

On an Apple M6: 167 frames a second at 1080p, 76 at 4K. Flicker 0.5 to 0.9, where 0.3 to 0.7 is perfectly smooth and random noise gives 1.7.
