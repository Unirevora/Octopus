use super::*;
use crate::block::{self, HOTBARS};
use crate::block::{
    AIR, BEDROCK, BRICK, CACTUS, COBBLE, DIRT, GLASS, GLOWSTONE, GRASS, ICE, LEAVES, LOG,
    MOSSY_COBBLE, OBSIDIAN, PINE_LEAVES, PLANKS, SAND, SEA_LANTERN, SNOW, STONE, STONE_BRICKS,
    WATER,
};

fn ok(input: &str) -> CommandAction {
    parse_command(input).unwrap_or_else(|err| panic!("`{input}` 应解析成功，但得到错误：{err}"))
}

fn err(input: &str) -> String {
    match parse_command(input) {
        Ok(action) => panic!("`{input}` 应解析失败，但得到：{action:?}"),
        Err(message) => message,
    }
}

#[test]
fn command_specs_keep_order_templates_and_aliases() {
    let names: Vec<&str> = COMMAND_SPECS.iter().map(|spec| spec.name).collect();
    assert_eq!(
        names,
        [
            "time",
            "tp",
            "fly",
            "give",
            "setblock",
            "fill",
            "seed",
            "spawn",
            "help",
            "settings",
            "view",
            "quality",
            "volume",
            "sound",
            "pack",
            "save",
            "worldinfo",
        ]
    );
    let usages: Vec<&str> = COMMAND_SPECS.iter().map(|spec| spec.usage).collect();
    assert_eq!(
        usages,
        [
            "/time set <hour>",
            "/tp <x> <y> <z>",
            "/fly [on|off]",
            "/give <block>",
            "/setblock <x> <y> <z> <block>",
            "/fill <x1> <y1> <z1> <x2> <y2> <z2> <block>",
            "/seed [name|number]",
            "/spawn",
            "/help",
            "/settings [view|quality|volume|sound|pack|reset]",
            "/view <48-160>",
            "/quality <low|medium|high>",
            "/volume <0-100>",
            "/sound [on|off]",
            "/pack <auto|none|包名>",
            "/save",
            "/worldinfo",
        ]
    );
    let templates: Vec<&str> = COMMAND_SPECS.iter().map(|spec| spec.template).collect();
    assert_eq!(
        templates,
        [
            "/time set ",
            "/tp ",
            "/fly ",
            "/give ",
            "/setblock ",
            "/fill ",
            "/seed ",
            "/spawn",
            "/help",
            "/settings ",
            "/view ",
            "/quality ",
            "/volume ",
            "/sound ",
            "/pack ",
            "/save",
            "/worldinfo",
        ]
    );
    assert_eq!(COMMAND_SPECS[0].aliases, ["时间"]);
    assert_eq!(COMMAND_SPECS[1].aliases, ["传送", "teleport"]);
    assert_eq!(COMMAND_SPECS[2].aliases, ["飞行"]);
    assert_eq!(COMMAND_SPECS[3].aliases, ["给予"]);
    assert_eq!(COMMAND_SPECS[4].aliases, ["放置"]);
    assert_eq!(COMMAND_SPECS[5].aliases, ["填充"]);
    assert_eq!(COMMAND_SPECS[6].aliases, ["种子", "new"]);
    assert_eq!(COMMAND_SPECS[7].aliases, ["home", "出生点", "回城"]);
    assert_eq!(COMMAND_SPECS[8].aliases, ["帮助", "commands"]);
    assert_eq!(COMMAND_SPECS[9].aliases, ["设置", "options", "config"]);
    assert_eq!(COMMAND_SPECS[10].aliases, ["视距", "distance"]);
    assert_eq!(COMMAND_SPECS[11].aliases, ["画质", "精度", "render"]);
    assert_eq!(COMMAND_SPECS[13].aliases, ["声音"]);
    assert_eq!(COMMAND_SPECS[15].aliases, ["保存"]);
    for spec in &COMMAND_SPECS {
        assert!(!spec.summary.is_empty());
        assert!(spec
            .summary
            .chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
        assert!(spec.usage.starts_with('/'));
        assert!(spec.template.starts_with('/'));
    }
}

#[test]
fn normalize_maps_fullwidth_ascii_and_keeps_unicode() {
    assert_eq!(
        normalize_input("  ／ｔｉｍｅ　ｓｅｔ　１２．５  "),
        "/time set 12.5"
    );
    assert_eq!(normalize_input("　草方块　"), "草方块");
    assert_eq!(normalize_input("森林"), "森林");
    assert_eq!(normalize_input("！～"), "!~");
    assert_eq!(normalize_input("ＡＢＣ１２３"), "ABC123");
    assert_eq!(normalize_input("\t /tp 1 2 3 \n"), "/tp 1 2 3");
    assert_eq!(normalize_input(""), "");
}

#[test]
fn time_sets_numeric_and_keyword_hours() {
    assert_eq!(ok("/time set 12"), CommandAction::TimeSet(12.0));
    assert_eq!(ok("/time set 0"), CommandAction::TimeSet(0.0));
    assert_eq!(ok("/time set 6.5"), CommandAction::TimeSet(6.5));
    assert_eq!(ok("/time set -1.5"), CommandAction::TimeSet(-1.5));
    assert_eq!(ok("/time set 24"), CommandAction::TimeSet(24.0));
    assert_eq!(ok("/time set 1e2"), CommandAction::TimeSet(100.0));
    assert_eq!(ok("time 18"), CommandAction::TimeSet(18.0));
    assert_eq!(ok("TiMe SeT NoOn"), CommandAction::TimeSet(12.0));
    assert_eq!(ok("/time set １２．５"), CommandAction::TimeSet(12.5));
    assert_eq!(ok("/time 白天"), CommandAction::TimeSet(12.0));
    assert_eq!(ok("/时间 set 傍晚"), CommandAction::TimeSet(18.0));
    assert_eq!(ok("/时间 夜晚"), CommandAction::TimeSet(20.0));
    assert_eq!(ok("／ｔｉｍｅ　ｓｅｔ　１８"), CommandAction::TimeSet(18.0));
    assert_eq!(ok("/time set 1000000"), CommandAction::TimeSet(1_000_000.0));
    assert_eq!(
        ok("/time set -1000000"),
        CommandAction::TimeSet(-1_000_000.0)
    );

    let keywords: &[(&str, f32)] = &[
        ("day", 12.0),
        ("白天", 12.0),
        ("morning", 9.0),
        ("上午", 9.0),
        ("noon", 12.0),
        ("正午", 12.0),
        ("afternoon", 15.0),
        ("午后", 15.0),
        ("dawn", 6.0),
        ("sunrise", 6.0),
        ("清晨", 6.0),
        ("日出", 6.0),
        ("早晨", 6.0),
        ("dusk", 18.0),
        ("sunset", 18.0),
        ("黄昏", 18.0),
        ("傍晚", 18.0),
        ("日落", 18.0),
        ("night", 20.0),
        ("夜晚", 20.0),
        ("入夜", 20.0),
        ("midnight", 0.0),
        ("午夜", 0.0),
        ("深夜", 0.0),
    ];
    for (word, hour) in keywords {
        assert_eq!(
            ok(&format!("/time set {word}")),
            CommandAction::TimeSet(*hour),
            "time set {word}"
        );
        assert_eq!(
            ok(&format!("/time {word}")),
            CommandAction::TimeSet(*hour),
            "time {word}"
        );
    }

    for input in [
        "/time set abc",
        "/time abc",
        "/time set",
        "/time set 1 2",
        "/time set inf",
        "/time set -inf",
        "/time set NaN",
        "/time set 1000000.5",
        "/time set -1000000.5",
        "/time",
        "/时间",
        "/time day extra",
    ] {
        let message = err(input);
        assert!(
            message.contains("用法") || message.contains("超出范围"),
            "`{input}` 的错误信息应可指导用户：{message}"
        );
    }
}

#[test]
fn time_adds_and_freezes() {
    assert_eq!(ok("/time add 2"), CommandAction::TimeAdd(2.0));
    assert_eq!(ok("/time add -0.5"), CommandAction::TimeAdd(-0.5));
    assert_eq!(ok("/time add 0"), CommandAction::TimeAdd(0.0));
    assert_eq!(ok("/time add １．５"), CommandAction::TimeAdd(1.5));
    assert_eq!(ok("/时间 add -2.25"), CommandAction::TimeAdd(-2.25));
    assert_eq!(ok("TIME ADD 3"), CommandAction::TimeAdd(3.0));

    for input in [
        "/time freeze",
        "/time pause",
        "/time stop",
        "/time 冻结",
        "/time FREEZE",
        "/时间 冻结",
    ] {
        assert_eq!(ok(input), CommandAction::TimeFreeze(true), "{input}");
    }
    for input in [
        "/time resume",
        "/time unfreeze",
        "/time run",
        "/time 恢复",
        "/时间 恢复",
        "/time RESUME",
    ] {
        assert_eq!(ok(input), CommandAction::TimeFreeze(false), "{input}");
    }

    for input in [
        "/time add",
        "/time add day",
        "/time add 1 2",
        "/time add NaN",
        "/time add inf",
        "/time add 1000000.5",
        "/time freeze on",
        "/time resume 1",
        "/time 冻结 1",
    ] {
        let message = err(input);
        assert!(
            message.contains("用法") || message.contains("超出范围"),
            "`{input}` 的错误信息：{message}"
        );
    }
}

#[test]
fn tp_accepts_coordinates_and_spawn_aliases() {
    assert_eq!(
        ok("/tp 10 20 30"),
        CommandAction::Teleport {
            x: 10.0,
            y: 20.0,
            z: 30.0
        }
    );
    assert_eq!(
        ok("/传送 10.5 20.25 30.75"),
        CommandAction::Teleport {
            x: 10.5,
            y: 20.25,
            z: 30.75
        }
    );
    assert_eq!(
        ok("/teleport 2 1 2"),
        CommandAction::Teleport {
            x: 2.0,
            y: 1.0,
            z: 2.0
        }
    );
    let xz_max = WORLD_X as f32 - 2.5;
    let y_max = WORLD_Y as f32 - 3.0;
    assert_eq!(
        ok(&format!("/tp {xz_max} {y_max} {xz_max}")),
        CommandAction::Teleport {
            x: xz_max,
            y: y_max,
            z: xz_max
        }
    );
    assert_eq!(
        ok("/tp １０ ２０ ３０"),
        CommandAction::Teleport {
            x: 10.0,
            y: 20.0,
            z: 30.0
        }
    );
    for input in [
        "/tp spawn",
        "/tp 出生点",
        "/tp home",
        "/tp SPAWN",
        "/传送 spawn",
        "/传送 出生点",
        "/传送 home",
        "/teleport spawn",
    ] {
        assert_eq!(ok(input), CommandAction::TeleportSpawn, "{input}");
    }

    let out_x = format!("/tp {} 10 10", xz_max + 0.01);
    let out_z = format!("/tp 10 10 {}", xz_max + 0.01);
    let out_y = format!("/tp 10 {} 10", y_max + 0.1);
    for (input, needle) in [
        ("/tp 1.9 10 10", "超出范围"),
        (out_x.as_str(), "超出范围"),
        ("/tp 10 10 1.9", "超出范围"),
        (out_z.as_str(), "超出范围"),
        ("/tp 10 0.9 10", "超出范围"),
        (out_y.as_str(), "超出范围"),
        ("/tp -5 10 10", "超出范围"),
        ("/tp NaN 10 10", "有限数字"),
        ("/tp inf 10 10", "有限数字"),
        ("/tp 1 2", "用法"),
        ("/tp 1 2 3 4", "用法"),
        ("/tp", "用法"),
        ("/tp nowhere", "无法识别"),
    ] {
        let message = err(input);
        assert!(message.contains(needle), "`{input}` → {message}");
    }
}

#[test]
fn fly_toggles_sets_and_rejects_bad_arguments() {
    assert_eq!(ok("/fly"), CommandAction::SetFlying(None));
    assert_eq!(ok("fly"), CommandAction::SetFlying(None));
    assert_eq!(ok("/飞行"), CommandAction::SetFlying(None));
    for input in [
        "/fly on",
        "/fly ON",
        "/fly true",
        "/fly 1",
        "/fly enable",
        "/fly 开启",
        "/fly 打开",
        "/fly 开",
        "/飞行 开启",
        "/fly ｔｒｕｅ",
        "/fly １",
    ] {
        assert_eq!(ok(input), CommandAction::SetFlying(Some(true)), "{input}");
    }
    for input in [
        "/fly off",
        "/fly OFF",
        "/fly false",
        "/fly 0",
        "/fly disable",
        "/fly 关闭",
        "/fly 关",
        "/飞行 关闭",
        "/fly ｆａｌｓｅ",
        "/fly ０",
    ] {
        assert_eq!(ok(input), CommandAction::SetFlying(Some(false)), "{input}");
    }
    for input in ["/fly maybe", "/fly 2", "/fly on off"] {
        let message = err(input);
        assert!(
            message.contains("用法") || message.contains("无法识别"),
            "{message}"
        );
    }
}

#[test]
fn give_accepts_only_hotbar_blocks_in_english_and_chinese() {
    let cases: &[(&str, u8)] = &[
        ("grass", GRASS),
        ("草方块", GRASS),
        ("草", GRASS),
        ("dirt", DIRT),
        ("泥土", DIRT),
        ("stone", STONE),
        ("石头", STONE),
        ("cobble", COBBLE),
        ("cobblestone", COBBLE),
        ("圆石", COBBLE),
        ("sand", SAND),
        ("沙子", SAND),
        ("log", LOG),
        ("oak_log", LOG),
        ("原木", LOG),
        ("橡木原木", LOG),
        ("leaves", LEAVES),
        ("oak_leaves", LEAVES),
        ("树叶", LEAVES),
        ("橡树叶", LEAVES),
        ("snow", SNOW),
        ("雪块", SNOW),
        ("雪", SNOW),
        ("glowstone", GLOWSTONE),
        ("萤石", GLOWSTONE),
        ("荧光石", GLOWSTONE),
        ("planks", PLANKS),
        ("木板", PLANKS),
        ("brick", BRICK),
        ("bricks", BRICK),
        ("红砖", BRICK),
        ("砖块", BRICK),
        ("stone_bricks", STONE_BRICKS),
        ("石砖", STONE_BRICKS),
        ("glass", GLASS),
        ("玻璃", GLASS),
        ("mossy_cobble", MOSSY_COBBLE),
        ("苔石", MOSSY_COBBLE),
        ("ice", ICE),
        ("冰", ICE),
        ("obsidian", OBSIDIAN),
        ("黑曜石", OBSIDIAN),
        ("sea_lantern", SEA_LANTERN),
        ("海晶灯", SEA_LANTERN),
        ("cactus", CACTUS),
        ("仙人掌", CACTUS),
    ];
    for (name, id) in cases {
        assert_eq!(
            ok(&format!("/give {name}")),
            CommandAction::GiveBlock(*id),
            "give {name}"
        );
    }
    assert_eq!(ok("/give GRASS"), CommandAction::GiveBlock(GRASS));
    assert_eq!(ok("/给予 草方块"), CommandAction::GiveBlock(GRASS));
    assert_eq!(ok("/ｇｉｖｅ　ｇｒａｓｓ"), CommandAction::GiveBlock(GRASS));
    assert_eq!(ok("/give 1"), CommandAction::GiveBlock(GRASS));
    assert_eq!(ok("/give 21"), CommandAction::GiveBlock(CACTUS));

    let out_of_range = format!("/give {}", BLOCK_COUNT);
    for input in [
        "/give air",
        "/give 空气",
        "/give water",
        "/give 水",
        "/give bedrock",
        "/give 基岩",
        "/give 0",
        "/give 14",
        "/give 20",
        out_of_range.as_str(),
        "/give stone_x",
        "/give",
        "/give stone dirt",
    ] {
        let message = err(input);
        assert!(message.contains("/give grass"), "`{input}` → {message}");
    }
}

#[test]
fn setblock_handles_all_blocks_and_coordinate_bounds() {
    assert_eq!(
        ok("/setblock 10 20 30 stone"),
        CommandAction::SetBlock {
            x: 10,
            y: 20,
            z: 30,
            block: STONE
        }
    );
    assert_eq!(
        ok("/放置 0 0 0 空气"),
        CommandAction::SetBlock {
            x: 0,
            y: 0,
            z: 0,
            block: AIR
        }
    );
    let mx = WORLD_X as i32 - 1;
    let my = WORLD_Y as i32 - 1;
    let mz = WORLD_Z as i32 - 1;
    assert_eq!(
        ok(&format!("/setblock {mx} {my} {mz} water")),
        CommandAction::SetBlock {
            x: mx,
            y: my,
            z: mz,
            block: WATER
        }
    );
    assert_eq!(
        ok("/setblock 1 2 3 bedrock"),
        CommandAction::SetBlock {
            x: 1,
            y: 2,
            z: 3,
            block: BEDROCK
        }
    );
    assert_eq!(
        ok("/setblock 1 2 3 pine_leaves"),
        CommandAction::SetBlock {
            x: 1,
            y: 2,
            z: 3,
            block: PINE_LEAVES
        }
    );
    assert_eq!(
        ok("/setblock 1 2 3 0"),
        CommandAction::SetBlock {
            x: 1,
            y: 2,
            z: 3,
            block: AIR
        }
    );
    assert_eq!(
        ok("/setblock 1 2 3 21"),
        CommandAction::SetBlock {
            x: 1,
            y: 2,
            z: 3,
            block: CACTUS
        }
    );
    assert_eq!(
        ok("/ｓｅｔｂｌｏｃｋ １０ ２０ ３０ 石头"),
        CommandAction::SetBlock {
            x: 10,
            y: 20,
            z: 30,
            block: STONE
        }
    );
    assert_eq!(
        ok("setblock 5 6 7 水"),
        CommandAction::SetBlock {
            x: 5,
            y: 6,
            z: 7,
            block: WATER
        }
    );

    let bad_x = format!("/setblock {} 0 0 stone", WORLD_X);
    let bad_y = format!("/setblock 0 {} 0 stone", WORLD_Y);
    let bad_z = format!("/setblock 0 0 {} stone", WORLD_Z);
    let bad_id = format!("/setblock 0 0 0 {}", BLOCK_COUNT);
    for (input, needle) in [
        ("/setblock -1 0 0 stone", "超出范围"),
        (bad_x.as_str(), "超出范围"),
        (bad_y.as_str(), "超出范围"),
        (bad_z.as_str(), "超出范围"),
        ("/setblock 99999999999999999999 0 0 stone", "超出范围"),
        ("/setblock -99999999999999999999 0 0 stone", "超出范围"),
        ("/setblock 0.5 0 0 stone", "整数"),
        (bad_id.as_str(), "未找到方块"),
        ("/setblock 0 0 0 255", "未找到方块"),
        ("/setblock 0 0 0 unknown", "未找到方块"),
        ("/setblock 0 0 0", "用法"),
        ("/setblock 0 0 0 stone extra", "用法"),
    ] {
        let message = err(input);
        assert!(message.contains(needle), "`{input}` → {message}");
    }
}

#[test]
fn fill_accepts_unordered_endpoints_and_enforces_volume_limit() {
    assert_eq!(
        ok("/fill 0 0 0 1 1 1 glass"),
        CommandAction::Fill {
            x1: 0,
            y1: 0,
            z1: 0,
            x2: 1,
            y2: 1,
            z2: 1,
            block: GLASS
        }
    );
    assert_eq!(
        ok("/fill 5 4 3 1 2 1 stone"),
        CommandAction::Fill {
            x1: 5,
            y1: 4,
            z1: 3,
            x2: 1,
            y2: 2,
            z2: 1,
            block: STONE
        }
    );
    assert_eq!(
        ok("/fill 0 0 0 15 15 15 stone"),
        CommandAction::Fill {
            x1: 0,
            y1: 0,
            z1: 0,
            x2: 15,
            y2: 15,
            z2: 15,
            block: STONE
        }
    );
    assert_eq!(
        ok("/fill 15 15 15 0 0 0 sand"),
        CommandAction::Fill {
            x1: 15,
            y1: 15,
            z1: 15,
            x2: 0,
            y2: 0,
            z2: 0,
            block: SAND
        }
    );
    assert_eq!(
        ok("/fill 0 0 0 0 0 0 air"),
        CommandAction::Fill {
            x1: 0,
            y1: 0,
            z1: 0,
            x2: 0,
            y2: 0,
            z2: 0,
            block: AIR
        }
    );
    let mx = WORLD_X as i32 - 1;
    let my = WORLD_Y as i32 - 1;
    let mz = WORLD_Z as i32 - 1;
    assert_eq!(
        ok(&format!("/fill {mx} {my} {mz} {mx} {my} {mz} water")),
        CommandAction::Fill {
            x1: mx,
            y1: my,
            z1: mz,
            x2: mx,
            y2: my,
            z2: mz,
            block: WATER
        }
    );
    assert_eq!(
        ok(&format!("/fill 0 0 0 {mx} 0 0 cactus")),
        CommandAction::Fill {
            x1: 0,
            y1: 0,
            z1: 0,
            x2: mx,
            y2: 0,
            z2: 0,
            block: CACTUS
        }
    );
    assert_eq!(
        ok("/ｆｉｌｌ ０ ０ ０ １ １ １ 玻璃"),
        CommandAction::Fill {
            x1: 0,
            y1: 0,
            z1: 0,
            x2: 1,
            y2: 1,
            z2: 1,
            block: GLASS
        }
    );

    for input in [
        "/fill 0 0 0 16 15 15 stone",
        "/fill 16 15 15 0 0 0 stone",
        "/fill 0 0 0 1 15 128 stone",
        "/fill 159 63 159 0 0 0 air",
        "/fill 0 0 0 15 15 16 stone",
        "/填充 0 0 0 16 15 15 石头",
    ] {
        assert_eq!(err(input), "填充区域过大（最多 4096 格）", "{input}");
    }

    let bad_y = format!("/fill 0 0 0 1 {} 1 stone", WORLD_Y);
    let bad_x = format!("/fill 0 0 0 {} 1 1 stone", WORLD_X);
    let bad_id = format!("/fill 0 0 0 1 1 1 {}", BLOCK_COUNT);
    for (input, needle) in [
        ("/fill 0 0 0 1 1 1", "用法"),
        ("/fill 0 0 0 1 1 1 stone extra", "用法"),
        ("/fill -1 0 0 1 1 1 stone", "超出范围"),
        (bad_y.as_str(), "超出范围"),
        (bad_x.as_str(), "超出范围"),
        ("/fill 99999999999999999999 0 0 1 1 1 stone", "超出范围"),
        ("/fill 0 0 0 1.5 1 1 stone", "整数"),
        (bad_id.as_str(), "未找到方块"),
        ("/fill 0 0 0 1 1 1 nope", "未找到方块"),
    ] {
        let message = err(input);
        assert!(message.contains(needle), "`{input}` → {message}");
    }
}

#[test]
fn seed_shows_and_generates_worlds() {
    for input in ["/seed", "seed", "/种子", "SEED"] {
        assert_eq!(ok(input), CommandAction::ShowSeed, "{input}");
    }
    assert_eq!(ok("/seed 0"), CommandAction::NewWorld(0));
    assert_eq!(ok("/seed 12345"), CommandAction::NewWorld(12345));
    assert_eq!(ok("/seed 0x10"), CommandAction::NewWorld(16));
    assert_eq!(ok("/seed 0XFF"), CommandAction::NewWorld(255));
    assert_eq!(
        ok("/seed 18446744073709551615"),
        CommandAction::NewWorld(u64::MAX)
    );
    assert_eq!(ok("/种子 42"), CommandAction::NewWorld(42));
    assert_eq!(ok("/new 42"), CommandAction::NewWorld(42));
    assert_eq!(ok("/seed １２３"), CommandAction::NewWorld(123));
    assert_eq!(ok("/seed ０ｘ１０"), CommandAction::NewWorld(16));
    assert_eq!(
        ok("/seed 森林"),
        CommandAction::NewWorld(seed_from_text("森林"))
    );
    assert_eq!(
        ok("/seed 我的世界"),
        CommandAction::NewWorld(seed_from_text("我的世界"))
    );
    assert_eq!(
        ok("/种子 森林"),
        CommandAction::NewWorld(seed_from_text("森林"))
    );
    assert_eq!(
        ok("/new Forest"),
        CommandAction::NewWorld(seed_from_text("Forest"))
    );
    assert_ne!(seed_from_text("Forest"), seed_from_text("forest"));

    assert_eq!(parse_seed_argument("123"), 123);
    assert_eq!(parse_seed_argument(" 123 "), 123);
    assert_eq!(parse_seed_argument("１２３"), 123);
    assert_eq!(parse_seed_argument("0x10"), 16);
    assert_eq!(parse_seed_argument(" 森林 "), seed_from_text("森林"));
    assert_eq!(parse_seed_argument("　森林　"), seed_from_text("森林"));
    assert_eq!(parse_seed_argument("Forest"), seed_from_text("Forest"));

    for input in ["/seed a b", "/seed 1 2", "/种子 森林 河", "/new foo bar"] {
        let message = err(input);
        assert!(message.contains("用法"), "`{input}` → {message}");
    }
}

#[test]
fn spawn_and_help_accept_no_arguments_and_aliases() {
    for input in [
        "/spawn",
        "spawn",
        "/home",
        "/出生点",
        "/回城",
        "/SPAWN",
        "/HOME",
    ] {
        assert_eq!(ok(input), CommandAction::TeleportSpawn, "{input}");
    }
    for input in ["/spawn 1", "/spawn now", "/home x", "/出生点 1"] {
        let message = err(input);
        assert!(message.contains("用法"), "`{input}` → {message}");
    }
    for input in ["/help", "help", "/帮助", "/commands", "/HELP"] {
        assert_eq!(ok(input), CommandAction::Help, "{input}");
    }
    for input in ["/help time", "/帮助 1", "/commands all"] {
        let message = err(input);
        assert!(message.contains("用法"), "`{input}` → {message}");
    }
}

#[test]
fn empty_and_unknown_inputs_return_chinese_errors() {
    for input in ["", "   ", "/", "  /  ", "　", "／", "/　"] {
        let message = err(input);
        assert!(message.contains("请输入指令"), "`{input}` → {message}");
    }
    for input in ["/unknown", "hello", "/flyy", "//help", "/时间时间"] {
        let message = err(input);
        assert!(message.contains("未知指令"), "`{input}` → {message}");
        assert!(message.contains("/help"), "`{input}` → {message}");
    }
    assert_eq!(ok("  /help  "), CommandAction::Help);
    assert_eq!(ok("time 12"), CommandAction::TimeSet(12.0));
}

#[test]
fn matching_specs_prefers_prefix_and_keeps_stable_order() {
    let all: Vec<usize> = (0..COMMAND_SPECS.len()).collect();
    for input in ["", "/", "   ", "  /  ", "／", "／　"] {
        assert_eq!(matching_specs(input), all, "`{input}`");
    }
    assert_eq!(matching_specs("/ti"), vec![0]);
    assert_eq!(matching_specs("/t"), vec![0, 1, 14]);
    assert_eq!(matching_specs("/时间"), vec![0]);
    assert_eq!(matching_specs("/帮助"), vec![8]);
    assert_eq!(matching_specs("/zzz"), Vec::<usize>::new());
    assert_eq!(matching_specs("/传送"), vec![1]);
    assert_eq!(matching_specs("/传"), vec![1]);
    assert_eq!(matching_specs("/tele"), vec![1]);
    assert_eq!(matching_specs("/home"), vec![7]);
    assert_eq!(matching_specs("/ho"), vec![7]);
    assert_eq!(matching_specs("/出生"), vec![7]);
    assert_eq!(matching_specs("/回城"), vec![7]);
    assert_eq!(matching_specs("/fly"), vec![2]);
    assert_eq!(matching_specs("/飞行"), vec![2]);
    assert_eq!(matching_specs("/give"), vec![3]);
    assert_eq!(matching_specs("/给予"), vec![3]);
    assert_eq!(matching_specs("/set"), vec![4, 9]);
    assert_eq!(matching_specs("/放置"), vec![4]);
    assert_eq!(matching_specs("/fill"), vec![5]);
    assert_eq!(matching_specs("/填充"), vec![5]);
    assert_eq!(matching_specs("/new"), vec![6]);
    assert_eq!(matching_specs("/sp"), vec![7]);
    assert_eq!(matching_specs("/se"), vec![4, 6, 9]);
    assert_eq!(matching_specs("/see"), vec![6]);
    assert_eq!(matching_specs("/s"), vec![4, 6, 7, 9, 13, 15]);
    assert_eq!(matching_specs("/h"), vec![7, 8]);
    assert_eq!(matching_specs("/he"), vec![8]);
    assert_eq!(matching_specs("/commands"), vec![8]);
    assert_eq!(matching_specs("/HELP"), vec![8]);
    assert_eq!(matching_specs("/view"), vec![10]);
    assert_eq!(matching_specs("/quality"), vec![11]);
    assert_eq!(matching_specs("/volume"), vec![12]);
    assert_eq!(matching_specs("/sound"), vec![13]);
    assert_eq!(matching_specs("/pack"), vec![14]);
    assert_eq!(matching_specs("/save"), vec![15]);
    assert_eq!(matching_specs("/worldinfo"), vec![16]);
    assert_eq!(matching_specs("/settings"), vec![9]);
    assert_eq!(matching_specs("／ｔｉ"), vec![0]);
    assert_eq!(matching_specs("/elp"), vec![8]);
    assert_eq!(matching_specs("/fly on"), vec![2]);
    assert_eq!(matching_specs("/time set noon"), vec![0]);
    assert_eq!(matching_specs("/seed 森林"), vec![6]);
    assert_eq!(matching_specs("/打开操作"), vec![8]);
    assert_eq!(matching_specs("/设置"), vec![9]);
    for input in ["/t", "/s", "/h", "/se", "/设置", "/时间", "/帮助"] {
        let matches = matching_specs(input);
        assert!(
            matches.windows(2).all(|pair| pair[0] < pair[1]),
            "`{input}` → {matches:?}"
        );
    }
}

#[test]
fn block_parsing_covers_all_ids_numbers_and_whitespace() {
    let expected: &[(u8, &str, &str)] = &[
        (AIR, "air", "空气"),
        (GRASS, "grass", "草方块"),
        (DIRT, "dirt", "泥土"),
        (STONE, "stone", "石头"),
        (COBBLE, "cobble", "圆石"),
        (SAND, "sand", "沙子"),
        (LOG, "log", "原木"),
        (LEAVES, "leaves", "树叶"),
        (PINE_LEAVES, "pine_leaves", "云杉叶"),
        (PLANKS, "planks", "木板"),
        (BRICK, "brick", "红砖"),
        (GLASS, "glass", "玻璃"),
        (SNOW, "snow", "雪块"),
        (GLOWSTONE, "glowstone", "萤石"),
        (WATER, "water", "水"),
        (STONE_BRICKS, "stone_bricks", "石砖"),
        (MOSSY_COBBLE, "mossy_cobble", "苔石"),
        (OBSIDIAN, "obsidian", "黑曜石"),
        (ICE, "ice", "冰"),
        (SEA_LANTERN, "sea_lantern", "海晶灯"),
        (BEDROCK, "bedrock", "基岩"),
        (CACTUS, "cactus", "仙人掌"),
    ];
    for (id, english, chinese) in expected {
        assert_eq!(parse_block_any(english), Some(*id), "{english}");
        assert_eq!(parse_block_any(chinese), Some(*id), "{chinese}");
        assert_eq!(parse_block_any(&english.to_ascii_uppercase()), Some(*id));
        assert_eq!(parse_block_any(&format!("  {chinese}  ")), Some(*id));
    }
    for id in 22..BLOCK_COUNT {
        let info = crate::block::def(id);
        assert_eq!(parse_block_any(info.name_en), Some(id), "{}", info.name_en);
        assert_eq!(parse_block_any(info.name_zh), Some(id), "{}", info.name_zh);
    }
    for id in 72..BLOCK_COUNT {
        let info = crate::block::def(id);
        let snake = info.name_en.to_ascii_lowercase().replace(' ', "_");
        let compact = snake.replace('_', "");
        assert_eq!(parse_block_any(&snake), Some(id), "{snake}");
        assert_eq!(parse_block_any(&compact), Some(id), "{compact}");
    }
    for id in 0..BLOCK_COUNT {
        assert_eq!(parse_block_any(&id.to_string()), Some(id));
    }
    assert_eq!(parse_block_any("０"), Some(AIR));
    assert_eq!(parse_block_any("２１"), Some(CACTUS));
    assert_eq!(parse_block_any("２２"), Some(crate::block::PODZOL));
    assert_eq!(parse_block_any("56"), Some(crate::block::BLUE_WOOL));
    assert_eq!(parse_block_any("57"), Some(crate::block::JUNGLE_LOG));
    assert_eq!(parse_block_any("71"), Some(crate::block::DEAD_BUSH));
    assert_eq!(parse_block_any("72"), Some(block::ORANGE_WOOL));
    assert_eq!(parse_block_any("100"), Some(block::BLACK_STAINED_GLASS));
    assert_eq!(parse_block_any("101"), Some(block::GRANITE));
    assert_eq!(parse_block_any("ｓｔｏｎｅ"), Some(STONE));
    assert_eq!(parse_block_any("stone bricks"), Some(STONE_BRICKS));
    assert_eq!(parse_block_any("OAK LOG"), Some(LOG));
    let out_of_range = BLOCK_COUNT.to_string();
    for invalid in [
        out_of_range.as_str(),
        "255",
        "-1",
        "+1",
        "1.0",
        "",
        "   ",
        "不存在",
        "ston",
    ] {
        assert_eq!(parse_block_any(invalid), None, "{invalid}");
    }
}

#[test]
fn colored_wool_and_stained_glass_aliases_parse() {
    let aliases: &[(&str, u8)] = &[
        ("orange_wool", block::ORANGE_WOOL),
        ("orangewool", block::ORANGE_WOOL),
        ("orange wool", block::ORANGE_WOOL),
        ("橙色羊毛", block::ORANGE_WOOL),
        ("橙羊毛", block::ORANGE_WOOL),
        ("magenta_wool", block::MAGENTA_WOOL),
        ("品红色羊毛", block::MAGENTA_WOOL),
        ("品红羊毛", block::MAGENTA_WOOL),
        ("light_blue_wool", block::LIGHT_BLUE_WOOL),
        ("lightbluewool", block::LIGHT_BLUE_WOOL),
        ("淡蓝色羊毛", block::LIGHT_BLUE_WOOL),
        ("淡蓝羊毛", block::LIGHT_BLUE_WOOL),
        ("浅蓝羊毛", block::LIGHT_BLUE_WOOL),
        ("yellow_wool", block::YELLOW_WOOL),
        ("黄羊毛", block::YELLOW_WOOL),
        ("lime_wool", block::LIME_WOOL),
        ("黄绿色羊毛", block::LIME_WOOL),
        ("黄绿羊毛", block::LIME_WOOL),
        ("pink_wool", block::PINK_WOOL),
        ("粉红羊毛", block::PINK_WOOL),
        ("粉羊毛", block::PINK_WOOL),
        ("gray_wool", block::GRAY_WOOL),
        ("灰色羊毛", block::GRAY_WOOL),
        ("灰羊毛", block::GRAY_WOOL),
        ("light_gray_wool", block::LIGHT_GRAY_WOOL),
        ("lightgraywool", block::LIGHT_GRAY_WOOL),
        ("淡灰色羊毛", block::LIGHT_GRAY_WOOL),
        ("淡灰羊毛", block::LIGHT_GRAY_WOOL),
        ("浅灰羊毛", block::LIGHT_GRAY_WOOL),
        ("cyan_wool", block::CYAN_WOOL),
        ("青羊毛", block::CYAN_WOOL),
        ("purple_wool", block::PURPLE_WOOL),
        ("紫羊毛", block::PURPLE_WOOL),
        ("brown_wool", block::BROWN_WOOL),
        ("棕羊毛", block::BROWN_WOOL),
        ("褐羊毛", block::BROWN_WOOL),
        ("green_wool", block::GREEN_WOOL),
        ("绿色羊毛", block::GREEN_WOOL),
        ("绿羊毛", block::GREEN_WOOL),
        ("black_wool", block::BLACK_WOOL),
        ("blackwool", block::BLACK_WOOL),
        ("黑色羊毛", block::BLACK_WOOL),
        ("黑羊毛", block::BLACK_WOOL),
        ("white_stained_glass", block::WHITE_STAINED_GLASS),
        ("whitestainedglass", block::WHITE_STAINED_GLASS),
        ("白色染色玻璃", block::WHITE_STAINED_GLASS),
        ("白色玻璃", block::WHITE_STAINED_GLASS),
        ("白玻璃", block::WHITE_STAINED_GLASS),
        ("orange_stained_glass", block::ORANGE_STAINED_GLASS),
        ("orangestainedglass", block::ORANGE_STAINED_GLASS),
        ("橙色染色玻璃", block::ORANGE_STAINED_GLASS),
        ("橙色玻璃", block::ORANGE_STAINED_GLASS),
        ("橙玻璃", block::ORANGE_STAINED_GLASS),
        ("magenta_stained_glass", block::MAGENTA_STAINED_GLASS),
        ("品红色染色玻璃", block::MAGENTA_STAINED_GLASS),
        ("品红玻璃", block::MAGENTA_STAINED_GLASS),
        ("light_blue_stained_glass", block::LIGHT_BLUE_STAINED_GLASS),
        ("lightbluestainedglass", block::LIGHT_BLUE_STAINED_GLASS),
        ("淡蓝色染色玻璃", block::LIGHT_BLUE_STAINED_GLASS),
        ("淡蓝玻璃", block::LIGHT_BLUE_STAINED_GLASS),
        ("浅蓝玻璃", block::LIGHT_BLUE_STAINED_GLASS),
        ("yellow_stained_glass", block::YELLOW_STAINED_GLASS),
        ("黄色染色玻璃", block::YELLOW_STAINED_GLASS),
        ("黄玻璃", block::YELLOW_STAINED_GLASS),
        ("lime_stained_glass", block::LIME_STAINED_GLASS),
        ("黄绿色染色玻璃", block::LIME_STAINED_GLASS),
        ("黄绿玻璃", block::LIME_STAINED_GLASS),
        ("pink_stained_glass", block::PINK_STAINED_GLASS),
        ("粉红色染色玻璃", block::PINK_STAINED_GLASS),
        ("粉色玻璃", block::PINK_STAINED_GLASS),
        ("粉玻璃", block::PINK_STAINED_GLASS),
        ("gray_stained_glass", block::GRAY_STAINED_GLASS),
        ("灰色染色玻璃", block::GRAY_STAINED_GLASS),
        ("灰玻璃", block::GRAY_STAINED_GLASS),
        ("light_gray_stained_glass", block::LIGHT_GRAY_STAINED_GLASS),
        ("lightgraystainedglass", block::LIGHT_GRAY_STAINED_GLASS),
        ("淡灰色染色玻璃", block::LIGHT_GRAY_STAINED_GLASS),
        ("淡灰色玻璃", block::LIGHT_GRAY_STAINED_GLASS),
        ("淡灰玻璃", block::LIGHT_GRAY_STAINED_GLASS),
        ("浅灰玻璃", block::LIGHT_GRAY_STAINED_GLASS),
        ("cyan_stained_glass", block::CYAN_STAINED_GLASS),
        ("青色染色玻璃", block::CYAN_STAINED_GLASS),
        ("青玻璃", block::CYAN_STAINED_GLASS),
        ("purple_stained_glass", block::PURPLE_STAINED_GLASS),
        ("紫色染色玻璃", block::PURPLE_STAINED_GLASS),
        ("紫玻璃", block::PURPLE_STAINED_GLASS),
        ("blue_stained_glass", block::BLUE_STAINED_GLASS),
        ("蓝色染色玻璃", block::BLUE_STAINED_GLASS),
        ("蓝玻璃", block::BLUE_STAINED_GLASS),
        ("brown_stained_glass", block::BROWN_STAINED_GLASS),
        ("棕色染色玻璃", block::BROWN_STAINED_GLASS),
        ("棕玻璃", block::BROWN_STAINED_GLASS),
        ("green_stained_glass", block::GREEN_STAINED_GLASS),
        ("绿色染色玻璃", block::GREEN_STAINED_GLASS),
        ("绿玻璃", block::GREEN_STAINED_GLASS),
        ("red_stained_glass", block::RED_STAINED_GLASS),
        ("红色染色玻璃", block::RED_STAINED_GLASS),
        ("红玻璃", block::RED_STAINED_GLASS),
        ("black_stained_glass", block::BLACK_STAINED_GLASS),
        ("blackstainedglass", block::BLACK_STAINED_GLASS),
        ("黑色染色玻璃", block::BLACK_STAINED_GLASS),
        ("黑色玻璃", block::BLACK_STAINED_GLASS),
        ("黑玻璃", block::BLACK_STAINED_GLASS),
    ];
    for (alias, id) in aliases {
        assert_eq!(parse_block_any(alias), Some(*id), "{alias}");
    }
    assert_eq!(parse_block_any("101"), Some(block::GRANITE));
}

#[test]
fn hotbar_positions_and_hotbar_block_filter() {
    for id in [AIR, WATER, BEDROCK] {
        assert_eq!(hotbar_position(id), None, "block {id}");
        assert_eq!(parse_block_hotbar(&id.to_string()), None);
        assert_eq!(parse_block_hotbar(crate::block::def(id).name_zh), None);
        assert_eq!(parse_block_hotbar(crate::block::def(id).name_en), None);
    }
    let out_of_range = BLOCK_COUNT.to_string();
    for invalid in ["0", "14", "20", out_of_range.as_str(), "air", "水", "基岩"] {
        assert_eq!(parse_block_hotbar(invalid), None, "{invalid}");
    }
    for id in [block::JUNGLE_LOG, block::DEAD_BUSH] {
        let position = hotbar_position(id);
        assert!(position.is_some(), "block {id} should be in the hotbar");
        let (page, slot) = position.unwrap();
        assert_eq!(palette_block(page, slot), Some(id));
    }
    assert_eq!(hotbar_position(255), None);
    let count = (0..BLOCK_COUNT)
        .filter(|&id| hotbar_position(id).is_some())
        .count();
    assert_eq!(count, BLOCK_COUNT as usize - 3);
    for (page, slots) in HOTBARS.iter().enumerate() {
        for (slot, &id) in slots.iter().enumerate() {
            if id == crate::block::EMPTY_SLOT {
                assert!(palette_block(page, slot).is_none());
                continue;
            }
            assert_eq!(hotbar_position(id), Some((page, slot)));
            assert_eq!(parse_block_hotbar(&id.to_string()), Some(id));
            assert_eq!(parse_block_hotbar(crate::block::def(id).name_zh), Some(id));
            assert_eq!(parse_block_hotbar(crate::block::def(id).name_en), Some(id));
        }
    }
}

#[test]
fn settings_and_utility_commands_parse_with_validation() {
    use crate::settings::RenderQuality;
    assert_eq!(ok("/settings"), CommandAction::OpenSettings);
    assert_eq!(ok("/设置"), CommandAction::OpenSettings);
    assert_eq!(ok("/view 96"), CommandAction::SetViewDistance(96.0));
    assert_eq!(ok("/视距 160"), CommandAction::SetViewDistance(160.0));
    assert_eq!(
        ok("/settings view 72"),
        CommandAction::SetViewDistance(72.0)
    );
    assert!(err("/view 47").contains("48–160"));
    assert!(err("/view 161").contains("48–160"));
    assert!(err("/view nan").contains("数字"));
    assert_eq!(
        ok("/quality low"),
        CommandAction::SetRenderQuality(RenderQuality::Low)
    );
    assert_eq!(
        ok("/画质 均衡"),
        CommandAction::SetRenderQuality(RenderQuality::Medium)
    );
    assert_eq!(
        ok("/settings quality 精细"),
        CommandAction::SetRenderQuality(RenderQuality::High)
    );
    assert!(err("/quality ultra").contains("无法识别"));
    assert_eq!(ok("/volume 70"), CommandAction::SetVolume(70));
    assert_eq!(ok("/volume 70%"), CommandAction::SetVolume(70));
    assert_eq!(ok("/settings volume 0"), CommandAction::SetVolume(0));
    assert!(err("/volume 101").contains("0–100"));
    assert!(err("/volume -1").contains("0–100"));
    assert_eq!(ok("/sound on"), CommandAction::SetSound(Some(true)));
    assert_eq!(ok("/声音 off"), CommandAction::SetSound(Some(false)));
    assert_eq!(ok("/sound"), CommandAction::SetSound(None));
    assert_eq!(
        ok("/settings sound off"),
        CommandAction::SetSound(Some(false))
    );
    assert_eq!(
        ok("/pack minecraft"),
        CommandAction::SetTexturePack("minecraft".to_string())
    );
    assert_eq!(
        ok("/材质包 自动"),
        CommandAction::SetTexturePack("auto".to_string())
    );
    assert_eq!(
        ok("/pack none"),
        CommandAction::SetTexturePack("none".to_string())
    );
    assert!(err("/pack ../bad").contains("无效"));
    assert_eq!(ok("/save"), CommandAction::SaveNow);
    assert_eq!(ok("/保存"), CommandAction::SaveNow);
    assert_eq!(ok("/worldinfo"), CommandAction::WorldInfo);
    assert_eq!(ok("/状态"), CommandAction::WorldInfo);
    assert_eq!(ok("/settings reset"), CommandAction::ResetSettings);
    assert!(err("/settings unknown").contains("/settings"));
    assert!(err("/save extra").contains("/save"));
    assert!(err("/worldinfo extra").contains("/worldinfo"));
}

#[test]
fn expanded_palette_materials_are_selectable_and_saveable() {
    // Storage, command parsing and the creative bar must all agree on these IDs.
    // ID 100 and its quick slot are the last entries from the original palette.
    assert_eq!(parse_block_any("black_stained_glass"), Some(100));
    assert_eq!(hotbar_position(100), Some((11, 6)));
    let samples = [
        ("granite", "花岗岩"),
        ("deepslate_tiles", "深板岩瓦"),
        ("quartz_pillar", "石英柱"),
        ("oxidized_cut_copper", "氧化切制铜块"),
        ("cherry_planks", "樱花木板"),
        ("ochre_froglight", "赭黄蛙明灯"),
        ("cyan_concrete", "青色混凝土"),
        ("red_terracotta", "红色陶瓦"),
    ];
    for (slug, zh) in samples {
        let id = parse_block_hotbar(slug).unwrap_or_else(|| panic!("unselectable: {slug}"));
        assert!(id > 100);
        assert_eq!(parse_block_hotbar(zh), Some(id));
        assert_eq!(parse_block_hotbar(&slug.replace('_', "")), Some(id));
        let (page, slot) = hotbar_position(id).unwrap();
        assert_eq!(palette_block(page, slot), Some(id));
        assert!(
            crate::block::inventory_tab_items(crate::block::inventory_tab_for_block(id))
                .contains(&id)
        );
    }
    assert_eq!(
        parse_block_hotbar("氧化的切制铜块"),
        Some(block::OXIDIZED_CUT_COPPER)
    );
    let ids: Vec<u8> = (0..BLOCK_COUNT).collect();
    let (mode, payload) = crate::world::encode_save_blocks(&ids);
    assert_eq!(
        crate::world::decode_save_blocks(mode, &payload, ids.len()).unwrap(),
        ids
    );
    let repeated: Vec<u8> = ids.iter().flat_map(|&id| [id; 8]).collect();
    let (mode, payload) = crate::world::encode_save_blocks(&repeated);
    assert_eq!(mode, 1);
    assert_eq!(
        crate::world::decode_save_blocks(mode, &payload, repeated.len()).unwrap(),
        repeated
    );
}

#[test]
fn building_expansion_preserves_slots_and_uses_high_bytes_in_v4() {
    use crate::block::{def, inventory_tab_items, is_targetable, is_valid_id};

    assert_eq!(hotbar_position(100), Some((11, 6)));
    assert_eq!(hotbar_position(186), Some((21, 6)));
    assert_eq!(palette_block(21, 7), None);
    for (id, english, chinese, tab) in [
        (187, "polished_tuff", "磨制凝灰岩", 0),
        (196, "chiseled_red_sandstone", "錾制红砂岩", 0),
        (204, "gilded_blackstone", "镶金黑石", 2),
        (205, "stripped_oak_log", "去皮橡木原木", 0),
        (215, "warped_planks", "诡异木板", 0),
        (226, "oxidized_chiseled_copper", "氧化的雕纹铜块", 0),
        (234, "chiseled_bookshelf", "雕纹书架", 3),
        (238, "pearlescent_froglight", "珠光蛙明灯", 3),
        (254, "black_glazed_terracotta", "黑色带釉陶瓦", 1),
    ] {
        assert_eq!(
            ok(&format!("/give {english}")),
            CommandAction::GiveBlock(id)
        );
        assert_eq!(
            ok(&format!("/give {chinese}")),
            CommandAction::GiveBlock(id)
        );
        assert_eq!(def(id).name_zh, chinese);
        assert!(
            inventory_tab_items(tab).contains(&id),
            "missing {english} in tab {tab}"
        );
    }
    assert_eq!(parse_block_hotbar("254"), Some(254));
    assert!(is_valid_id(254));
    assert!(!is_valid_id(255));
    assert!(!is_targetable(255));
    assert_eq!(parse_block_any("255"), None);

    // Literal v4 runs representing a previous release's material and the newest one.
    let blocks = [186, 186, 186, 186, 254, 254, 254, 254];
    let (mode, payload) = crate::world::encode_save_blocks(&blocks);
    assert_eq!(mode, 1);
    assert_eq!(payload, [186, 4, 0, 254, 4, 0]);
    assert_eq!(
        crate::world::decode_save_blocks(1, &[186, 4, 0, 254, 4, 0], 8).unwrap(),
        blocks
    );
}
