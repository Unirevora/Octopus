use crate::block::{palette_block, BLOCK_COUNT, PALETTE_PAGES};
use crate::settings::RenderQuality;
use crate::world::{seed_from_text, WORLD_X, WORLD_Y, WORLD_Z};

#[derive(Clone, Debug, PartialEq)]
pub enum CommandAction {
    Help,
    TimeSet(f32),
    TimeAdd(f32),
    TimeFreeze(bool),
    Teleport {
        x: f32,
        y: f32,
        z: f32,
    },
    TeleportSpawn,
    SetFlying(Option<bool>),
    GiveBlock(u8),
    SetBlock {
        x: i32,
        y: i32,
        z: i32,
        block: u8,
    },
    Fill {
        x1: i32,
        y1: i32,
        z1: i32,
        x2: i32,
        y2: i32,
        z2: i32,
        block: u8,
    },
    ShowSeed,
    NewWorld(u64),
    OpenSettings,
    SetViewDistance(f32),
    SetRenderQuality(RenderQuality),
    SetSound(Option<bool>),
    SetVolume(u8),
    SetTexturePack(String),
    SaveNow,
    WorldInfo,
    ResetSettings,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub usage: &'static str,
    pub template: &'static str,
    pub summary: &'static str,
    pub aliases: &'static [&'static str],
}

pub static COMMAND_SPECS: [CommandSpec; 17] = [
    CommandSpec {
        name: "time",
        usage: "/time set <hour>",
        template: "/time set ",
        summary: "设置、快进或冻结世界时间（支持 day/noon/sunset/midnight 与中文）",
        aliases: &["时间"],
    },
    CommandSpec {
        name: "tp",
        usage: "/tp <x> <y> <z>",
        template: "/tp ",
        summary: "传送到坐标，或用 /tp spawn 返回出生点",
        aliases: &["传送", "teleport"],
    },
    CommandSpec {
        name: "fly",
        usage: "/fly [on|off]",
        template: "/fly ",
        summary: "开启、关闭或切换飞行",
        aliases: &["飞行"],
    },
    CommandSpec {
        name: "give",
        usage: "/give <block>",
        template: "/give ",
        summary: "选择指定方块到材料栏（支持中英文名称）",
        aliases: &["给予"],
    },
    CommandSpec {
        name: "setblock",
        usage: "/setblock <x> <y> <z> <block>",
        template: "/setblock ",
        summary: "在指定坐标设置一个方块",
        aliases: &["放置"],
    },
    CommandSpec {
        name: "fill",
        usage: "/fill <x1> <y1> <z1> <x2> <y2> <z2> <block>",
        template: "/fill ",
        summary: "用方块填充长方体区域（最多 4096 格）",
        aliases: &["填充"],
    },
    CommandSpec {
        name: "seed",
        usage: "/seed [name|number]",
        template: "/seed ",
        summary: "显示当前种子；带参数时生成该种子的新世界",
        aliases: &["种子", "new"],
    },
    CommandSpec {
        name: "spawn",
        usage: "/spawn",
        template: "/spawn",
        summary: "传送回出生点",
        aliases: &["home", "出生点", "回城"],
    },
    CommandSpec {
        name: "help",
        usage: "/help",
        template: "/help",
        summary: "打开操作与指令说明",
        aliases: &["帮助", "commands"],
    },
    CommandSpec {
        name: "settings",
        usage: "/settings [view|quality|volume|sound|pack|reset]",
        template: "/settings ",
        summary: "打开设置或直接修改视距、画质、音量、声音与材质包",
        aliases: &["设置", "options", "config"],
    },
    CommandSpec {
        name: "view",
        usage: "/view <48-160>",
        template: "/view ",
        summary: "设置视距（方块，默认 104，实时生效）",
        aliases: &["视距", "distance"],
    },
    CommandSpec {
        name: "quality",
        usage: "/quality <low|medium|high>",
        template: "/quality ",
        summary: "设置渲染精度：低 / 中 / 高（也支持 流畅/均衡/精细）",
        aliases: &["画质", "精度", "render"],
    },
    CommandSpec {
        name: "volume",
        usage: "/volume <0-100>",
        template: "/volume ",
        summary: "设置主音量百分比",
        aliases: &["音量"],
    },
    CommandSpec {
        name: "sound",
        usage: "/sound [on|off]",
        template: "/sound ",
        summary: "开启、关闭或切换声音",
        aliases: &["声音"],
    },
    CommandSpec {
        name: "pack",
        usage: "/pack <auto|none|包名>",
        template: "/pack ",
        summary: "选择本地材质包（下次启动生效）",
        aliases: &["材质", "材质包", "texture", "texturepack"],
    },
    CommandSpec {
        name: "save",
        usage: "/save",
        template: "/save",
        summary: "立即保存当前世界",
        aliases: &["保存"],
    },
    CommandSpec {
        name: "worldinfo",
        usage: "/worldinfo",
        template: "/worldinfo",
        summary: "显示世界尺寸、种子、当前坐标与群系",
        aliases: &["info", "世界信息", "状态"],
    },
];

