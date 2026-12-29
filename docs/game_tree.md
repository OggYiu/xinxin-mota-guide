# 新新魔塔 Ver 1.1 — Whole-Game Region-Event Dependency Tree

Automatically compiled from all **9633 tiles (`57 × 13 × 13`)** in **~4 ms** into:
- **577 active free-walk Regions** (`40` empty dead-end regions auto-pruned)
- **1186 active Event / Blocker Nodes** (`2` zero-value blockers auto-pruned)
- **Exact Dominator Dependency Tree** (`[Blocker] -> {Subtree Rewards}` + series door gold cost)
- **Main-Spine & Shop-Spine Shortest-Path Tree** (automatic key/shop/boss progression routing)

## 1. Macro Progression Dependency Tree (57 Floors)

```mermaid
flowchart TD
  S["main0(6,11) Start"] --> P1["Phase 1: main1..main19"]
  P1 --> SH3["SHOP_3F main3(4,8) & SHOP_7F main7(3,10)"]
  P1 --> FLY["main8(10,8) Fly Wing"]
  FLY --> DROP["OneWay main9(2,7) -> main10(2,7) -> (5,1)"]
  DROP --> ACQ["SHOP_ACQ main15(9,1) Sell RedKeys ($500)"]
  DROP --> APP["main14(2,1) Appraiser & main17(3,1) MOTA1 Portal"]
  P1 --> BP["main20(6,2) BadPrincess -> Pickaxe"]
  BP --> TH["main2(6,2) Thief / SHOP_KEY -> Unlock base1"]
  TH --> B2["base2(6,6) MagicKey"]
  B2 --> M5["MOTA1..MOTA5 -> Choose Emblem (Sage / Brave / Tyrant)"]
  M5 --> B3["Return base2(6,6) -> Unlock base3..base14"]
  B3 --> BSH["SHOP_B5F base5 & SHOP_B7F base7 (+3 LV / +5 DEF) & 10 KeyDoors"]
  B3 --> M6["base9(5,1) WallDoor3 -> MOTA6 (ATK/DEF RedDoors + AGI)"]
  B3 --> B14["base14..base17: SHOP_DOOR, Shield4 (3xRD), Amulet, Sword4 -> MOTA7"]
  B14 --> B18["base18: 4-Corner Bosses -> SpecialDoor#4 -> SuperPotion #1 (x2 HP)"]
  B14 --> M7["MOTA7: SuperPotion #2 (x2 HP)"]
  B18 --> B20["base19..base23: 5x Knives (I337) & 4x GreenKeys"]
  B20 --> M9["base22(11,1) 4x GreenDoor -> MOTA9 (E336 -> Sword5 +150 ac)"]
  B18 --> F10["base17 + base18 Flag10F -> main10(1,1) -> MOTA10 (Shield5, optional)"]
  M9 --> B24["base24(6,1) -> Phase 5 Joint DP -> SuperPotion x4 -> base25 Vamp -> MOTA8 Victory"]
  M7 --> B24
```

## 2. Equipment & Key-Item Unlock Tree (AND/OR Blocker Chains)

Automatically traced from the 57-floor graph (Pass 8), including multi-enemy **AND-gates** (`SpecialDoor#1..#4`) so both humans and the neural/Monte-Carlo optimizer see the exact prerequisites for every weapon, shield, and relic:

```text
[Item: shoes (冰护符) @ base15(3,3)]  (Lava Immunity (0 dmg) | ~$900)
  ├─ ◄── [RedDoor base15(3,4)]
  ├─ ◄── [RedDoor base15(3,5)]
  ├─ ◄── [RedDoor base15(4,5)]
  ├─ ◄── [BlueDoor base15(6,5)]
  ├─ ◄── [Enemy:redGuard base15(7,5)] (HP=1150 ATK=651 DEF=860)
  ├─ ◄── [YellowDoor base15(7,4)]
  ├─ ◄── [YellowDoor base15(7,3)]
  └─ ◄── [Enemy:redGuard base15(7,2)] (HP=1150 ATK=651 DEF=860)
[Item: shield4 (圣光十字盾) @ base15(11,3)]  (+35 DEF, -5 dc | ~$1625)
  ├─ ◄── [RedDoor base15(11,4)]
  ├─ ◄── [RedDoor base15(11,5)]
  ├─ ◄── [RedDoor base15(10,5)]
  ├─ ◄── [BlueDoor base15(8,5)]
  ├─ ◄── [Enemy:redGuard base15(7,5)] (HP=1150 ATK=651 DEF=860)
  ├─ ◄── [YellowDoor base15(7,4)]
  ├─ ◄── [YellowDoor base15(7,3)]
  └─ ◄── [Enemy:redGuard base15(7,2)] (HP=1150 ATK=651 DEF=860)
[Item: knife×5 (神剑之证) @ base10(6,3)]  (+5 Knives -> I337 | ~$2500)
  ├─ ◄── [RedDoor base10(6,4)]
  ├─ ◄── [Enemy:yellowKing base10(6,5)] (HP=635 ATK=600 DEF=500)
  ├─ ◄── [Enemy:magicDragon base10(6,9)] (HP=1350 ATK=891 DEF=668)
  ├─ ◄── [RedDoor base10(6,10)]
  ├─ ◄── [Lava base10(10,11)]
  ├─ ◄── [Enemy:ghostSkeleton base10(11,11)] (HP=295 ATK=404 DEF=282)
  ├─ ◄── [Lava base10(11,5)]
  └─ ◄── [Enemy:brownWizard base10(11,4)] (HP=450 ATK=100 DEF=302)
[Item: sword3 (宝石剑) @ base7(1,8)]  (+30 ATK, +30 ac | ~$1410)
  ├─ ◄── [KeyDoor base7(2,8)]
  ├─ ◄── [Lava base7(3,8)]
  ├─ ◄── [BlueDoor base7(5,11)]
  ├─ ◄── [Enemy:blueGuard base7(6,11)] (HP=775 ATK=220 DEF=310)
  ├─ ◄── [YellowDoor base7(6,8)]
  ├─ ◄── [Enemy:zombieKnight base7(3,2)] (HP=511 ATK=353 DEF=230)
  └─ ◄── [Enemy:blueKnight base7(2,2)] (HP=420 ATK=380 DEF=258)
[Item: sword1 (铁剑) @ main4(4,6)]  (+8 ATK, +10 ac | ~$400)
  └─ ◄── [Enemy:bluePriest main4(3,6)] (HP=65 ATK=10 DEF=5)
[Item: shield3 (皮革之盾) @ main6(1,1)]  (+7 DEF, -5 dc | ~$645)
  ├─ ◄── [Enemy:zombie main6(2,2)] (HP=190 ATK=90 DEF=33)
  ├─ ◄── [Enemy:skeletonSoilder main6(2,3)] (HP=190 ATK=100 DEF=5)
  ├─ ◄── [YellowDoor main6(4,4)]
  ├─ ◄── [Enemy:bigBat main6(2,5)] (HP=66 ATK=55 DEF=12)
  ├─ ◄── [Enemy:yellowGuard main6(2,7)] (HP=85 ATK=40 DEF=55)
  ├─ ◄── [YellowDoor main6(3,7)]
  └─ ◄── [Enemy:blackSlime main6(5,11)] (HP=80 ATK=37 DEF=9)
[Item: shield1 (铁盾) @ main12(8,8)]  (+13 DEF, -5 dc | ~$855)
  ├─ ◄── [SpecialDoor#1 main12(9,8)] (AND-GATE seal #1)
  ├─ ◄── [Enemy:redBat main12(10,8)] (HP=210 ATK=185 DEF=70 | seal #1)
  ├─ ◄── [Enemy:redBat main12(11,8)] (HP=210 ATK=185 DEF=70 | seal #1)
  ├─ ◄── [Enemy:redBat main12(10,9)] (HP=210 ATK=185 DEF=70 | seal #1)
  ├─ ◄── [Enemy:redBat main12(11,9)] (HP=210 ATK=185 DEF=70 | seal #1)
  ├─ ◄── [RedDoor main12(11,7)]
  ├─ ◄── [Enemy:skeletonSoilder main12(11,6)] (HP=190 ATK=100 DEF=5)
  └─ ◄── [Enemy:rock main12(6,6)] (HP=30 ATK=45 DEF=70)
[Item: shield2 (光之盾) @ main17(6,11)]  (+22 DEF, -5 dc | ~$1170)
  ├─ ◄── [Enemy:blueGuard main17(5,11)] (HP=775 ATK=220 DEF=310)
  ├─ ◄── [Enemy:blueGuard main17(4,11)] (HP=775 ATK=220 DEF=310)
  ├─ ◄── [Enemy:brownWizard main17(2,9)] (HP=450 ATK=100 DEF=302)
  ├─ ◄── [YellowDoor main17(5,8)]
  └─ ◄── [Enemy:yellowKnight main17(5,7)] (HP=130 ATK=115 DEF=43)
[Item: sword2 (长剑) @ main18(1,10)]  (+16 ATK, +20 ac | ~$800)
  ├─ ◄── [Enemy:redBat main18(1,11)] (HP=210 ATK=185 DEF=70)
  ├─ ◄── [Enemy:redBat main18(2,11)] (HP=210 ATK=185 DEF=70)
  ├─ ◄── [Enemy:skeletonCaptain main18(4,11)] (HP=290 ATK=170 DEF=23)
  ├─ ◄── [BlueDoor main18(6,11)]
  ├─ ◄── [Enemy:yellowKnight main18(7,11)] (HP=130 ATK=115 DEF=43)
  ├─ ◄── [Enemy:skeletonCaptain main18(8,11)] (HP=290 ATK=170 DEF=23)
  ├─ ◄── [Enemy:yellowKnight main18(9,11)] (HP=130 ATK=115 DEF=43)
  └─ ◄── [Enemy:redBat main18(11,10)] (HP=210 ATK=185 DEF=70)
[Item: sword5 (勇者之剑) @ MOTA9(6,1)]  (+50 ATK, +50 ac | ~$2350)
  ├─ ◄── [RedDoor MOTA9(6,2)]
  ├─ ◄── [RedDoor MOTA9(6,3)]
  └─ ◄── [Enemy:E336 MOTA9(6,6)] (HP=2350 ATK=1400 DEF=930)
[Item: shield5 (勇者之盾) @ MOTA10(6,1)]  (+50 DEF, -5 dc | ~$2150)
  ├─ ◄── [RedDoor MOTA10(6,2)]
  ├─ ◄── [RedDoor MOTA10(6,3)]
  └─ ◄── [Enemy:blackMagician MOTA10(6,4)] (HP=1650 ATK=220 DEF=920)
[Item: superPotion (圣水 ×2 HP) @ base18(6,1)]  (Doubles current HP (save for Phase 8!) | ~$5000)
  ├─ ◄── [SpecialDoor#4 base18(6,2)] (AND-GATE seal #4)
  ├─ ◄── [Enemy:redSwordsman base18(1,1)] (HP=1065 ATK=894 DEF=770 | seal #4)
  ├─ ◄── [Enemy:redSwordsman base18(11,1)] (HP=1065 ATK=894 DEF=770 | seal #4)
  ├─ ◄── [Enemy:redSwordsman base18(1,11)] (HP=1065 ATK=894 DEF=770 | seal #4)
  ├─ ◄── [Enemy:redSwordsman base18(11,11)] (HP=1065 ATK=894 DEF=770 | seal #4)
  ├─ ◄── [Enemy:silverSlime base18(6,3)] (HP=1 ATK=0 DEF=0)
  ├─ ◄── [Enemy:redKnight base18(5,3)] (HP=992 ATK=737 DEF=677)
  └─ ◄── [Lava base18(4,3)]
[Item: sword4 (灵光剑 + MOTA7) @ base17(11,11)]  (+40 ATK, +40 ac + MOTA7 | ~$2200)
  ├─ ◄── [KeyDoor base17(11,10)]
  ├─ ◄── [KeyDoor base17(11,9)]
  ├─ ◄── [Enemy:redWizard base17(11,7)] (HP=875 ATK=120 DEF=513)
  ├─ ◄── [BlueDoor base17(10,7)]
  └─ ◄── [Enemy:brownWizard base17(9,8)] (HP=450 ATK=100 DEF=302)
[Item: magic_amulet (魔法护符) @ base16(1,7)]  (Reduces magic enemy DEF by DEF/3 ($700) | ~$1400)
  ├─ ◄── [KeyDoor base16(1,8)]
  └─ ◄── [Enemy:brownWizard base16(1,10)] (HP=450 ATK=100 DEF=302)
[Item: fly (黄金色羽根) @ main8(10,8)]  (Full-tower Teleport | ~$3000)
  ├─ ◄── [Enemy:grayPriest main8(10,10)] (HP=190 ATK=20 DEF=20)
  ├─ ◄── [Enemy:bluePriest main8(8,10)] (HP=65 ATK=10 DEF=5)
  ├─ ◄── [Enemy:slimeMan main8(4,10)] (HP=90 ATK=79 DEF=24)
  └─ ◄── [Enemy:bigBat main8(1,9)] (HP=66 ATK=55 DEF=12)
[Item: superPotion (圣水 ×2 HP) @ MOTA7(6,1)]  (Doubles current HP (save for Phase 8!) | ~$5000)
  ├─ ◄── [Enemy:silverSlime MOTA7(6,4)] (HP=1 ATK=0 DEF=0)
  ├─ ◄── [BlueDoor MOTA7(6,5)]
  └─ ◄── [YellowDoor MOTA7(6,7)]
```

