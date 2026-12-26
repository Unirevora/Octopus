//! Full-cube surfaces. Masks are defined in tile space, so seams, bands and
//! bevels remain legible on both terrain and the small inventory icons.
use super::{Tile, *};

impl Tile {
    fn front(self) -> bool {
        self.face.axis == 2 && !self.face.neg
    }

    fn panel(self, pigment: u32, relief: f32) -> Texel {
        self.paint(pigment, relief + self.patch(2) * 2.75)
    }
}

pub(super) fn wood(c: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = c;
    let offset = ((y / 4 + x / 6) & 1) + (c.seed as usize & 3);
    let ridge = (x + offset) % 6;
    let shade = match id {
        STRIPPED_OAK_WOOD..=STRIPPED_POPLAR_WOOD
        | STRIPPED_CRIMSON_HYPHAE
        | STRIPPED_WARPED_HYPHAE => {
            if (x + y / 5).is_multiple_of(7) {
                -1.4
            } else {
                0.35
            }
        }
        CRIMSON_HYPHAE | WARPED_HYPHAE => {
            if (x + 2 * (y / 3)) % 9 < 2 {
                return c.panel(
                    if id == CRIMSON_HYPHAE {
                        0xcd4f65
                    } else {
                        0x41b9a0
                    },
                    0.5,
                );
            }
            if ridge < 2 {
                -1.65
            } else {
                0.6
            }
        }
        BIRCH_WOOD if c.patch(3) > 0.15 && y % 3 == 1 => return c.panel(0x51493e, -1.0),
        ROOTED_DIRT | MUDDY_MANGROVE_ROOTS => {
            let root = (x + y / 3 + (x / 5) * 2) % 8;
            if root <= 1 || (x + 12 - y / 2).is_multiple_of(11) {
                return c.panel(
                    if id == ROOTED_DIRT {
                        0xbd8857
                    } else {
                        0x926846
                    },
                    1.0 - root as f32,
                );
            }
            c.patch(4) * 2.4
        }
        CREAKING_HEART | AWAKE_CREAKING_HEART => {
            let pulse = if id == AWAKE_CREAKING_HEART {
                0xff9c32
            } else {
                0x874225
            };
            if c.end() {
                return c.panel(
                    if c.edge() < 2 { base } else { pulse },
                    (c.edge() % 3) as f32 - 1.5,
                );
            }
            if ridge == 0 && c.patch(4) > -0.2 {
                return c.panel(pulse, 1.0);
            }
            if ridge <= 2 {
                -2.0
            } else {
                0.2
            }
        }
        _ => [-2.5, 1.2, -0.3, 0.7, -0.8, 0.3][ridge],
    };
    c.panel(base, shade)
}

pub(super) fn mineral(c: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = c;
    let edge = c.edge();
    let dx = x.min(15 - x);
    let dy = y.min(15 - y);
    let (pigment, relief) = match id {
        SCULK | SCULK_CATALYST | BLOOMING_SCULK_CATALYST => {
            if id != SCULK && ((!c.end() && y >= 9 + (x / 3 % 3)) || (c.end() && c.face.neg)) {
                (0xc1b99b, if x % 4 == 0 { -2.0 } else { 0.2 })
            } else if c.patch(2) > 0.31 || (id == BLOOMING_SCULK_CATALYST && dx.abs_diff(dy) <= 1) {
                (0x44c6bd, 1.1)
            } else {
                (base, c.patch(3) * 3.1)
            }
        }
        REINFORCED_DEEPSLATE => {
            if dx == 1 || dy == 1 || (dx <= 3 && dy <= 3) {
                (0xb9b699, if edge == 1 { 1.0 } else { -1.2 })
            } else {
                (base, (y % 4) as f32 - 1.5)
            }
        }
        RESPAWN_ANCHOR | CHARGED_RESPAWN_ANCHOR => {
            let charged = id == CHARGED_RESPAWN_ANCHOR;
            if c.end() && !c.face.neg && edge > 2 {
                (if charged { 0xaa57de } else { 0x180f22 }, c.patch(3) * 3.2)
            } else if !c.end() && dx + dy >= 10 && dx.abs_diff(dy) <= 2 {
                (if charged { 0xffc54a } else { 0x84705b }, 0.5)
            } else {
                (base, if dy == 1 { 1.65 } else { -0.5 })
            }
        }
        BUDDING_AMETHYST | POTENT_SULFUR => {
            let vein = if id == BUDDING_AMETHYST {
                dx == dy
            } else {
                (x / 3 + y / 3).is_multiple_of(4)
            };
            (base, if vein { -2.8 } else { (x % 3) as f32 - 0.6 })
        }
        SUSPICIOUS_GRAVEL | SUSPICIOUS_SAND => {
            let split = (x + y / 3) % 7 == 2 && c.patch(5) > -0.1;
            (base, if split { -2.9 } else { c.patch(3) * 2.2 })
        }
        _ => {
            let groove = match id {
                CHISELED_CINNABAR => dx == dy || (dx > 4 && dy > 4),
                CHISELED_SULFUR => dx + dy == 9 || (dx == 3 && dy == 3),
                CHISELED_PACKED_ICE => dx == dy || dx == 7 || dy == 7,
                _ => (dx == 4 && dy == 6) || (dx + dy == 9 && dy < 6),
            };
            (
                base,
                if groove || edge == 1 {
                    -2.6
                } else if edge == 2 {
                    1.4
                } else {
                    0.1
                },
            )
        }
    };
    c.panel(pigment, relief)
}

