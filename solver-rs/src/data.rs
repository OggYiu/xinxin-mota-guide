#![allow(dead_code)]
use std::collections::HashMap;
use std::fs;

pub const NUM_FLOORS: usize = 57;
pub const FLOOR_CELLS: usize = 169;
pub const TOTAL_CELLS: usize = NUM_FLOORS * FLOOR_CELLS;
pub const MAX_BLOCKS: usize = 360;
pub const NO_DEST: u16 = 0xFFFF;

// Block classes
pub const CLS_TERRAIN: u8 = 0;
pub const CLS_ANIMATE: u8 = 1;
pub const CLS_ITEM: u8 = 2;
pub const CLS_NPC: u8 = 3;
pub const CLS_ENEMY: u8 = 4;

// Compact item slot indices in GameState.items
pub const IT_YELLOW_KEY: usize = 0;
pub const IT_BLUE_KEY: usize = 1;
pub const IT_RED_KEY: usize = 2;
pub const IT_GREEN_KEY: usize = 3;
pub const IT_BOOK: usize = 4;
pub const IT_FLY: usize = 5;
pub const IT_MAGIC_KEY: usize = 6;
pub const IT_PICKAXE: usize = 7;
pub const IT_SHOES: usize = 8;
pub const IT_AMULET: usize = 9;
pub const IT_KNIFE: usize = 10;
pub const IT_I337: usize = 11;
pub const IT_KEYDOOR: usize = 12;
pub const IT_CROSS: usize = 13;
pub const IT_PROOF_BRAVE: usize = 14;
pub const IT_PROOF_SAGE: usize = 15;
pub const IT_PROOF_TYRANT: usize = 16;
pub const NUM_INV_ITEMS: usize = 17;

// Shop bitmask IDs
pub const SHOP_3F: usize = 0;
pub const SHOP_B5F: usize = 1;
pub const SHOP_7F: usize = 2;
pub const SHOP_B7F: usize = 3;
pub const SHOP_KEY: usize = 4;
pub const SHOP_ACQ: usize = 5;
pub const SHOP_DOOR: usize = 6;

