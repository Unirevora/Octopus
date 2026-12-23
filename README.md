<h1 align="center">OCTOPUS · 深野</h1>

<p align="center"><strong>在终端里实时渲染的类 Minecraft 体素沙盒</strong></p>

<p align="center">
  <code>Rust 2021</code> · <code>crossterm 0.29</code> · <code>24-bit Truecolor</code> · <code>无圆点 2×4 实心八分格</code> · <code>2048 × 128 × 2048</code> · <code>255 种方块 ID</code> · <code>38 种程序化音效</code> · <code>DDA Ray Tracing</code>
</p>

<p align="center">
  <img src="docs/screenshot-play.png" alt="OCTOPUS 游玩画面：无圆点八分格与方块材质" width="88%">
</p>

OCTOPUS 是一个纯终端体素沙盒：默认使用无圆点的实心八分格（2×4 方形子像素）和 24-bit Truecolor 输出，在终端里运行 DDA 光线追踪、水面折射与反射、软阴影、时间累积抗锯齿、程序化地形与 38 种合成音效。世界为 `2048 × 128 × 2048`，包含 13 种群系、河网湖泊、洞穴矿脉与 255 种方块 ID（含空气等技术方块，其中 252 种可选）。

完整版本记录见 [`CHANGELOG.md`](CHANGELOG.md)。

| 物品栏（按 E） | 指令面板（按 /） |
| :---: | :---: |
| <img src="docs/screenshot-inventory.png" alt="物品栏" width="100%"> | <img src="docs/screenshot-command.png" alt="指令面板" width="100%"> |
| MC 风格四类标签页（建筑/彩色/自然/功能）；含 16 色羊毛、染色玻璃、混凝土与陶瓦，9 列 × 5 行多行网格与立体图标 | 支持中文输入法、全角符号、粘贴、历史记录、17 条指令与鼠标点选补全 |