pub(super) fn organic(c: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = c;
    let (pigment, relief) = match id {
        BEE_NEST | FULL_BEE_NEST | FULL_BEEHIVE => {
            if c.front() && (5..=10).contains(&x) && (7..=8).contains(&y) {
                (0x3f2412, -1.0)
            } else if id != BEE_NEST
                && c.front()
                && (9..=13).contains(&y)
                && (x == 5 || (x == 9 && y < 12))
            {
                (0xffa31a, 1.2)
            } else {
                let band = if c.end() {
                    c.edge()
                } else {
                    y + usize::from(id != FULL_BEEHIVE) * (x / 5 % 2)
                };
                (base, [-1.8, 1.0, 0.35, 0.15][band % 4])
            }
        }
        BROWN_MUSHROOM_BLOCK | RED_MUSHROOM_BLOCK => {
            let spot = (x + y / 6 * 3) % 7 < 2 && y % 6 < 2;
            (
                if id == RED_MUSHROOM_BLOCK && spot {
                    0xf3e4ca
                } else {
                    base
                },
                if spot { 1.1 } else { c.patch(4) * 1.9 },
            )
        }
        MUSHROOM_STEM => (base, if x % 4 == 1 && !c.end() { -1.4 } else { 0.4 }),
        NETHER_WART_BLOCK | WARPED_WART_BLOCK => {
            let bump = ((x + y / 4 * 2) % 4) + (y % 4);
            (base, if bump <= 2 { 1.6 } else { -1.5 })
        }
        _ => {
            let soil = match id {
                WARPED_NYLIUM | CRIMSON_NYLIUM => 0x723538,
                SNOWY_PODZOL => 0x69412a,
                SNOWY_MYCELIUM => 0x786573,
                _ => 0x855738,
            };
            let cap = if c.end() {
                !c.face.neg
            } else {
                y < 3 + (x / 3 + x / 7) % 3
            };
            (if cap { base } else { soil }, c.patch(4) * 2.6)
        }
    };
    c.panel(pigment, relief)
}

pub(super) fn joinery(c: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = c;
    let edge = c.edge();
    if (SHULKER_BOX..=BLACK_SHULKER_BOX).contains(&id) {
        let seam = if c.end() {
            edge == 2
        } else {
            y == 9 + ((x / 4) & 1)
        };
        let lip = if c.end() {
            edge == 1
        } else {
            y == 8 + ((x / 4) & 1)
        };
        return c.panel(
            base,
            if seam {
                -2.9
            } else if lip {
                1.6
            } else if edge == 0 {
                -1.6
            } else {
                0.2
            },
        );
    }
    if id == FULL_CHISELED_BOOKSHELF && c.front() && edge > 0 && !matches!(y, 7 | 8) {
        if x.is_multiple_of(5) {
            return c.panel(base, -1.1);
        }
        let spine = [0x9f4035, 0x345b60][(x / 2 + y / 8) % 2];
        return c.panel(spine, if y % 8 == 2 { 1.9 } else { -0.3 });
    }
    if c.end() && !c.face.neg && edge > 1 {
        match id {
            CARTOGRAPHY_TABLE => {
                return c.panel(
                    if x.abs_diff(y) <= 1 || x == 10 {
                        0x5a8a84
                    } else {
                        0xe3ce91
                    },
                    0.0,
                )
            }
            LOOM => return c.panel(if x % 3 == 1 { 0xede5c5 } else { 0x725537 }, 0.0),
            SMITHING_TABLE => return c.panel(0x48414a, if edge == 2 { 1.1 } else { -0.4 }),
            _ => {}
        }
    }
    if c.front() && edge > 1 {
        let accent = match id {
            SMITHING_TABLE if x == 7 || ((4..=10).contains(&x) && (4..=6).contains(&y)) => {
                Some(0xd7ceae)
            }
            CARTOGRAPHY_TABLE if (4..=11).contains(&x) && (3..=10).contains(&y) => Some(0xdac389),
            FLETCHING_TABLE if (x + y).abs_diff(15) < 2 => Some(0x624330),
            LOOM if x % 2 == 0 || y == 6 => Some(0xf1d1a6),
            _ => None,
        };
        if let Some(accent) = accent {
            return c.panel(accent, 0.5);
        }
    }
    c.panel(
        base,
        if edge == 0 || y.is_multiple_of(5) {
            -2.1
        } else {
            0.35
        },
    )
}