static BLOCK_ALIASES: [&[&str]; crate::block::EXPANSION_START as usize] = [
    &["air", "空气"],
    &["grass", "草方块", "草", "grass_block"],
    &["dirt", "泥土", "土", "土块"],
    &["stone", "石头", "石"],
    &["cobble", "cobblestone", "圆石", "鹅卵石"],
    &["sand", "沙子", "沙"],
    &["log", "oak_log", "oaklog", "原木", "橡木原木", "橡木"],
    &[
        "leaves",
        "leaf",
        "oak_leaves",
        "oakleaves",
        "树叶",
        "橡树叶",
    ],
    &[
        "pine_leaves",
        "pine_needles",
        "pineleaves",
        "pine",
        "spruce_leaves",
        "spruce",
        "云杉叶",
        "松针",
        "松叶",
    ],
    &["planks", "plank", "oak_planks", "橡木木板", "木板"],
    &["brick", "bricks", "红砖", "砖块"],
    &["glass", "玻璃"],
    &["snow", "snow_block", "雪块", "雪"],
    &["glowstone", "萤石", "荧光石"],
    &["water", "水", "水方块"],
    &["stone_bricks", "stone_brick", "stonebricks", "石砖"],
    &[
        "mossy_cobble",
        "mossy",
        "mossycobble",
        "mossy_cobblestone",
        "苔石",
    ],
    &["obsidian", "黑曜石"],
    &["ice", "packed_ice", "冰", "冰块"],
    &["sea_lantern", "sealantern", "海晶灯"],
    &["bedrock", "基岩"],
    &["cactus", "仙人掌"],
    &["podzol", "灰化土"],
    &["red_sand", "redsand", "红沙"],
    &["gravel", "沙砾", "砾石"],
    &["clay", "黏土", "粘土"],
    &["spruce_log", "sprucelog", "云杉原木", "云杉木"],
    &["birch_log", "birchlog", "白桦原木", "白桦木"],
    &["birch_leaves", "birchleaves", "birch", "白桦树叶", "白桦叶"],
    &["moss_block", "mossblock", "moss", "苔藓块", "苔藓"],
    &["pumpkin", "南瓜"],
    &["coal_ore", "coalore", "煤矿石", "煤矿"],
    &["iron_ore", "ironore", "铁矿石", "铁矿"],
    &["gold_ore", "goldore", "金矿石", "金矿"],
    &["diamond_ore", "diamondore", "钻石矿石", "钻石矿"],
    &["emerald_ore", "emeraldore", "绿宝石矿石", "绿宝石矿"],
    &["lapis_ore", "lapisore", "青金石矿石", "青金石矿"],
    &["coal_block", "coalblock", "block_of_coal", "煤炭块"],
    &["iron_block", "ironblock", "block_of_iron", "铁块"],
    &["gold_block", "goldblock", "block_of_gold", "金块"],
    &[
        "diamond_block",
        "diamondblock",
        "block_of_diamond",
        "钻石块",
    ],
    &[
        "emerald_block",
        "emeraldblock",
        "block_of_emerald",
        "绿宝石块",
    ],
    &["lapis_block", "lapisblock", "block_of_lapis", "青金石块"],
    &["spruce_planks", "spruceplanks", "云杉木板", "云杉板"],
    &["birch_planks", "birchplanks", "白桦木板", "白桦板"],
    &[
        "mossy_stone_bricks",
        "mossystonebricks",
        "mossy_stone_brick",
        "苔石砖",
    ],
    &[
        "cracked_stone_bricks",
        "crackedstonebricks",
        "cracked_stone_brick",
        "裂纹石砖",
    ],
    &[
        "chiseled_stone_bricks",
        "chiseledstonebricks",
        "chiseled_stone_brick",
        "雕纹石砖",
    ],
    &["sandstone", "砂岩"],
    &["red_sandstone", "redsandstone", "红砂岩"],
    &["terracotta", "陶瓦", "陶土"],
    &["bookshelf", "书架"],
    &["crafting_table", "craftingtable", "crafting", "工作台"],
    &["furnace", "熔炉"],
    &["white_wool", "whitewool", "羊毛", "白色羊毛", "白羊毛"],
    &["red_wool", "redwool", "红色羊毛", "红羊毛"],
    &["blue_wool", "bluewool", "蓝色羊毛", "蓝羊毛"],
    &[
        "jungle_log",
        "junglelog",
        "log_jungle",
        "丛林原木",
        "丛林木",
    ],
    &[
        "jungle_leaves",
        "jungleleaves",
        "leaves_jungle",
        "丛林树叶",
        "丛林叶",
    ],
    &[
        "acacia_log",
        "acacialog",
        "log_acacia",
        "金合欢原木",
        "金合欢木",
    ],
    &[
        "acacia_leaves",
        "acacialeaves",
        "leaves_acacia",
        "金合欢树叶",
        "金合欢叶",
    ],
    &[
        "dark_oak_log",
        "darkoaklog",
        "log_big_oak",
        "深色橡木原木",
        "深色橡木",
        "黑橡木原木",
    ],
    &[
        "dark_oak_leaves",
        "darkoakleaves",
        "leaves_big_oak",
        "深色橡木树叶",
        "深色橡树叶",
    ],
    &["short_grass", "grass_plant", "矮草", "草丛"],
    &["fern", "蕨", "蕨类"],
    &["poppy", "rose", "虞美人", "玫瑰"],
    &["dandelion", "蒲公英"],
    &["cornflower", "矢车菊"],
    &["oxeye_daisy", "daisy", "滨菊", "雏菊"],
    &["red_mushroom", "redmushroom", "红蘑菇", "红菇"],
    &["brown_mushroom", "brownmushroom", "棕蘑菇", "褐蘑菇"],
    &["dead_bush", "deadbush", "枯萎灌木", "枯灌木"],
    &["orange_wool", "orangewool", "橙色羊毛", "橙羊毛"],
    &[
        "magenta_wool",
        "magentawool",
        "品红色羊毛",
        "品红羊毛",
        "洋红色羊毛",
        "洋红羊毛",
    ],
    &[
        "light_blue_wool",
        "lightbluewool",
        "淡蓝色羊毛",
        "淡蓝羊毛",
        "浅蓝色羊毛",
        "浅蓝羊毛",
    ],
    &["yellow_wool", "yellowwool", "黄色羊毛", "黄羊毛"],
    &["lime_wool", "limewool", "黄绿色羊毛", "黄绿羊毛"],
    &[
        "pink_wool",
        "pinkwool",
        "粉红色羊毛",
        "粉红羊毛",
        "粉色羊毛",
        "粉羊毛",
    ],
    &["gray_wool", "graywool", "灰色羊毛", "灰羊毛"],
    &[
        "light_gray_wool",
        "lightgraywool",
        "淡灰色羊毛",
        "淡灰羊毛",
        "浅灰色羊毛",
        "浅灰羊毛",
    ],
    &["cyan_wool", "cyanwool", "青色羊毛", "青羊毛"],
    &["purple_wool", "purplewool", "紫色羊毛", "紫羊毛"],
    &[
        "brown_wool",
        "brownwool",
        "棕色羊毛",
        "棕羊毛",
        "褐色羊毛",
        "褐羊毛",
    ],
    &["green_wool", "greenwool", "绿色羊毛", "绿羊毛"],
    &["black_wool", "blackwool", "黑色羊毛", "黑羊毛"],
    &[
        "white_stained_glass",
        "whitestainedglass",
        "白色染色玻璃",
        "白色玻璃",
        "白玻璃",
    ],
    &[
        "orange_stained_glass",
        "orangestainedglass",
        "橙色染色玻璃",
        "橙色玻璃",
        "橙玻璃",
    ],
    &[
        "magenta_stained_glass",
        "magentastainedglass",
        "品红色染色玻璃",
        "品红色玻璃",
        "品红玻璃",
        "洋红色染色玻璃",
        "洋红色玻璃",
        "洋红玻璃",
    ],
    &[
        "light_blue_stained_glass",
        "lightbluestainedglass",
        "淡蓝色染色玻璃",
        "淡蓝色玻璃",
        "淡蓝玻璃",
        "浅蓝色染色玻璃",
        "浅蓝色玻璃",
        "浅蓝玻璃",
    ],
    &[
        "yellow_stained_glass",
        "yellowstainedglass",
        "黄色染色玻璃",
        "黄色玻璃",
        "黄玻璃",
    ],
    &[
        "lime_stained_glass",
        "limestainedglass",
        "黄绿色染色玻璃",
        "黄绿色玻璃",
        "黄绿玻璃",
    ],
    &[
        "pink_stained_glass",
        "pinkstainedglass",
        "粉红色染色玻璃",
        "粉红色玻璃",
        "粉红玻璃",
        "粉色染色玻璃",
        "粉色玻璃",
        "粉玻璃",
    ],
    &[
        "gray_stained_glass",
        "graystainedglass",
        "灰色染色玻璃",
        "灰色玻璃",
        "灰玻璃",
    ],
    &[
        "light_gray_stained_glass",
        "lightgraystainedglass",
        "淡灰色染色玻璃",
        "淡灰色玻璃",
        "淡灰玻璃",
        "浅灰色染色玻璃",
        "浅灰色玻璃",
        "浅灰玻璃",
    ],
    &[
        "cyan_stained_glass",
        "cyanstainedglass",
        "青色染色玻璃",
        "青色玻璃",
        "青玻璃",
    ],
    &[
        "purple_stained_glass",
        "purplestainedglass",
        "紫色染色玻璃",
        "紫色玻璃",
        "紫玻璃",
    ],
    &[
        "blue_stained_glass",
        "bluestainedglass",
        "蓝色染色玻璃",
        "蓝色玻璃",
        "蓝玻璃",
    ],
    &[
        "brown_stained_glass",
        "brownstainedglass",
        "棕色染色玻璃",
        "棕色玻璃",
        "棕玻璃",
        "褐色染色玻璃",
        "褐色玻璃",
        "褐玻璃",
    ],
    &[
        "green_stained_glass",
        "greenstainedglass",
        "绿色染色玻璃",
        "绿色玻璃",
        "绿玻璃",
    ],
    &[
        "red_stained_glass",
        "redstainedglass",
        "红色染色玻璃",
        "红色玻璃",
        "红玻璃",
    ],
    &[
        "black_stained_glass",
        "blackstainedglass",
        "黑色染色玻璃",
        "黑色玻璃",
        "黑玻璃",
    ],
];