pub const SHOP_NAMES: [&str; 7] = [
    "moneyShop3F",
    "moneyShopB5F",
    "expShop7F",
    "expShopB7F",
    "keyShop",
    "keyAcquirer",
    "doorShop",
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Enemy {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub money: i32,
    pub exp: i32,
    pub agi: i32,
    pub cri: i32,
    pub sp_mask: u64,
    pub n: i32,
    pub value: u16,
    pub damage: i32,
    pub not_bomb: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Values {
    pub lava_damage: i32,
    pub poison_damage: i32,
    pub red_potion: i32,
    pub blue_potion: i32,
    pub green_potion: i32,
    pub red_gem: i32,
    pub blue_gem: i32,
    pub green_gem: i32,
    pub money_pocket: i32,
    pub sword: [i32; 5],
    pub shield: [i32; 5],
}

pub struct WorldData {
    pub floor_ids: Vec<String>,
    pub floor_map: HashMap<String, usize>,
    pub enemy_ids: Vec<String>,
    pub enemy_map: HashMap<String, usize>,
    pub enemies: Vec<Enemy>,
    pub values: Values,

    // Block lookup tables (indexed by block number 0..359)
    pub block_cls: [u8; MAX_BLOCKS],
    pub block_can_pass: [bool; MAX_BLOCKS],
    pub block_enemy: [u8; MAX_BLOCKS], // 255 if not enemy
    pub block_is_door: [u8; MAX_BLOCKS], // 1=Y, 2=B, 3=R, 4=G, 5=steel, 6=special

    // Initial floor grids and disabled bitset
    pub init_maps: [u16; TOTAL_CELLS],
    pub init_disabled: [u64; 151],
    pub init_can_fly_from: u64,
    pub init_can_fly_to: u64,
    pub init_can_quick_shop: u64,
    pub under_ground: u64,
    pub up_floor: [(u8, u8); NUM_FLOORS],
    pub down_floor: [(u8, u8); NUM_FLOORS],
    pub fly_point: [(u8, u8); NUM_FLOORS],

    // Precomputed O(1) topology tables!
    pub fly_dest: [[u16; NUM_FLOORS]; NUM_FLOORS], // fly_dest[from][to] = packed cell or NO_DEST
    pub stair_dest: [u16; TOTAL_CELLS],            // static changeFloor dest or NO_DEST
    pub stair_bidir: [bool; TOTAL_CELLS],          // whether stair supports bidirectional passthrough

    // Key named floor indices
    pub f_main0: usize,
    pub f_main1: usize,
    pub f_main2: usize,
    pub f_main3: usize,
    pub f_main4: usize,
    pub f_main5: usize,
    pub f_main6: usize,
    pub f_main7: usize,
    pub f_main8: usize,
    pub f_main9: usize,
    pub f_main10: usize,
    pub f_main11: usize,
    pub f_main12: usize,
    pub f_main13: usize,
    pub f_main14: usize,
    pub f_main15: usize,
    pub f_main16: usize,
    pub f_main17: usize,
    pub f_main18: usize,
    pub f_main19: usize,
    pub f_main20: usize,
    pub f_base1: usize,
    pub f_base2: usize,
    pub f_base3: usize,
    pub f_base4: usize,
    pub f_base5: usize,
    pub f_base6: usize,
    pub f_base7: usize,
    pub f_base8: usize,
    pub f_base9: usize,
    pub f_base10: usize,
    pub f_base11: usize,
    pub f_base12: usize,
    pub f_base13: usize,
    pub f_base14: usize,
    pub f_base15: usize,
    pub f_base16: usize,
    pub f_base17: usize,
    pub f_base18: usize,
    pub f_base19: usize,
    pub f_base20: usize,
    pub f_base21: usize,
    pub f_base22: usize,
    pub f_base23: usize,
    pub f_base24: usize,
    pub f_base25: usize,
    pub f_mota1: usize,
    pub f_mota2: usize,
    pub f_mota3: usize,
    pub f_mota4: usize,
    pub f_mota5: usize,
    pub f_mota6: usize,
    pub f_mota7: usize,
    pub f_mota8: usize,
    pub f_mota9: usize,
    pub f_mota10: usize,
    pub f_sample24: usize,
    pub mota_mask: u64,
    pub quick_shop_check_mask: u64,
    pub one_way_mask: u64, // base25 | MOTA8 | sample24
}

#[inline(always)]
pub fn pack_cell(f: usize, x: usize, y: usize) -> usize {
    f * FLOOR_CELLS + y * 13 + x
}

#[inline(always)]
pub fn unpack_cell(c: usize) -> (usize, usize, usize) {
    let f = c / FLOOR_CELLS;
    let rem = c - f * FLOOR_CELLS;
    let y = rem / 13;
    let x = rem - y * 13;
    (f, x, y)
}

impl WorldData {
    pub fn load(path: &str) -> Self {
        let content = fs::read_to_string(path).expect("Failed to read world.dat");
        let mut lines = content.lines();

        let hdr: Vec<usize> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
        let (nf, ne, _ni) = (hdr[0], hdr[1], hdr[2]);
        assert_eq!(nf, NUM_FLOORS);

        let vals: Vec<i32> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
        let values = Values {
            lava_damage: vals[0],
            poison_damage: vals[1],
            red_potion: vals[2],
            blue_potion: vals[3],
            green_potion: vals[4],
            red_gem: vals[5],
            blue_gem: vals[6],
            green_gem: vals[7],
            money_pocket: vals[8],
            sword: [vals[9], vals[10], vals[11], vals[12], vals[13]],
            shield: [vals[14], vals[15], vals[16], vals[17], vals[18]],
        };

        let floor_ids: Vec<String> = lines.next().unwrap().split_whitespace().map(|s| s.to_string()).collect();
        let mut floor_map = HashMap::new();
        for (i, fid) in floor_ids.iter().enumerate() {
            floor_map.insert(fid.clone(), i);
        }

        let mut enemy_ids = Vec::with_capacity(ne);
        let mut enemy_map = HashMap::new();
        let mut enemies = Vec::with_capacity(ne);
        for i in 0..ne {
            let p: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
            enemy_ids.push(p[0].to_string());
            enemy_map.insert(p[0].to_string(), i);
            enemies.push(Enemy {
                hp: p[1].parse().unwrap(),
                atk: p[2].parse().unwrap(),
                def: p[3].parse().unwrap(),
                money: p[4].parse().unwrap(),
                exp: p[5].parse().unwrap(),
                agi: p[6].parse().unwrap(),
                cri: p[7].parse().unwrap(),
                sp_mask: p[8].parse().unwrap(),
                n: p[9].parse().unwrap(),
                value: p[10].parse().unwrap(),
                damage: p[11].parse().unwrap(),
                not_bomb: p[12] == "1",
            });
        }

        // Skip item names line (we dispatch directly by block number!)
        let _items_line = lines.next().unwrap();

        let mut block_cls = [CLS_TERRAIN; MAX_BLOCKS];
        let mut block_can_pass = [false; MAX_BLOCKS];
        let mut block_enemy = [255u8; MAX_BLOCKS];
        let mut block_is_door = [0u8; MAX_BLOCKS];
        block_can_pass[0] = true;

        let nb: usize = lines.next().unwrap().trim().parse().unwrap();
        for _ in 0..nb {
            let p: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
            let bnum: usize = p[0].parse().unwrap();
            let cls: u8 = p[1].parse().unwrap();
            let cp: bool = p[2] == "1";
            let sub: usize = p[3].parse().unwrap();
            let bid = p[4];
            if bnum < MAX_BLOCKS {
                block_cls[bnum] = cls;
                block_can_pass[bnum] = cp;
                if cls == CLS_ENEMY {
                    block_enemy[bnum] = sub as u8;
                }
                block_is_door[bnum] = match bid {
                    "yellowDoor" => 1,
                    "blueDoor" => 2,
                    "redDoor" => 3,
                    "greenDoor" => 4,
                    "steelDoor" => 5,
                    "specialDoor" => 6,
                    _ => 0,
                };
            }
        }

        let mut init_maps = [0u16; TOTAL_CELLS];
        let mut init_disabled = [0u64; 151];
        let mut init_can_fly_from = 0u64;
        let mut init_can_fly_to = 0u64;
        let mut init_can_quick_shop = 0u64;
        let mut under_ground = 0u64;
        let mut up_floor = [(255u8, 255u8); NUM_FLOORS];
        let mut down_floor = [(255u8, 255u8); NUM_FLOORS];
        let mut fly_point = [(255u8, 255u8); NUM_FLOORS];
        let mut stair_dest = [NO_DEST; TOTAL_CELLS];

        for f in 0..NUM_FLOORS {
            let meta: Vec<u8> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
            if meta[0] == 1 { init_can_fly_from |= 1u64 << f; }
            if meta[1] == 1 { init_can_fly_to |= 1u64 << f; }
            if meta[2] == 1 { init_can_quick_shop |= 1u64 << f; }
            if meta[3] == 1 { under_ground |= 1u64 << f; }
            up_floor[f] = (meta[4], meta[5]);
            down_floor[f] = (meta[6], meta[7]);
            fly_point[f] = (meta[8], meta[9]);

            let grid: Vec<u16> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
            for i in 0..FLOOR_CELLS {
                init_maps[f * FLOOR_CELLS + i] = grid[i];
            }

            let dis: Vec<usize> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
            let ndis = dis[0];
            for k in 0..ndis {
                let x = dis[1 + k * 2];
                let y = dis[2 + k * 2];
                let c = pack_cell(f, x, y);
                init_disabled[c >> 6] |= 1u64 << (c & 63);
            }

            let cfs: Vec<usize> = lines.next().unwrap().split_whitespace().map(|s| s.parse().unwrap()).collect();
            let ncf = cfs[0];
            for k in 0..ncf {
                let sx = cfs[1 + k * 5];
                let sy = cfs[2 + k * 5];
                let df = cfs[3 + k * 5];
                let dx = cfs[4 + k * 5];
                let dy = cfs[5 + k * 5];
                stair_dest[pack_cell(f, sx, sy)] = pack_cell(df, dx, dy) as u16;
            }
        }

        // Precompute FLY_DEST[from][to] — O(1) lookup!
        let mut fly_dest = [[NO_DEST; NUM_FLOORS]; NUM_FLOORS];
        for from in 0..NUM_FLOORS {
            for to in 0..NUM_FLOORS {
                let (tx, ty) = if fly_point[to].0 != 255 {
                    fly_point[to]
                } else {
                    let use_down = if from == to && ((under_ground >> to) & 1 != 0) {
                        false
                    } else {
                        from <= to
                    };
                    if use_down { down_floor[to] } else { up_floor[to] }
                };
                if tx != 255 && ty != 255 {
                    fly_dest[from][to] = pack_cell(to, tx as usize, ty as usize) as u16;
                }
            }
        }

        // Precompute bidirectional stair passthrough eligibility
        let mut stair_bidir = [false; TOTAL_CELLS];
        for c in 0..TOTAL_CELLS {
            let b = init_maps[c];
            if b == 87 || b == 88 {
                let dest = stair_dest[c];
                if dest != NO_DEST {
                    let back = stair_dest[dest as usize];
                    if back as usize == c {
                        stair_bidir[c] = true;
                    }
                }
            }
        }

        let gf = |name: &str| *floor_map.get(name).unwrap_or_else(|| panic!("Missing floor {}", name));
        let mut mota_mask = 0u64;
        for (i, fid) in floor_ids.iter().enumerate() {
            if fid.starts_with("MOTA") { mota_mask |= 1u64 << i; }
        }
        let mut quick_shop_check_mask = 0u64;
        for nm in ["base7", "base10", "base13", "base15", "base16", "base17", "base18", "base19"] {
            quick_shop_check_mask |= 1u64 << gf(nm);
        }
        let f_base25 = gf("base25");
        let f_mota8 = gf("MOTA8");
        let f_sample24 = gf("sample24");
        let one_way_mask = (1u64 << f_base25) | (1u64 << f_mota8) | (1u64 << f_sample24);

        WorldData {
            f_main0: gf("main0"), f_main1: gf("main1"), f_main2: gf("main2"), f_main3: gf("main3"),
            f_main4: gf("main4"), f_main5: gf("main5"), f_main6: gf("main6"), f_main7: gf("main7"),
            f_main8: gf("main8"), f_main9: gf("main9"), f_main10: gf("main10"), f_main11: gf("main11"),
            f_main12: gf("main12"), f_main13: gf("main13"), f_main14: gf("main14"), f_main15: gf("main15"),
            f_main16: gf("main16"), f_main17: gf("main17"), f_main18: gf("main18"), f_main19: gf("main19"),
            f_main20: gf("main20"),
            f_base1: gf("base1"), f_base2: gf("base2"), f_base3: gf("base3"), f_base4: gf("base4"),
            f_base5: gf("base5"), f_base6: gf("base6"), f_base7: gf("base7"), f_base8: gf("base8"),
            f_base9: gf("base9"), f_base10: gf("base10"), f_base11: gf("base11"), f_base12: gf("base12"),
            f_base13: gf("base13"), f_base14: gf("base14"), f_base15: gf("base15"), f_base16: gf("base16"),
            f_base17: gf("base17"), f_base18: gf("base18"), f_base19: gf("base19"), f_base20: gf("base20"),
            f_base21: gf("base21"), f_base22: gf("base22"), f_base23: gf("base23"), f_base24: gf("base24"),
            f_base25,
            f_mota1: gf("MOTA1"), f_mota2: gf("MOTA2"), f_mota3: gf("MOTA3"), f_mota4: gf("MOTA4"),
            f_mota5: gf("MOTA5"), f_mota6: gf("MOTA6"), f_mota7: gf("MOTA7"), f_mota8,
            f_mota9: gf("MOTA9"), f_mota10: gf("MOTA10"), f_sample24,
            mota_mask,
            quick_shop_check_mask,
            one_way_mask,
            floor_ids,
            floor_map,
            enemy_ids,
            enemy_map,
            enemies,
            values,
            block_cls,
            block_can_pass,
            block_enemy,
            block_is_door,
            init_maps,
            init_disabled,
            init_can_fly_from,
            init_can_fly_to,
            init_can_quick_shop,
            under_ground,
            up_floor,
            down_floor,
            fly_point,
            fly_dest,
            stair_dest,
            stair_bidir,
        }
    }

    pub fn enemy_idx(&self, name: &str) -> usize {
        *self.enemy_map.get(name).unwrap_or_else(|| panic!("Unknown enemy {}", name))
    }
}