## 3. Exact Single-Blocker Dominator Tree by Floor (`[Blocker] -> Subtree Rewards`)

Every entry below is computed automatically via exact graph reachability without `node` (Pass 6 Dominator Tree). Branches marked `AUTO-PRUNE` cost more in series door gold than their entire dominated subtree loot!

### Floor `base24`
```text
  ├─ [PortalBase24To25 base24(6,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [NpcAgi3 base24(1,11)] -> Multi-path / Shared Room
  ├─ [KeyDoor base24(2,11)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV }  [AUTO-PRUNE: cost $680 > value $663]
  ├─ [KeyDoor base24(3,11)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV }  (value ~$663 vs door cost $510, 1 reg)
  ├─ [KeyDoor base24(4,11)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV }  (value ~$663 vs door cost $340, 1 reg)
  ├─ [KeyDoor base24(5,11)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV }  (value ~$663 vs door cost $170, 1 reg)
```
### Floor `base23`
```text
  ├─ [BlueDoor base23(3,6)] [MAIN-SPINE] -> { +1 GK }  (value ~$400 vs door cost $80, 1 reg)
```
### Floor `base22`
```text
  ├─ [PortalBase22Mota9 base22(11,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [GreenDoor base22(11,2)] [MAIN-SPINE] -> { +50 ATK, +50 ac }  (value ~$2350 vs door cost $1000, 3 reg)
  ├─ [GreenDoor base22(11,3)] [MAIN-SPINE] -> { +50 ATK, +50 ac }  (value ~$2350 vs door cost $1000, 3 reg)
  ├─ [YellowDoor base22(1,4)] -> { +2 DEF, +1 RK }  (value ~$570 vs door cost $20, 2 reg)
  ├─ [GreenDoor base22(11,4)] [MAIN-SPINE] -> { +50 ATK, +50 ac }  (value ~$2350 vs door cost $1000, 3 reg)
  ├─ [YellowDoor base22(1,8)] -> { +4 ATK }  (value ~$140 vs door cost $20, 2 reg)
  ├─ [YellowDoor base22(11,8)] [MAIN-SPINE] -> PROGRESSION (20 regions, shops=0000000)
```
### Floor `base21`
```text
  ├─ [BlueDoor base21(11,2)] [MAIN-SPINE] -> PROGRESSION (42 regions, shops=0000000)
  ├─ [YellowDoor base21(4,3)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [YellowDoor base21(4,4)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [YellowDoor base21(4,5)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [YellowDoor base21(4,6)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [KeyDoor base21(2,7)] -> { +2 ATK, +400 HP }  [AUTO-PRUNE: cost $680 > value $203]
  ├─ [YellowDoor base21(4,7)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [YellowDoor base21(8,7)] [MAIN-SPINE] -> PROGRESSION (38 regions, shops=0000000)
  ├─ [YellowDoor base21(9,7)] [MAIN-SPINE] -> PROGRESSION (38 regions, shops=0000000)
  ├─ [YellowDoor base21(10,7)] [MAIN-SPINE] -> PROGRESSION (38 regions, shops=0000000)
  ├─ [KeyDoor base21(2,8)] -> { +2 ATK, +400 HP }  [AUTO-PRUNE: cost $510 > value $203]
  ├─ [YellowDoor base21(4,8)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
  ├─ [KeyDoor base21(1,9)] -> { +2 ATK, +400 HP }  (value ~$203 vs door cost $170, 1 reg)
  ├─ [KeyDoor base21(2,9)] -> { +2 ATK, +400 HP }  [AUTO-PRUNE: cost $340 > value $203]
  ├─ [YellowDoor base21(4,9)] [MAIN-SPINE] -> PROGRESSION (46 regions, shops=0000000)
```
### Floor `base20`
```text
  ├─ [KeyDoor base20(2,1)] -> { +2 DEF }  [AUTO-PRUNE: cost $170 > value $70]
  ├─ [KeyDoor base20(11,2)] -> { +2 DEF }  [AUTO-PRUNE: cost $170 > value $70]
  ├─ [BlueDoor base20(3,3)] -> { +2 ATK, +4 DEF }  [AUTO-PRUNE: cost $250 > value $210]
  ├─ [YellowDoor base20(8,5)] [MAIN-SPINE] -> PROGRESSION (60 regions, shops=0000000)
  ├─ [YellowDoor base20(4,7)] [MAIN-SPINE] -> PROGRESSION (50 regions, shops=0000000)
  ├─ [BlueDoor base20(9,9)] [MAIN-SPINE] -> { +2 DEF, +800 HP, +1 GK }  (value ~$736 vs door cost $250, 2 reg)
  ├─ [KeyDoor base20(1,10)] -> { +2 ATK }  [AUTO-PRUNE: cost $170 > value $70]
  ├─ [KeyDoor base20(11,10)] -> { +2 DEF }  [AUTO-PRUNE: cost $170 > value $70]
```
### Floor `base19`
```text
  ├─ [KeyDoor base19(3,11)] -> { +2 ATK, +2 DEF }  [AUTO-PRUNE: cost $340 > value $140]
  ├─ [KeyDoor base19(4,11)] -> { +2 ATK, +2 DEF }  [AUTO-PRUNE: cost $170 > value $140]
```
### Floor `base18`
```text
  ├─ [SpecialDoor#4 base18(6,2)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [NpcBase18Flag10 base18(4,8)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `base17`
```text
  ├─ [YellowDoor base17(11,2)] [MAIN-SPINE] -> { +2 ATK, +37 DEF, -5 dc, +750 HP, +$200, +5 YK, +2 BK, SHOES }  (value ~$3275 vs door cost $3260, 14 reg)
  ├─ [YellowDoor base17(8,3)] [MAIN-SPINE] -> { +2 ATK, +41 DEF, -5 dc, +1050 HP, +$200, +5 YK, +2 BK, SHOES }  (value ~$3515 vs door cost $3300, 24 reg)
  ├─ [YellowDoor base17(2,4)] -> { +300 HP }  (value ~$100 vs door cost $20, 2 reg)
  ├─ [YellowDoor base17(8,4)] [MAIN-SPINE] -> { +2 ATK, +41 DEF, -5 dc, +1050 HP, +$200, +5 YK, +2 BK, SHOES }  (value ~$3515 vs door cost $3320, 24 reg)
  ├─ [BlueDoor base17(6,7)] [MAIN-SPINE] -> PROGRESSION (84 regions, shops=0000000)
  ├─ [BlueDoor base17(10,7)] [MAIN-SPINE] -> PROGRESSION (8 regions, shops=0000000)
  ├─ [KeyDoor base17(11,9)] [MAIN-SPINE] -> PROGRESSION (7 regions, shops=0000000)
  ├─ [KeyDoor base17(11,10)] [MAIN-SPINE] -> PROGRESSION (7 regions, shops=0000000)
  ├─ [NpcBase17Flag10 base17(1,11)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [PortalBase17Mota7 base17(11,11)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `base16`
```text
  ├─ [YellowDoor base16(6,5)] -> { +2 YK, +1 BK }  (value ~$120 vs door cost $20, 2 reg)
  ├─ [YellowDoor base16(8,5)] -> { +2 ATK, +2 DEF, +1 BK }  (value ~$220 vs door cost $20, 1 reg)
  ├─ [NpcBase16Amulet base16(1,7)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `base15`
```text
  ├─ [YellowDoor base15(7,3)] [MAIN-SPINE] -> { +35 DEF, -5 dc, +450 HP, +3 YK, SHOES }  (value ~$2635 vs door cost $3200, 4 reg)
  ├─ [RedDoor base15(3,4)] [MAIN-SPINE] -> { SHOES }  (value ~$800 vs door cost $500, 1 reg)
  ├─ [YellowDoor base15(7,4)] [MAIN-SPINE] -> { +35 DEF, -5 dc, +450 HP, +3 YK, SHOES }  (value ~$2635 vs door cost $3180, 4 reg)
  ├─ [RedDoor base15(11,4)] [MAIN-SPINE] -> { +35 DEF, -5 dc }  (value ~$1625 vs door cost $500, 1 reg)
  ├─ [RedDoor base15(3,5)] [MAIN-SPINE] -> { SHOES }  (value ~$800 vs door cost $1000, 1 reg)
  ├─ [RedDoor base15(4,5)] [MAIN-SPINE] -> { SHOES }  (value ~$800 vs door cost $1500, 1 reg)
  ├─ [BlueDoor base15(6,5)] [MAIN-SPINE] -> { +450 HP, SHOES }  (value ~$950 vs door cost $1580, 2 reg)
  ├─ [BlueDoor base15(8,5)] [MAIN-SPINE] -> { +35 DEF, -5 dc, +3 YK }  (value ~$1685 vs door cost $1580, 2 reg)
  ├─ [RedDoor base15(10,5)] [MAIN-SPINE] -> { +35 DEF, -5 dc }  (value ~$1625 vs door cost $1500, 1 reg)
  ├─ [RedDoor base15(11,5)] [MAIN-SPINE] -> { +35 DEF, -5 dc }  (value ~$1625 vs door cost $1000, 1 reg)
```
### Floor `base14`
```text
  ├─ [KeyDoor base14(5,1)] -> { +2 DEF }  [AUTO-PRUNE: cost $170 > value $70]
  ├─ [YellowDoor base14(2,7)] -> { +550 HP }  (value ~$183 vs door cost $20, 1 reg)
  ├─ [YellowDoor base14(6,7)] -> { +1 YK, +1 BK }  (value ~$100 vs door cost $20, 1 reg)
  ├─ [RedDoor base14(2,9)] [MAIN-SPINE] -> { +2 DEF, +1 AGI }  (value ~$370 vs door cost $500, 1 reg)
  ├─ [RedDoor base14(6,9)] [SHOP-SPINE] -> { +2 ATK }  (value ~$70 vs door cost $500, 2 reg)
  ├─ [UpgradeLv3(2) base14(3,11)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [Shop(6) base14(7,11)] [SHOP-SPINE] -> Multi-path / Shared Room
```
### Floor `base12`
```text
  ├─ [YellowDoor base12(1,2)] -> { +1 RK }  (value ~$500 vs door cost $20, 1 reg)
  ├─ [SpecialDoor#3 base12(8,3)] -> Multi-path / Shared Room
  ├─ [YellowDoor base12(9,8)] -> { +300 HP, +2 YK }  (value ~$140 vs door cost $20, 2 reg)
  ├─ [YellowDoor base12(10,8)] -> { +300 HP, +2 YK }  (value ~$140 vs door cost $40, 2 reg)
```
### Floor `base11`
```text
  ├─ [SpecialDoor#2 base11(10,4)] -> Multi-path / Shared Room
  ├─ [BlueDoor base11(2,5)] -> { +4 YK }  (value ~$80 vs door cost $80, 2 reg)
  ├─ [YellowDoor base11(6,7)] -> { +2 YK }  (value ~$40 vs door cost $40, 2 reg)
  ├─ [YellowDoor base11(6,8)] -> { +2 YK }  (value ~$40 vs door cost $20, 2 reg)
```
### Floor `base10`
```text
  ├─ [RedDoor base10(6,4)] [MAIN-SPINE] -> { +5 KNIFE }  (value ~$3000 vs door cost $500, 1 reg)
  ├─ [BlueDoor base10(5,5)] -> { +6 ATK, +2 YK, +1 BK, +1 RK }  (value ~$830 vs door cost $100, 2 reg)
  ├─ [BlueDoor base10(7,5)] -> { +6 DEF, +600 HP }  (value ~$410 vs door cost $100, 2 reg)
  ├─ [YellowDoor base10(3,6)] -> { +6 ATK }  (value ~$210 vs door cost $20, 1 reg)
  ├─ [YellowDoor base10(9,6)] -> { +6 DEF }  (value ~$210 vs door cost $20, 1 reg)
  ├─ [RedDoor base10(6,10)] [MAIN-SPINE] -> { +6 ATK, +6 DEF, +600 HP, +2 YK, +1 BK, +1 RK, +5 KNIFE }  (value ~$4240 vs door cost $1200, 6 reg)
```
### Floor `base9`
```text
  ├─ [NpcBase9Doctor base9(1,1)] -> Multi-path / Shared Room
  ├─ [KeyDoor base9(3,1)] [MAIN-SPINE] -> PROGRESSION (6 regions, shops=0000000)
  ├─ [PortalBase9Mota6 base9(5,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [BlueDoor base9(3,3)] [MAIN-SPINE] -> PROGRESSION (8 regions, shops=0000000)
  ├─ [BlueDoor base9(10,3)] -> { +4 DEF }  (value ~$140 vs door cost $80, 1 reg)
  ├─ [YellowDoor base9(6,4)] [MAIN-SPINE] -> PROGRESSION (10 regions, shops=0000000)
  ├─ [BlueDoor base9(11,6)] -> { +1 RK }  (value ~$500 vs door cost $80, 1 reg)
```
### Floor `base8`
```text
  ├─ [YellowDoor base8(11,4)] [SHOP-SPINE] -> PROGRESSION (230 regions, shops=1000000)
  ├─ [KeyDoor base8(2,5)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV }  (value ~$663 vs door cost $170, 1 reg)
  ├─ [BlueDoor base8(9,6)] -> { +2 ATK, +2 DEF, +400 HP }  (value ~$273 vs door cost $80, 1 reg)
  ├─ [YellowDoor base8(4,7)] [SHOP-SPINE] -> PROGRESSION (223 regions, shops=1000000)
  ├─ [YellowDoor base8(1,8)] [SHOP-SPINE] -> PROGRESSION (224 regions, shops=1000000)
  ├─ [YellowDoor base8(10,8)] [SHOP-SPINE] -> PROGRESSION (229 regions, shops=1000000)
  ├─ [YellowDoor base8(1,9)] [SHOP-SPINE] -> PROGRESSION (224 regions, shops=1000000)
```
### Floor `base7`
```text
  ├─ [YellowDoor base7(7,2)] -> { +400 HP }  (value ~$133 vs door cost $20, 2 reg)
  ├─ [Shop(3) base7(3,4)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [BlueDoor base7(5,5)] [SHOP-SPINE] -> PROGRESSION (235 regions, shops=1001000)
  ├─ [YellowDoor base7(11,5)] -> { +$200 }  (value ~$200 vs door cost $20, 2 reg)
  ├─ [KeyDoor base7(2,8)] [MAIN-SPINE] -> { +30 ATK, +30 ac }  (value ~$1410 vs door cost $170, 1 reg)
  ├─ [NpcBase7Keydoors base7(4,8)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor base7(6,8)] [MAIN-SPINE] -> { +30 ATK, +30 ac, +150 HP, +2 YK }  (value ~$1500 vs door cost $310, 5 reg)
  ├─ [YellowDoor base7(7,9)] [MAIN-SPINE] -> { +150 HP }  (value ~$50 vs door cost $40, 2 reg)
  ├─ [UpgradeLv2(1) base7(11,9)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [BlueDoor base7(5,11)] [MAIN-SPINE] -> { +30 ATK, +30 ac, +2 YK }  (value ~$1450 vs door cost $250, 2 reg)
  ├─ [YellowDoor base7(9,11)] [MAIN-SPINE] -> { +150 HP }  (value ~$50 vs door cost $20, 1 reg)
```
### Floor `base6`
```text
  ├─ [YellowDoor base6(3,4)] -> { +150 HP, +1 YK }  (value ~$70 vs door cost $20, 3 reg)
  ├─ [YellowDoor base6(9,4)] [SHOP-SPINE] -> PROGRESSION (260 regions, shops=1001000)
  ├─ [YellowDoor base6(10,4)] [SHOP-SPINE] -> PROGRESSION (260 regions, shops=1001000)
  ├─ [YellowDoor base6(10,6)] -> { +1 BK }  (value ~$80 vs door cost $20, 2 reg)
  ├─ [YellowDoor base6(2,7)] [SHOP-SPINE] -> PROGRESSION (253 regions, shops=1001000)
  ├─ [YellowDoor base6(5,7)] [SHOP-SPINE] -> PROGRESSION (256 regions, shops=1001000)
  ├─ [YellowDoor base6(6,7)] [SHOP-SPINE] -> PROGRESSION (256 regions, shops=1001000)
  ├─ [YellowDoor base6(7,7)] [SHOP-SPINE] -> PROGRESSION (257 regions, shops=1001000)
  ├─ [YellowDoor base6(4,10)] [SHOP-SPINE] -> PROGRESSION (254 regions, shops=1001000)
```
### Floor `base5`
```text
  ├─ [YellowDoor base5(11,4)] [SHOP-SPINE] -> PROGRESSION (264 regions, shops=1001000)
  ├─ [YellowDoor base5(8,7)] [SHOP-SPINE] -> PROGRESSION (265 regions, shops=1001000)
  ├─ [YellowDoor base5(3,8)] -> { +2 ATK, +2 DEF, +150 HP, +1 YK }  (value ~$210 vs door cost $20, 1 reg)
  ├─ [Shop(1) base5(10,8)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor base5(6,9)] [SHOP-SPINE] -> PROGRESSION (267 regions, shops=1001010)
  ├─ [YellowDoor base5(7,9)] [SHOP-SPINE] -> PROGRESSION (266 regions, shops=1001010)
```
### Floor `base4`
```text
  ├─ [YellowDoor base4(5,7)] -> { +750 HP, +2 YK }  (value ~$290 vs door cost $40, 2 reg)
  ├─ [YellowDoor base4(6,8)] -> { +150 HP, +2 YK }  (value ~$90 vs door cost $20, 1 reg)
```
### Floor `base3`
```text
  ├─ [YellowDoor base3(8,5)] -> { +2 ATK, +2 DEF, +150 HP }  (value ~$190 vs door cost $20, 1 reg)
  ├─ [YellowDoor base3(6,6)] -> { +2 ATK, +2 DEF, +900 HP, +6 YK }  (value ~$560 vs door cost $60, 6 reg)
  ├─ [YellowDoor base3(8,7)] -> { +3 YK }  (value ~$60 vs door cost $20, 1 reg)
  ├─ [BlueDoor base3(6,10)] -> { +2 ATK, +2 DEF, +900 HP, +6 YK }  (value ~$560 vs door cost $140, 7 reg)
```
### Floor `base2`
```text
  ├─ [YellowDoor base2(6,4)] -> { empty / enemies only }  [AUTO-PRUNE: cost $20 > value $0]
  ├─ [YellowDoor base2(4,6)] [SHOP-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $20, 1 reg)
  ├─ [NpcBase2MagicKey base2(6,6)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor base2(8,6)] -> { empty / enemies only }  [AUTO-PRUNE: cost $20 > value $0]
  ├─ [YellowDoor base2(6,8)] -> { empty / enemies only }  [AUTO-PRUNE: cost $20 > value $0]
```
### Floor `base1`
```text
  ├─ [BlueDoor base1(8,5)] -> { +2 ATK, +150 HP, +1 BK }  (value ~$200 vs door cost $80, 6 reg)
  ├─ [BlueDoor base1(4,7)] -> { +400 HP, +2 YK, +1 BK, +1 RK }  (value ~$753 vs door cost $80, 5 reg)
```
### Floor `main0`
```text
  ├─ [UpgradeLv2(2) main0(9,2)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `main1`
```text
  ├─ [UpgradeLv2(3) main1(2,2)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [BlueDoor main1(3,7)] -> { +2 ATK, +2 DEF, +300 HP, +1 YK }  (value ~$260 vs door cost $80, 2 reg)
  ├─ [YellowDoor main1(10,8)] -> { +2 YK, +1 RK }  (value ~$540 vs door cost $20, 1 reg)
```
### Floor `main2`
```text
  ├─ [Shop(4) main2(6,2)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [RedDoor main2(3,5)] [SHOP-SPINE] -> { +2 ATK, +2 DEF, +300 HP }  (value ~$240 vs door cost $500, 2 reg)
  ├─ [RedDoor main2(5,6)] [SHOP-SPINE] -> PROGRESSION (6 regions, shops=0010000)
  ├─ [YellowDoor main2(2,7)] -> { +2 RK }  (value ~$1000 vs door cost $20, 1 reg)
  ├─ [YellowDoor main2(4,7)] -> { +2 ATK, +2 DEF, +1 YK, +1 BK }  (value ~$240 vs door cost $20, 1 reg)
```
### Floor `main3`
```text
  ├─ [BlueDoor main3(7,6)] [MAIN-SPINE] -> { +8 ATK, +10 ac }  (value ~$400 vs door cost $80, 3 reg)
  ├─ [Shop(0) main3(4,8)] [SHOP-SPINE] -> Multi-path / Shared Room
```
### Floor `main4`
```text
  ├─ [YellowDoor main4(4,3)] -> { +400 HP }  (value ~$133 vs door cost $20, 1 reg)
  ├─ [NpcMain4Hp main4(7,4)] -> Multi-path / Shared Room
  ├─ [BlueDoor main4(9,9)] -> { +1 YK, +1 BK }  (value ~$100 vs door cost $80, 2 reg)
```
### Floor `main5`
```text
  ├─ [NpcMain5Atk main5(8,1)] -> Multi-path / Shared Room
  ├─ [YellowDoor main5(3,7)] -> { +2 ATK, +2 DEF, +1 AGI, +1 RK }  (value ~$940 vs door cost $20, 1 reg)
  ├─ [NpcMain5FreePass main5(6,11)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `main7`
```text
  ├─ [RedDoor main7(3,2)] -> Multi-path / Shared Room
  ├─ [YellowDoor main7(6,3)] -> { +3 YK }  (value ~$60 vs door cost $20, 1 reg)
  ├─ [YellowDoor main7(8,4)] -> { +550 HP }  (value ~$183 vs door cost $20, 2 reg)
  ├─ [Shop(2) main7(3,10)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor main7(10,10)] -> { +550 HP }  (value ~$183 vs door cost $40, 5 reg)
  ├─ [BlueDoor main7(5,11)] [SHOP-SPINE] -> { +2 ATK, +2 DEF }  (value ~$140 vs door cost $80, 1 reg)
```
### Floor `main8`
```text
  ├─ [BlueDoor main8(5,6)] -> { +4 ATK, +800 HP, +1 YK }  (value ~$426 vs door cost $80, 1 reg)
  ├─ [BlueDoor main8(7,6)] -> { +4 DEF, +300 HP, +1 YK }  (value ~$260 vs door cost $80, 1 reg)
  ├─ [NpcMain8Fly main8(10,8)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `main9`
```text
  ├─ [BlueDoor main9(3,5)] -> { +400 HP, +2 YK }  (value ~$173 vs door cost $80, 1 reg)
  ├─ [OneWayMain9To10 main9(2,7)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor main9(4,9)] [SHOP-SPINE] -> PROGRESSION (486 regions, shops=1101010)
```
### Floor `main10`
```text
  ├─ [PortalMain10Mota10 main10(1,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [KeyDoor main10(2,1)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1170, 2 reg)
  ├─ [KeyDoor main10(2,2)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1340, 2 reg)
  ├─ [KeyDoor main10(2,3)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1510, 2 reg)
  ├─ [KeyDoor main10(2,4)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1680, 2 reg)
  ├─ [KeyDoor main10(2,5)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1850, 2 reg)
  ├─ [KeyDoor main10(2,6)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $2020, 2 reg)
```
### Floor `main11`
```text
  ├─ [RedDoor main11(3,4)] [MAIN-SPINE] -> { +7 ATK, +7 DEF, +950 HP, +1 LV, +1 GK }  (value ~$1386 vs door cost $500, 3 reg)
  ├─ [RedDoor main11(5,6)] -> Multi-path / Shared Room
```
### Floor `main12`
```text
  ├─ [BlueDoor main12(11,3)] -> { +2 DEF }  [AUTO-PRUNE: cost $80 > value $70]
  ├─ [YellowDoor main12(3,7)] -> { +1 YK, +1 BK, +1 RK }  (value ~$600 vs door cost $20, 2 reg)
  ├─ [RedDoor main12(11,7)] [MAIN-SPINE] -> { +13 DEF, -5 dc, +1 BK, +1 RK }  (value ~$1435 vs door cost $500, 2 reg)
  ├─ [SpecialDoor#1 main12(9,8)] [MAIN-SPINE] -> Multi-path / Shared Room
```
### Floor `main13`
```text
  ├─ [BlueDoor main13(8,2)] -> { +2 DEF }  [AUTO-PRUNE: cost $80 > value $70]
  ├─ [BlueDoor main13(7,4)] [SHOP-SPINE] -> PROGRESSION (436 regions, shops=1101010)
  ├─ [YellowDoor main13(9,5)] -> { +700 HP }  (value ~$233 vs door cost $20, 3 reg)
  ├─ [YellowDoor main13(4,8)] -> { +1 BK }  (value ~$80 vs door cost $20, 2 reg)
```
### Floor `main14`
```text
  ├─ [NpcMain14Appraise main14(2,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor main14(9,1)] -> { +5 ATK, +5 DEF, +400 HP, +1 LV, +1 YK }  (value ~$683 vs door cost $20, 2 reg)
  ├─ [BlueDoor main14(9,5)] [SHOP-SPINE] -> PROGRESSION (416 regions, shops=1101010)
  ├─ [BlueDoor main14(3,6)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $80, 4 reg)
  ├─ [YellowDoor main14(4,7)] [SHOP-SPINE] -> PROGRESSION (424 regions, shops=1101010)
  ├─ [BlueDoor main14(3,8)] -> { +2 ATK, +2 DEF }  (value ~$140 vs door cost $80, 3 reg)
```
### Floor `main15`
```text
  ├─ [Shop(5) main15(9,1)] [SHOP-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor main15(10,4)] [SHOP-SPINE] -> { +2 ATK, +1 RK }  (value ~$570 vs door cost $20, 1 reg)
  ├─ [BlueDoor main15(2,5)] -> { +2 DEF, +550 HP }  (value ~$253 vs door cost $80, 4 reg)
  ├─ [RedDoor main15(6,6)] [MAIN-SPINE] -> PROGRESSION (53 regions, shops=0000000)
  ├─ [YellowDoor main15(7,8)] [SHOP-SPINE] -> PROGRESSION (355 regions, shops=1101010)
```
### Floor `main16`
```text
  ├─ [YellowDoor main16(6,7)] [MAIN-SPINE] -> { +4 ATK, +30 DEF, -5 dc, +750 HP, +$200, +1 BK, +1 RK }  (value ~$2620 vs door cost $280, 15 reg)
```
### Floor `main17`
```text
  ├─ [PortalMain17Mota1 main17(3,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [YellowDoor main17(5,8)] [MAIN-SPINE] -> { +22 DEF, -5 dc, +150 HP, +$200 }  (value ~$1420 vs door cost $20, 3 reg)
```
### Floor `main18`
```text
  ├─ [BlueDoor main18(9,5)] -> { +2 ATK, +6 DEF, +300 HP, +1 RK }  (value ~$880 vs door cost $160, 2 reg)
  ├─ [YellowDoor main18(11,8)] [SHOP-SPINE] -> PROGRESSION (328 regions, shops=1001010)
  ├─ [BlueDoor main18(7,9)] -> { +2 ATK, +6 DEF, +300 HP, +1 RK }  (value ~$880 vs door cost $240, 4 reg)
  ├─ [BlueDoor main18(6,11)] [SHOP-SPINE] -> PROGRESSION (326 regions, shops=1001010)
```
### Floor `main19`
```text
  ├─ [UpgradeLv3(3) main19(5,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [BlueDoor main19(2,8)] [MAIN-SPINE] -> { +4 ATK, +800 HP, +1 GK }  (value ~$806 vs door cost $80, 1 reg)
  ├─ [BlueDoor main19(10,8)] -> { +4 DEF, +300 HP, +1 RK }  (value ~$740 vs door cost $80, 1 reg)
```
### Floor `main20`
```text
  ├─ [BossMain20Princess main20(6,2)] [SHOP-SPINE] -> Multi-path / Shared Room
```
### Floor `MOTA1`
```text
  ├─ [RedDoor MOTA1(1,5)] -> { +2 ATK }  [AUTO-PRUNE: cost $500 > value $70]
  ├─ [RedDoor MOTA1(6,5)] [MAIN-SPINE] -> PROGRESSION (43 regions, shops=0000000)
  ├─ [RedDoor MOTA1(11,5)] -> { +2 DEF }  [AUTO-PRUNE: cost $500 > value $70]
  ├─ [YellowDoor MOTA1(6,8)] [MAIN-SPINE] -> PROGRESSION (50 regions, shops=0000000)
```
### Floor `MOTA2`
```text
  ├─ [RedDoor MOTA2(6,5)] -> { +1 YK }  [AUTO-PRUNE: cost $500 > value $20]
  ├─ [YellowDoor MOTA2(6,7)] -> { +2 ATK, +400 HP }  (value ~$203 vs door cost $20, 2 reg)
```
### Floor `MOTA5`
```text
  ├─ [EmblemPickup(1) MOTA5(1,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [EmblemPickup(3) MOTA5(6,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [EmblemPickup(2) MOTA5(11,1)] [MAIN-SPINE] -> Multi-path / Shared Room
  ├─ [RedDoor MOTA5(1,5)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $500, 1 reg)
  ├─ [RedDoor MOTA5(6,5)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $500, 1 reg)
  ├─ [RedDoor MOTA5(11,5)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $500, 1 reg)
  ├─ [BlueDoor MOTA5(6,6)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $580, 1 reg)
  ├─ [BlueDoor MOTA5(5,7)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $580, 2 reg)
  ├─ [YellowDoor MOTA5(6,7)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $1760, 5 reg)
  ├─ [BlueDoor MOTA5(7,7)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $580, 2 reg)
  ├─ [YellowDoor MOTA5(6,8)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $1780, 5 reg)
  ├─ [YellowDoor MOTA5(6,9)] [MAIN-SPINE] -> { empty / enemies only }  (value ~$0 vs door cost $1800, 5 reg)
```
### Floor `MOTA6`
```text
  ├─ [RedDoor MOTA6(2,5)] -> { empty / enemies only }  [AUTO-PRUNE: cost $500 > value $0]
  ├─ [RedDoor MOTA6(10,5)] -> { +1200 HP }  [AUTO-PRUNE: cost $500 > value $400]
  ├─ [RedDoor MOTA6(4,7)] -> { +16 DEF }  (value ~$560 vs door cost $500, 1 reg)
  ├─ [RedDoor MOTA6(8,7)] -> { +16 ATK }  (value ~$560 vs door cost $500, 1 reg)
```
### Floor `MOTA7`
```text
  ├─ [NpcAgi3 MOTA7(11,1)] -> Multi-path / Shared Room
  ├─ [BlueDoor MOTA7(1,5)] -> { +2 DEF, +$400 }  (value ~$470 vs door cost $80, 1 reg)
  ├─ [BlueDoor MOTA7(6,5)] [MAIN-SPINE] -> { +$400 }  (value ~$400 vs door cost $80, 1 reg)
  ├─ [BlueDoor MOTA7(11,5)] -> { +3 AGI, +$400 }  (value ~$1300 vs door cost $80, 1 reg)
  ├─ [BlueDoor MOTA7(1,7)] -> { +2 ATK }  [AUTO-PRUNE: cost $80 > value $70]
  ├─ [YellowDoor MOTA7(6,7)] [MAIN-SPINE] -> PROGRESSION (6 regions, shops=0000000)
  ├─ [BlueDoor MOTA7(11,7)] -> { +1 AGI }  (value ~$300 vs door cost $80, 1 reg)
```
### Floor `MOTA9`
```text
  ├─ [RedDoor MOTA9(6,2)] [MAIN-SPINE] -> { +50 ATK, +50 ac }  (value ~$2350 vs door cost $500, 1 reg)
  ├─ [RedDoor MOTA9(6,3)] [MAIN-SPINE] -> { +50 ATK, +50 ac }  (value ~$2350 vs door cost $1000, 1 reg)
```
### Floor `MOTA10`
```text
  ├─ [RedDoor MOTA10(6,2)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $500, 1 reg)
  ├─ [RedDoor MOTA10(6,3)] [MAIN-SPINE] -> { +50 DEF, -5 dc }  (value ~$2150 vs door cost $1000, 1 reg)
```