const EMPTY_INPUT_ERROR: &str = "请输入指令，例如 /help";
const TIME_USAGE: &str =
    "用法：/time set <hour>，例如 /time set noon；也可用 /time add <小时数>、/time freeze、/time resume";
const TP_USAGE: &str = "用法：/tp <x> <y> <z>，或 /tp spawn 返回出生点";
const FLY_USAGE: &str = "用法：/fly [on|off]（不带参数可切换飞行）";
const GIVE_USAGE: &str = "用法：/give <block>，例如 /give grass 或 /give 草方块";
const SETBLOCK_USAGE: &str = "用法：/setblock <x> <y> <z> <block>，例如 /setblock 10 20 30 stone";
const FILL_USAGE: &str = "用法：/fill <x1> <y1> <z1> <x2> <y2> <z2> <block>";
const SEED_USAGE: &str = "用法：/seed [name|number]";
const SPAWN_USAGE: &str = "用法：/spawn（不接受参数）";
const HELP_USAGE: &str = "用法：/help（不接受参数）";
const SETTINGS_USAGE: &str =
    "用法：/settings [view <48-160>|quality <low|medium|high>|volume <0-100>|sound <on|off>|pack <auto|none|包名>|reset]";
const VIEW_USAGE: &str = "用法：/view <48-160>（单位方块，例如 /view 96）";
const QUALITY_USAGE: &str = "用法：/quality <low|medium|high>（也支持 流畅/均衡/精细、低/中/高）";
const VOLUME_USAGE: &str = "用法：/volume <0-100>（例如 /volume 70）";
const SOUND_USAGE: &str = "用法：/sound [on|off]（不带参数时切换）";
const PACK_USAGE: &str = "用法：/pack <auto|none|包名>（下次启动生效）";
const SAVE_USAGE: &str = "用法：/save（不接受参数）";
const WORLDINFO_USAGE: &str = "用法：/worldinfo（不接受参数）";
const MAX_TIME_HOURS: f32 = 1_000_000.0;
const MAX_FILL_VOLUME: i64 = 4096;