pub(super) fn device(c: Tile, id: BlockId, base: u32) -> Texel {
    let Tile { x, y, .. } = c;
    let edge = c.edge();
    let dx = x.min(15 - x);
    let dy = y.min(15 - y);
    let (paint, relief) = match id {
        TNT => {
            if c.end() {
                (base, if x % 4 == 0 || y % 4 == 0 { -2.7 } else { 0.5 })
            } else if (5..=10).contains(&y) {
                (
                    if y == 6 || x % 5 == 2 {
                        0x30281f
                    } else {
                        0xece4ce
                    },
                    0.,
                )
            } else {
                (base, (x % 4) as f32 - 1.5)
            }
        }
        PISTON | STICKY_PISTON => {
            if c.end() && !c.face.neg && edge > 0 && id == STICKY_PISTON {
                (0x8ab654, 0.3)
            } else if y < 4 || (c.end() && !c.face.neg) {
                (0xbd9459, if x % 4 == 0 { -2.0 } else { 0.4 })
            } else {
                (base, if dx == 2 || dy == 2 { -2.2 } else { 0.5 })
            }
        }
        DISPENSER | DROPPER | OBSERVER => {
            let feature = match id {
                DISPENSER => dx + dy >= 11,
                DROPPER => (5..=10).contains(&x) && y == 9 + usize::from(dx > 5),
                _ => (dx == 4 && (5..=7).contains(&y)) || (y == 11 && dx > 3),
            };
            if c.front() && feature {
                (0x28272a, -1.0)
            } else if id == OBSERVER && c.face.axis == 2 && c.face.neg && edge > 5 {
                (0xa83d30, 0.3)
            } else {
                (base, if edge == 0 || edge == 3 { -1.4 } else { 0.4 })
            }
        }
        LIT_FURNACE | LIT_BLAST_FURNACE | LIT_SMOKER | BLAST_FURNACE | SMOKER => {
            let lit = matches!(id, LIT_FURNACE | LIT_BLAST_FURNACE | LIT_SMOKER);
            if c.front() && dx >= 3 && (9..=12).contains(&y) && lit {
                (0xff9f32, 0.4 + (x % 2) as f32)
            } else if c.front() && dx >= 3 && (3..=12).contains(&y) && (x % 3 != 1 || y > 8) {
                (0x272427, -0.4)
            } else {
                (base, if edge == 1 || dy == 4 { -1.7 } else { 0.3 })
            }
        }
        CRAFTER => {
            if c.end() && !c.face.neg && edge > 1 {
                (0xd4a869, if x % 4 == 2 || y % 4 == 2 { -2.7 } else { 0.1 })
            } else if c.front() && dx + dy >= 10 {
                (0x282127, -1.2)
            } else {
                (base, if dx <= 1 || dy <= 1 { -2.4 } else { 0.2 })
            }
        }
        UNLIT_REDSTONE_LAMP..=UNLIT_OXIDIZED_COPPER_BULB => {
            let frame = if id == UNLIT_REDSTONE_LAMP {
                dx == dy
            } else {
                dx == 7 || dy == 7
            };
            if edge < 2 || frame {
                (base, if edge == 0 { -1.7 } else { 0.6 })
            } else {
                (0x493831, -0.5)
            }
        }
        _ => {
            let node = match id {
                STRUCTURE_BLOCK => edge == 4 || x == 7,
                JIGSAW => x == 7 || (y == 5 && dx > 3),
                TEST_BLOCK => x == 4 || dx + dy == 10,
                TEST_INSTANCE_BLOCK => dx == 5 || dy == 5,
                _ => dx + dy >= 10 && (x + y).is_multiple_of(3),
            };
            if node {
                (0xdbcdad, 1.)
            } else if edge == 2 {
                (0x392f3c, -0.5)
            } else {
                (base, if edge == 0 { -1.75 } else { 0.5 })
            }
        }
    };
    c.panel(paint, relief)
}