其余截图：`docs/screenshot-title.png`、`screenshot-settings.png`、`screenshot-sunset.png`、`screenshot-night.png`、`screenshot-help.png`、`screenshot-pause.png`、`screenshot-confirm.png`、`screenshot-braille.png`、`screenshot-dawn.png`。单次验证截图的生成方法见 [构建说明](docs/BUILD.md#重现截图和性能记录)。

## 主要特性

- **终端光追渲染**：DDA 主光线、移动边缘补光、静止 8 帧时间累积、自适应抗锯齿、软阴影与体积光束、水面折射/反射与水下全反射、动态焦散、远景 mip 与高度雾；八分格按 OKLab 色差聚类并做跨字符残差扩散。详见 [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md)。
- **世界生成**：双尺度域扭曲、大陆/海岸、气候与雨影、水力侵蚀、填洼汇流河网与山间湖、山系与雪线、洞穴矿脉、五种树系与花草植被；地形、侵蚀、河网、体素阶段并行生成。存档 v4（RLE 压缩 + FNV 校验 + 原子替换）。
- **操作与界面**：Windows 指针锁定与 GUI 自动释放、按住鼠标连续采掘/放置、双击 Space 切换飞行；标题/暂停/帮助/设置/确认/物品栏/指令面板统一墨蓝面板；中文输入法兼容、全角归一化、粘贴与历史记录。
- **17 条中文/英文指令**：时间、传送、飞行、给予、设块、填充、种子、出生点、设置、视距、画质、音量、声音、材质包、保存、世界信息。完整列表见 [`docs/COMMANDS.md`](docs/COMMANDS.md)。
- **后台增量保存**：首次保存后，自动保存只向后台上送编辑增量；RLE 编解码、写盘与 `sync_all` 全部在 `octopus-save` 线程完成，主循环不再被 512 MiB 扫描卡住。退出、切换世界等转换会等待落盘成功；失败保留原档并支持 F5 重试 / F10 显式放弃。
- **模态界面背景缓存**：暂停、物品栏、指令、设置、帮助与新世界确认界面复用缓存场景，仅按 4 Hz 刷新背景并降到 10 FPS 上限，输入与界面覆盖层仍即时响应。
- **本地材质包**：从 `%APPDATA%\octopus\texturepacks\`、`--texture-pack` 或设置读取解压后的 PNG；现代/旧版/扁平目录均可，支持透明、缩放、动画首帧与逐面回退，官方近灰度草叶自动染色。
- **Windows 单文件 exe**：内嵌 `Cascadia Mono NF`（Regular/Bold），无参数双击时安装字体、更新专用 Windows Terminal 配置并最大化启动；配置写入支持 JSONC 注释/尾逗号保留、原子替换与版本化备份，可用 `--no-terminal-setup` 或 `--restore-terminal` 跳过/恢复。

## 快速开始

### Windows（单文件 exe，推荐）

在仓库根目录构建 Windows 快照包（需要 Python 3.10+；打包不需要 Pillow）：

```powershell
python tools/artifacts.py package
```

双击脚本打印目录下的 `OCTOPUS.exe`。也可用 `cargo build --release --locked`，直接运行常规构建 `target\cargo\release\octopus.exe`。

`OCTOPUS.exe` 可复制到任意目录单独运行。无参数双击会检查并安装内嵌字体、更新 `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts`、维护 OCTOPUS 专用 Windows Terminal 配置（仅影响 OCTOPUS profile，不会改默认字体），再以 `wt.exe -w -1 --maximized new-tab --profile OCTOPUS` 启动。已有终端中带参数运行会直接在当前终端执行，不触发自动启动器。

开发构建、临时截图与快照包分开放置；完整命令见 [构建与打包说明](docs/BUILD.md)。

### 手动运行

```powershell
cargo run --release -- --play
cargo run --release -- --seed deepsea --fresh
cargo run --release -- --time 18.2 --play
cargo run --release -- --no-save --play
cargo run --release -- --glyphs braille --play
```

Linux / macOS：`cargo run --release`（音效与指针锁定仅 Windows 启用，其余功能静默回退）。

环境要求：Rust 与 Cargo、支持 24-bit Truecolor 的交互式终端、窗口至少 `80 × 24`（推荐 `120 × 36` 以上）。把 ANSI 帧转 PNG 需要 Python 3.10+ 与 Pillow。

## 操作速查

| 操作 | 按键 / 鼠标 |
| --- | --- |
| 移动 / 疾跑或飞行下降 | `W A S D` / `Shift` |
| 转动视角 | 移动鼠标 / 方向键 |
| 跳跃、上浮、上升 | `Space` |
| 切换飞行 | 双击 `Space` |
| 采掘 / 放置 | 按住鼠标左键采掘 / 右键放置，松开即停 |
| 选择当前页方块 | `1`–`9`；游玩时滚轮切槽位 |
| 切换材料栏页 / 物品栏标签页 | `Tab` / `Shift+Tab`（物品栏也可点击标签） |
| 物品栏选格 / 翻行 | 方向键或 `WASD` 移动网格光标；`1`–`9` 选取当前行；`PgUp/PgDn` 翻行；滚轮在长分类中翻行、否则切换标签 |
| 打开物品栏 | `E` |
| 打开指令面板 | `/`（全角 `／`、`、` 也可） |
| 打开设置 | 标题/暂停菜单的“设置”，或 `/settings` |
| 操作指南 | `H` |
| 暂停菜单（含「返回标题」） | `Esc` |
| 时间快进 / 冻结或恢复 | `N` / `T` |
| 音效开关 | `F2` |
| 隐藏或显示 HUD | `F3` |
| 保存 / 干净退出 | `F5` / `Ctrl+C` |

标题页、暂停、帮助、新建确认、物品栏、指令面板均支持鼠标悬停与点击；帮助面板可点击底部关闭按钮或面板外区域返回。

## 命令行参数

| 参数 | 说明 |
| --- | --- |
| `--seed <SEED>` | 整数、`0x` 十六进制或任意文字种子；默认 `100` |
| `--fresh` | 忽略现有进度生成新世界 |
| `--save <PATH>` / `--no-save` | 指定存档路径 / 不读写存档 |
| `--time <HOUR>` | 启动时间 0–24（新世界默认 16.8） |
| `--play` / `--title` | 跳过标题页直接进入世界 / 从标题页启动（默认） |
| `--fps <N>` / `--threads <N>` | 帧率上限 15–120（默认 60）/ 光追线程数（默认自动，最多 32） |
| `--mute` | 静音启动（游戏内按 `F2` 可重新开启音效） |
| `--glyphs <MODE>` | `auto`（默认，恒为 `octant`）/ `octant` / `braille` / `quad` / `half` |
| `--texture-pack <DIR>` | 本地材质包目录或默认材质包目录下的包名；`none` 禁用 |
| `--no-terminal-setup` | 不自动配置或启动专用 Windows Terminal，直接在当前终端运行 |
| `--restore-terminal` | 从最新备份恢复 Windows Terminal `settings.json` 并移除 OCTOPUS 片段 |
| `--render-ansi <PATH>` | 导出一帧完整终端 ANSI 画面 |
| `--export <PATH>` | 导出一帧世界 PPM 像素图 |
| `--view <VIEW>` | `title` / `play` / `inventory` / `command` / `settings` / `pause` / `help` / `confirm` / `title_help` |
| `--cols <N>` `--rows <N>` `--anim <SEC>` | 无界面快照尺寸与动画时间 |
| `--benchmark [N]` | 无界面整帧基准（光追 + 八分格 + HUD + ANSI，不含终端输出） |
| `-h --help` / `-V --version` | 帮助 / 版本 |

## 存档、设置与终端配置

- 默认存档目录：`%APPDATA%\octopus\saves\`；默认槽 `world.octo`，显式 `--seed S` 使用 `world-<S>.octo`。
- 当前存档格式为 v4（2048×128×2048）；启动时不会扫描或删除旧档。选中的旧版或尺寸不兼容的存档无法载入时，程序会提示并生成新世界，首次写入前先备份原文件。
- **回退到 1.1.2 前请备份存档。** 新版仍读旧版 v4 存档，但旧版不识别新增方块，且即使未放置新方块，若新版存档记录的是第 13 页或以后的快捷栏，1.1.2 也会拒绝读取。
- 保存使用同目录临时文件写入、`sync_all` 后原子替换目标；新建世界覆盖旧档或 `/seed` 切换前备份为 `.backup.octo`。游玩时每 60 秒自动保存，即使没有编辑方块也会记录位置、时间和快捷栏。失败不会打断游戏并会提示；退出保存失败时留在暂停菜单，可按 `F5` 重试或按 `F10` 放弃未保存进度退出。
- 设置保存在 `%APPDATA%\octopus\settings.json`（视距 48–160、渲染精度低/中/高、声音、音量、材质包），面板与 `/settings` 修改后原子保存，损坏或缺失字段回退默认值。
- 字体与 Windows Terminal 配置由 exe 内置启动器维护；首次修改前保存 `settings.json.octopus-backup`，每次改动另存带时间戳的版本化备份。`--restore-terminal` 可恢复最近备份并删除 OCTOPUS 片段。
- `OCTOPUS_LIVE_STATS=<文件>` 可在退出时写出实时统计（帧率、终端编码/写入、存档耗时与模态缓存命中）；完整说明见 [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md)。

## 测试与质量

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
```

- 测试覆盖世界生成确定性、多种子地形/河网/群系、存档 v4 往返与损坏拒绝、后台增量保存服务（全量/增量/错误基准/失败写盘保留基准）、渲染 DDA/AO/网格/并行残差逐位一致、材质包映射与回退、17 条指令、30 页材料栏、设置面板、JSONC 终端配置合并/备份/恢复、中文输入法与界面布局。
- GitHub Actions 在 Windows 执行格式、Clippy（`-D warnings`）、Release 全量测试及 ZIP 打包检查，在 Linux 执行编译/Clippy 检查。
- 渲染与终端细节见 [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md)，模块结构与线程/存档设计见 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)。