pub fn normalize_input(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{FF01}'..='\u{FF5E}' => {
                let half = char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch);
                normalized.push(half);
            }
            '\u{3000}' => normalized.push(' '),
            _ => normalized.push(ch),
        }
    }
    normalized.trim().to_string()
}

pub fn parse_seed_argument(token: &str) -> u64 {
    let normalized = normalize_input(token);
    seed_from_text(&normalized)
}

pub fn parse_block_any(token: &str) -> Option<u8> {
    let normalized = normalize_input(token);
    if normalized.is_empty() {
        return None;
    }
    let key = normalized
        .split_whitespace()
        .map(|part| part.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_");
    if key.bytes().all(|byte| byte.is_ascii_digit()) {
        let id = key.parse::<u8>().ok()?;
        return (id < BLOCK_COUNT).then_some(id);
    }
    BLOCK_ALIASES
        .iter()
        .position(|aliases| aliases.contains(&key.as_str()))
        .map(|index| index as u8)
        .or_else(|| crate::block::lookup_material(&key))
}

pub fn parse_block_hotbar(token: &str) -> Option<u8> {
    let block = parse_block_any(token)?;
    hotbar_position(block).map(|_| block)
}

pub fn hotbar_position(block: u8) -> Option<(usize, usize)> {
    for page in 0..PALETTE_PAGES {
        for slot in 0..9 {
            if palette_block(page, slot) == Some(block) {
                return Some((page, slot));
            }
        }
    }
    None
}

pub fn parse_command(input: &str) -> Result<CommandAction, String> {
    let tokens = tokenize(input);
    let Some(command) = tokens.first() else {
        return Err(EMPTY_INPUT_ERROR.to_string());
    };
    let key = command.to_ascii_lowercase();
    let Some(spec) = COMMAND_SPECS
        .iter()
        .find(|spec| command_key_matches(spec, &key))
    else {
        return Err(format!("未知指令“{}”。输入 /help 查看全部指令", command));
    };
    let args = &tokens[1..];
    match spec.name {
        "time" => parse_time(args),
        "tp" => parse_tp(args),
        "fly" => parse_fly(args),
        "give" => parse_give(args),
        "setblock" => parse_setblock(args),
        "fill" => parse_fill(args),
        "seed" => parse_seed_command(args),
        "spawn" => parse_spawn(args),
        "help" => parse_help(args),
        "settings" => parse_settings_command(args),
        "view" => parse_view_command(args),
        "quality" => parse_quality_command(args),
        "volume" => parse_volume_command(args),
        "sound" => parse_sound_command(args),
        "pack" => parse_pack_command(args),
        "save" => parse_save_command(args),
        "worldinfo" => parse_worldinfo_command(args),
        _ => Err(format!("未知指令“{}”。输入 /help 查看全部指令", command)),
    }
}

pub fn matching_specs(input: &str) -> Vec<usize> {
    let normalized = normalize_input(input);
    let body = normalized.strip_prefix('/').unwrap_or(&normalized).trim();
    if body.is_empty() {
        return (0..COMMAND_SPECS.len()).collect();
    }
    let lower = body.to_ascii_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    if first.is_empty() {
        return (0..COMMAND_SPECS.len()).collect();
    }
    let prefix_matches: Vec<usize> = COMMAND_SPECS
        .iter()
        .enumerate()
        .filter(|(_, spec)| spec_matches_prefix(spec, first))
        .map(|(index, _)| index)
        .collect();
    if !prefix_matches.is_empty() {
        return prefix_matches;
    }
    COMMAND_SPECS
        .iter()
        .enumerate()
        .filter(|(_, spec)| {
            let summary = spec.summary.to_ascii_lowercase();
            spec_matches_contains(spec, first)
                || summary.contains(&lower)
                || summary.contains(first)
        })
        .map(|(index, _)| index)
        .collect()
}

fn tokenize(input: &str) -> Vec<String> {
    let normalized = normalize_input(input);
    let body = normalized.strip_prefix('/').unwrap_or(&normalized).trim();
    body.split_whitespace().map(str::to_string).collect()
}

fn command_key_matches(spec: &CommandSpec, key: &str) -> bool {
    spec.name == key || spec.aliases.contains(&key)
}

fn spec_matches_prefix(spec: &CommandSpec, query: &str) -> bool {
    spec.name.starts_with(query) || spec.aliases.iter().any(|alias| alias.starts_with(query))
}

fn spec_matches_contains(spec: &CommandSpec, query: &str) -> bool {
    spec.name.contains(query) || spec.aliases.iter().any(|alias| alias.contains(query))
}

fn time_keyword(token: &str) -> Option<f32> {
    match token.to_ascii_lowercase().as_str() {
        "day" | "白天" => Some(12.0),
        "morning" | "上午" => Some(9.0),
        "noon" | "正午" => Some(12.0),
        "afternoon" | "午后" => Some(15.0),
        "dawn" | "sunrise" | "清晨" | "日出" | "早晨" => Some(6.0),
        "dusk" | "sunset" | "黄昏" | "傍晚" | "日落" => Some(18.0),
        "night" | "夜晚" | "入夜" => Some(20.0),
        "midnight" | "午夜" | "深夜" => Some(0.0),
        _ => None,
    }
}

fn bounded_time_value(value: f32, token: &str, label: &str) -> Result<f32, String> {
    if !value.is_finite() || value.abs() > MAX_TIME_HOURS {
        return Err(format!(
            "{}数值超出范围（-1000000 到 1000000 小时）：“{}”",
            label, token
        ));
    }
    Ok(value)
}

fn parse_hour(token: &str) -> Result<f32, String> {
    if let Some(hour) = time_keyword(token) {
        return Ok(hour);
    }
    let value = token.parse::<f32>().map_err(|_| {
        format!(
            "无法识别的时间“{}”。{}（可用 day/noon/sunset/midnight、白天/正午/黄昏/午夜 等关键词）",
            token, TIME_USAGE
        )
    })?;
    bounded_time_value(value, token, "时间")
}

fn parse_time_delta(token: &str) -> Result<f32, String> {
    let value = token.parse::<f32>().map_err(|_| {
        format!(
            "时间增量必须是数字：“{}”。用法：/time add <小时数>，例如 /time add 0.5 或 /time add -2",
            token
        )
    })?;
    bounded_time_value(value, token, "时间增量")
}

fn parse_time(args: &[String]) -> Result<CommandAction, String> {
    let Some(first) = args.first() else {
        return Err(TIME_USAGE.to_string());
    };
    match first.to_ascii_lowercase().as_str() {
        "set" => {
            if args.len() != 2 {
                return Err(format!("time set 需要且只需要一个时间参数。{}", TIME_USAGE));
            }
            Ok(CommandAction::TimeSet(parse_hour(&args[1])?))
        }
        "add" => {
            if args.len() != 2 {
                return Err(
                    "用法：/time add <小时数>，例如 /time add 0.5 或 /time add -2".to_string(),
                );
            }
            Ok(CommandAction::TimeAdd(parse_time_delta(&args[1])?))
        }
        "freeze" | "pause" | "stop" | "冻结" => {
            if args.len() != 1 {
                return Err("用法：/time freeze（冻结时间）".to_string());
            }
            Ok(CommandAction::TimeFreeze(true))
        }
        "resume" | "unfreeze" | "run" | "恢复" => {
            if args.len() != 1 {
                return Err("用法：/time resume（恢复时间流逝）".to_string());
            }
            Ok(CommandAction::TimeFreeze(false))
        }
        _ => {
            if args.len() != 1 {
                return Err(format!("无法识别的时间参数“{}”。{}", first, TIME_USAGE));
            }
            Ok(CommandAction::TimeSet(parse_hour(first)?))
        }
    }
}

fn parse_tp(args: &[String]) -> Result<CommandAction, String> {
    if args.len() == 1 {
        let key = args[0].to_ascii_lowercase();
        if matches!(key.as_str(), "spawn" | "出生点" | "home") {
            return Ok(CommandAction::TeleportSpawn);
        }
        return Err(format!("无法识别的传送目标“{}”。{}", args[0], TP_USAGE));
    }
    if args.len() != 3 {
        return Err(TP_USAGE.to_string());
    }
    let mut coordinates = [0.0f32; 3];
    for (index, token) in args.iter().enumerate() {
        let value = token
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| {
                format!(
                    "坐标必须是有限数字（第 {} 个参数“{}”无效）。{}",
                    index + 1,
                    token,
                    TP_USAGE
                )
            })?;
        coordinates[index] = value;
    }
    let [x, y, z] = coordinates;
    let xz_min = 2.0f32;
    let xz_max = WORLD_X as f32 - 2.5;
    let y_min = 1.0f32;
    let y_max = WORLD_Y as f32 - 3.0;
    if x < xz_min || x > xz_max || z < xz_min || z > xz_max || y < y_min || y > y_max {
        return Err(format!(
            "坐标超出范围：X/Z 2–{xz_max}，Y 1–{y_max}（用法：/tp <x> <y> <z>）"
        ));
    }
    Ok(CommandAction::Teleport { x, y, z })
}

