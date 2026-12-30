# 新新魔塔 Ver 1.1 · 41,688,615 HP 最优路径交互攻略版

> **在线试玩 & 实时交互攻略：** **[https://oggyiu.github.io/xinxin-mota-guide/](https://oggyiu.github.io/xinxin-mota-guide/)**
>
> **3D 木刻版试玩（入口 + 第一层）：** **[https://oggyiu.github.io/xinxin-mota-guide/3d/](https://oggyiu.github.io/xinxin-mota-guide/3d/)**

基于 **新新魔塔 Ver 1.1（极速模式）** 打造的纯静态 HTML5 Canvas 同构复刻与交互式最优通关攻略工具。所有 57 张楼层地图、马尔可夫链极速模式战斗公式、机关事件、商店边际计价及 **41,688,615 HP** 贤者之证冠军路线均已在 Rust 原生引擎与 Node.js 引擎中完成 **0-HP 误差实机校验**。

---

## 核心特性

- **100% 引擎同构（0-HP 误差）**：完整移植极速模式确定性马尔可夫链战斗计算（`js/combat.js`）与全 57 层状态机（`js/engine.js`），逐帧复现 11,021 步原子操作并达成完全一致的终局属性。
- **地图实时可视化指引**：
  - 全怪物精确显伤/回血预测（贤者回血绿色 `+HP`、零伤浅绿 `0`、损血黄/橙、不可破防 `∞`）。
  - 当前攻略目标格脉冲高亮框 + 动态 BFS 虚线寻路指引（跨层自动提示楼梯或一键羽根传送）。
  - 支持方向键 / `WASD`、点击任意格子 BFS 自动寻路、触控方向键。
- **交互式最优路径攻略侧边栏（1,659 宏观步骤 · 8 大阶段）**：
  - **属性窗口护栏（Stat Window Guardrail）**：实时监控贤者 Lv3 关键压攻/压防窗口（如灵骷髅兵 `ATK ≤ 561, DEF ≤ 602+dc`、巨龙 `ATK ≤ 668`、毒龙精确 `ATK ≤ 931`、魔王 `DEF ≤ 1503`），偏离时自动高亮警告并支持一键回正。
  - **步进与自动演示**：支持 `Space` 单步执行、`1× / 2× / 5×` 全程自动演示观看 4,168 万血通关全过程。
  - **8 大阶段一键跳转**：毫秒级加载任意阶段起点的实机校验快照，方便练习或复盘任意中后期分段。
  - **一键复制官方 `.h5route`**：内置 6,724 字符官方录像编码串，可直接导入原版 `h5mota.com/games/xinxin/` 验证回放。

---

## 3D 木刻版（`3d/`）

[![新新魔塔 3D 木刻版](3d/preview.jpg)](https://oggyiu.github.io/xinxin-mota-guide/3d/)

把魔塔刻成一幅可以走进去的木刻版画：线条仿照古斯塔夫·多雷（Gustave Doré）的雕版，全部由光决定粗细；视角、火光与底部石制面板参考初代《暗黑破坏神》。目前可以试玩**主塔入口与第一层**，到通往二层的楼梯为止。

- **规则与 2D 版完全相同**：每一步都由 `js/engine.js` 判定，3D 部分只负责把结果演出来，数值零改动。
- **操作**：点击地面行走，点击怪物、门和物品即可战斗、开门、拾取；也可以用方向键 / `WASD`。滚轮（手机双指）缩放，`Tab` 看全图，`Z` 撤销一步，`M` 开关声音。
- **中英双语、自动存档**，电脑和手机都能玩，需要支持 WebGL 2 的浏览器。
- 同样是纯静态页面，无需构建。模型、声音与字体的制作方法，以及如何继续做下一层，见 [`3d/README.md`](3d/README.md)（英文）。

---

## 三大徽章 0-HP 实机校验成绩单（极速模式）

全部三条路线均已通过 **Rust 原生引擎 (`xinxin-opt verify`) + Node.js 引擎 (`js/engine.js`) + 原版 h5mota Chromium 引擎** 三重 **0-HP 误差**实机校验（`ok=True, won=True, left=0, norank=False`）：

| 徽章路线 | 官方结局 | 最终体力 HP | 终局属性 | 动作数 / 官方录像 |
|---|---|---:|---|---|
| **贤者之证（Sage）** | `贤者之证（最高血量）` | **`41,688,615 HP`** *(Beam-DP + 24核进化)* | `LV 75 · ATK 1051(150) · DEF 1492(5) · AGI 20 · $45 · EXP 10` | `11,021` 步 · `data/route_optimal.h5route` (`6,724` 字符) |
| **勇者之证（Brave）** | `勇者之证（最高血量）` | **`183,879 HP`** *(24核精准2D网格进化)* | `LV 76 · ATK 1066(150) · DEF 1159(15) · AGI 15 · $91 · EXP 12` | `9,549` 步 · `data/route_brave.h5route` (`5,740` 字符) |
| **霸者之证（Tyrant）** | `霸者之证（最高血量）` | **`46,862 HP`** *(Neural+NRPA)* | `LV 79 · ATK 1313(150) · DEF 1031(15) · AGI 15 · $100 · EXP 13` | `10,924` 步 · `data/route_tyrant.h5route` (`6,488` 字符) |

---

## 超高速 Rust 区域事件树求解器（`solver-rs/`）

为彻底消除传统 Python 逐格寻路求解器的 5 大耗时瓶颈，`solver-rs/` 实现了全自动 **57 层地图 → 区域事件依赖树（Region-Event Graph + Dominator Dependency Tree）** 编译器与 24 核并行位掩码优化器，直接把完整 57 层对局从 **~20–49 秒/局** 加速至 **~1.9 ms/局（单核）** 与 **6,433 局/秒（24 核）**：

- **全地图自动编译与支配树剪枝（`solver-rs/src/graph.rs`，`~4.2 ms`）**：
  - 将 `57 × 13 × 13 = 9,633` 格自动压缩为 **`577` 个连通区域**（自动剪除 `40` 个空死胡同区域）与 **`1,186` 个事件/障碍节点**。
  - 自动构建 **Exact Dominator Dependency Tree**（如 `[KeyDoor base24(2..5,11)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV } (~$663 < 门成本 $680) [AUTO-PRUNE]`）与主干/商店最短路径树。
  - 完整 57 层依赖树图谱已导出至 [`docs/game_tree.md`](docs/game_tree.md)。
- **24 核纯位掩码图推演（`solver-rs/src/graph_opt.rs`）**：
  - 零 2D 网格寻路，纯位掩码 O(1) 状态推进 + 零分配马尔可夫链 DP 缓存 + 毒免衰弱连斩 + 终局 `×4` 联合 DP。
  - **24 核实测吞吐**：勇者之证 `60,000` 局仅 `20.1s`（`2,990 局/秒`）；霸者之证 `60,000` 局仅 `9.3s`（**`6,433 局/秒`**，较单线程 Python 提速 **>150,000×–300,000×**）。
- **精确 0-HP 2D 网格具象化（`solver-rs/src/materialize.rs`，`~67–74 ms`）**：
  - 将图上胜出的 Top-K 抽象方案毫秒级还原为 100% 合法的逐格 `route.json`，直接用于原版游戏校验与 `.h5route` 导出。

### 构建与使用 Rust 求解器

```bash
cd solver-rs
cargo build --release

# 1. 导出全 57 层区域事件依赖树（Mermaid + 逐层 Dominator Tree）
./target/release/xinxin-opt dump-tree --out ../docs/game_tree.md

# 2. 查看 57 层压缩统计与单核基准速度
./target/release/xinxin-opt graph-bench

# 3. 24 核并行优化勇者之证 / 霸者之证并自动具象化为 0-HP route.json
./target/release/xinxin-opt graph-opt brave  --trials 60000 --threads 24 --out ../data/route_brave.json
./target/release/xinxin-opt graph-opt tyrant --trials 60000 --threads 24 --out ../data/route_tyrant.json

# 4. 24 核全 57 层精准 2D 网格进化 + 坐标上升（勇者之证世界纪录 183,879 HP！）
./target/release/xinxin-opt brave-wr --prefix ../data/route_optimal.json --prefix-act 2851 --trials 8400 --threads 24 --out ../data/route_brave.json

# 5. 24 核神经网络策略 (OpenAI-ES) + 蒙特卡洛 NRPA 联合训练
./target/release/xinxin-opt neural-mc brave  --es-gens 80 --nrpa-iters 16 --threads 24 --out ../data/route_brave.json
./target/release/xinxin-opt neural-mc tyrant --es-gens 80 --nrpa-iters 16 --threads 24 --out ../data/route_tyrant.json

# 6. 毫秒级 0-HP 实机校验任意路线
./target/release/xinxin-opt verify ../data/route_optimal.json
./target/release/xinxin-opt verify ../data/route_brave.json
./target/release/xinxin-opt verify ../data/route_tyrant.json
```

---

## 快捷键一览

| 按键 | 功能 |
|---|---|
| `↑ ↓ ← →` / `W A S D` | 移动 / 战斗 / 交互 |
| 鼠标点击地图 | BFS 自动寻路并交互 |
| `Space` | 执行当前攻略下一步 |
| `X` | 打开心镜（本层怪物图鉴与精确损血） |
| `F` | 打开黄金色羽根（楼层传送） |
| `G` | 打开快捷商店 |
| `1` / `2` | 使用随意门 / 神剑之证 |
| `Z` / `R` | 撤销一步 / 重置游戏 |

---

## 本地运行与 0-HP 同构验证

无需任何构建步骤（纯原生 HTML5 + ES Modules）：

```bash
# 1. 运行 Node.js 0-HP 误差自动化校验（全 11,021 步 + 1,659 宏观步骤 + 8 阶段跳转）
node tests/verify_parity.mjs

# 2. 本地启动静态服务试玩
python -m http.server 8080
# 浏览器访问 http://127.0.0.1:8080/
```