fn parse_fly(args: &[String]) -> Result<CommandAction, String> {
    match args.len() {
        0 => Ok(CommandAction::SetFlying(None)),
        1 => match args[0].to_ascii_lowercase().as_str() {
            "on" | "true" | "1" | "enable" | "开启" | "打开" | "开" => {
                Ok(CommandAction::SetFlying(Some(true)))
            }
            "off" | "false" | "0" | "disable" | "关闭" | "关" => {
                Ok(CommandAction::SetFlying(Some(false)))
            }
            _ => Err(format!("无法识别的飞行参数“{}”。{}", args[0], FLY_USAGE)),
        },
        _ => Err(FLY_USAGE.to_string()),
    }
}

fn parse_give(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 1 {
        return Err(GIVE_USAGE.to_string());
    }
    match parse_block_hotbar(&args[0]) {
        Some(block) => Ok(CommandAction::GiveBlock(block)),
        None => Err(format!(
            "“{}”不是可放入材料栏的方块。{}",
            args[0], GIVE_USAGE
        )),
    }
}

fn parse_grid_coord(token: &str, axis: char, usage: &str) -> Result<i32, String> {
    let axis_label = axis.to_ascii_uppercase();
    let max = match axis {
        'x' => WORLD_X as i64 - 1,
        'y' => WORLD_Y as i64 - 1,
        _ => WORLD_Z as i64 - 1,
    };
    let out_of_range = || {
        format!(
            "坐标超出范围：X 0–{}，Y 0–{}，Z 0–{}（{}={} 无效）。{}",
            WORLD_X as i64 - 1,
            WORLD_Y as i64 - 1,
            WORLD_Z as i64 - 1,
            axis_label,
            token,
            usage
        )
    };
    let value = match token.parse::<i64>() {
        Ok(value) => value,
        Err(_) if looks_like_integer(token) => return Err(out_of_range()),
        Err(_) => {
            return Err(format!(
                "坐标必须是整数（{} 轴“{}”无效）。{}",
                axis_label, token, usage
            ))
        }
    };
    if !(0..=max).contains(&value) {
        return Err(out_of_range());
    }
    Ok(value as i32)
}

fn looks_like_integer(token: &str) -> bool {
    let digits = token
        .strip_prefix('+')
        .or_else(|| token.strip_prefix('-'))
        .unwrap_or(token);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn parse_block_token(token: &str, usage: &str) -> Result<u8, String> {
    parse_block_any(token).ok_or_else(|| {
        format!(
            "未找到方块“{}”。{}（支持中英文名称或 0–{} 的方块 ID，例如 air、stone、水）",
            token,
            usage,
            BLOCK_COUNT as usize - 1
        )
    })
}

fn parse_setblock(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 4 {
        return Err(SETBLOCK_USAGE.to_string());
    }
    let x = parse_grid_coord(&args[0], 'x', SETBLOCK_USAGE)?;
    let y = parse_grid_coord(&args[1], 'y', SETBLOCK_USAGE)?;
    let z = parse_grid_coord(&args[2], 'z', SETBLOCK_USAGE)?;
    let block = parse_block_token(&args[3], SETBLOCK_USAGE)?;
    Ok(CommandAction::SetBlock { x, y, z, block })
}

fn parse_fill(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 7 {
        return Err(FILL_USAGE.to_string());
    }
    let x1 = parse_grid_coord(&args[0], 'x', FILL_USAGE)?;
    let y1 = parse_grid_coord(&args[1], 'y', FILL_USAGE)?;
    let z1 = parse_grid_coord(&args[2], 'z', FILL_USAGE)?;
    let x2 = parse_grid_coord(&args[3], 'x', FILL_USAGE)?;
    let y2 = parse_grid_coord(&args[4], 'y', FILL_USAGE)?;
    let z2 = parse_grid_coord(&args[5], 'z', FILL_USAGE)?;
    let block = parse_block_token(&args[6], FILL_USAGE)?;
    let dx = (x1 as i64 - x2 as i64).abs() + 1;
    let dy = (y1 as i64 - y2 as i64).abs() + 1;
    let dz = (z1 as i64 - z2 as i64).abs() + 1;
    let volume = dx.saturating_mul(dy).saturating_mul(dz);
    if volume > MAX_FILL_VOLUME {
        return Err("填充区域过大（最多 4096 格）".to_string());
    }
    Ok(CommandAction::Fill {
        x1,
        y1,
        z1,
        x2,
        y2,
        z2,
        block,
    })
}

fn parse_seed_command(args: &[String]) -> Result<CommandAction, String> {
    match args.len() {
        0 => Ok(CommandAction::ShowSeed),
        1 => Ok(CommandAction::NewWorld(parse_seed_argument(&args[0]))),
        _ => Err(format!("{}（参数中不能包含空格）", SEED_USAGE)),
    }
}

fn parse_spawn(args: &[String]) -> Result<CommandAction, String> {
    if args.is_empty() {
        Ok(CommandAction::TeleportSpawn)
    } else {
        Err(SPAWN_USAGE.to_string())
    }
}

fn parse_help(args: &[String]) -> Result<CommandAction, String> {
    if args.is_empty() {
        Ok(CommandAction::Help)
    } else {
        Err(HELP_USAGE.to_string())
    }
}

fn parse_view_distance(token: &str) -> Result<f32, String> {
    let value = token
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("视距必须是数字：“{token}”。{VIEW_USAGE}"))?;
    if !(48.0..=160.0).contains(&value) {
        return Err(format!("视距超出范围（48–160 格）：“{token}”"));
    }
    Ok(value.round())
}

fn parse_quality_value(token: &str) -> Result<RenderQuality, String> {
    match token.trim().to_ascii_lowercase().as_str() {
        "low" | "lo" | "fast" | "performance" | "流畅" | "性能" | "低" | "低画质" => {
            Ok(RenderQuality::Low)
        }
        "medium" | "med" | "balanced" | "standard" | "均衡" | "标准" | "中" | "中画质" => {
            Ok(RenderQuality::Medium)
        }
        "high" | "hi" | "hq" | "quality" | "精细" | "高" | "高画质" => {
            Ok(RenderQuality::High)
        }
        _ => Err(format!("无法识别的画质“{token}”。{QUALITY_USAGE}")),
    }
}

fn parse_volume_value(token: &str) -> Result<u8, String> {
    let cleaned = token.trim().trim_end_matches('%');
    let value = cleaned
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("音量必须是数字：“{token}”。{VOLUME_USAGE}"))?;
    if !(0.0..=100.0).contains(&value) {
        return Err(format!("音量超出范围（0–100%）：“{token}”"));
    }
    Ok(value.round() as u8)
}

fn parse_sound_value(token: &str) -> Result<bool, String> {
    match token.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "enable" | "开启" | "打开" | "开" => Ok(true),
        "off" | "false" | "0" | "disable" | "关闭" | "关" => Ok(false),
        _ => Err(format!("无法识别的声音参数“{token}”。{SOUND_USAGE}")),
    }
}

fn parse_pack_value(token: &str) -> Result<String, String> {
    let value = token.trim();
    let lower = value.to_ascii_lowercase();
    if matches!(lower.as_str(), "auto" | "default" | "自动" | "默认") {
        return Ok("auto".to_string());
    }
    if matches!(
        lower.as_str(),
        "none" | "off" | "builtin" | "内置" | "关闭" | "不使用"
    ) {
        return Ok("none".to_string());
    }
    if value.is_empty()
        || value.len() > 80
        || value == "."
        || value == ".."
        || value.contains(['/', '\\'])
        || value.chars().any(|ch| ch.is_control())
    {
        return Err(format!("材质包名称无效：“{token}”。{PACK_USAGE}"));
    }
    Ok(value.to_string())
}

fn parse_view_command(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 1 {
        return Err(VIEW_USAGE.to_string());
    }
    Ok(CommandAction::SetViewDistance(parse_view_distance(
        &args[0],
    )?))
}

fn parse_quality_command(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 1 {
        return Err(QUALITY_USAGE.to_string());
    }
    Ok(CommandAction::SetRenderQuality(parse_quality_value(
        &args[0],
    )?))
}

fn parse_volume_command(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 1 {
        return Err(VOLUME_USAGE.to_string());
    }
    Ok(CommandAction::SetVolume(parse_volume_value(&args[0])?))
}

fn parse_sound_command(args: &[String]) -> Result<CommandAction, String> {
    match args.len() {
        0 => Ok(CommandAction::SetSound(None)),
        1 => Ok(CommandAction::SetSound(Some(parse_sound_value(&args[0])?))),
        _ => Err(SOUND_USAGE.to_string()),
    }
}

fn parse_pack_command(args: &[String]) -> Result<CommandAction, String> {
    if args.len() != 1 {
        return Err(PACK_USAGE.to_string());
    }
    Ok(CommandAction::SetTexturePack(parse_pack_value(&args[0])?))
}

fn parse_save_command(args: &[String]) -> Result<CommandAction, String> {
    if args.is_empty() {
        Ok(CommandAction::SaveNow)
    } else {
        Err(SAVE_USAGE.to_string())
    }
}

fn parse_worldinfo_command(args: &[String]) -> Result<CommandAction, String> {
    if args.is_empty() {
        Ok(CommandAction::WorldInfo)
    } else {
        Err(WORLDINFO_USAGE.to_string())
    }
}

fn parse_settings_command(args: &[String]) -> Result<CommandAction, String> {
    let Some(first) = args.first() else {
        return Ok(CommandAction::OpenSettings);
    };
    match first.to_ascii_lowercase().as_str() {
        "view" | "视距" => parse_view_command(&args[1..]),
        "quality" | "画质" | "精度" => parse_quality_command(&args[1..]),
        "volume" | "音量" => parse_volume_command(&args[1..]),
        "sound" | "声音" => {
            if args.len() != 2 {
                return Err(SOUND_USAGE.to_string());
            }
            Ok(CommandAction::SetSound(Some(parse_sound_value(&args[1])?)))
        }
        "pack" | "材质" | "材质包" => parse_pack_command(&args[1..]),
        "reset" | "default" | "重置" | "恢复默认" if args.len() == 1 => {
            Ok(CommandAction::ResetSettings)
        }
        _ => Err(SETTINGS_USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests;
