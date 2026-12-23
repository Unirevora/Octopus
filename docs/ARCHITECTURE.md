# 架构与工程说明

## 模块划分

项目是单一 Rust 二进制 crate（`src/main.rs` 为入口），按职责拆分为模块与子目录：

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | CLI 解析、终端初始化与恢复、实时主循环、无界面导出/基准、`TerminalOutput` 写入线程、Win32 高精度等待 |
| `src/app.rs` / `src/app/save.rs` / `src/app/scene.rs` | 应用状态机：模式切换、输入处理、指令执行；`save.rs` 负责自动保存调度与同步 flush，`scene.rs` 负责模态场景缓存与帧间隔策略；HUD/覆盖层绘制编排 |
| `src/save_service.rs` | 后台增量存档线程：全量/增量任务协议、基准 RLE 载荷持有、失败保留基准与原子落盘 |
| `src/world/` | `mod.rs`（常量与 World 核心/查询/编辑）、`generation.rs`（生成管线编排）、`terrain.rs`（地形/气候/山系）、`hydrology.rs`（侵蚀/冲积/雨影）、`rivers.rs`（填洼/汇流/河道/湖泊）、`column.rs`（列材质/矿脉/洞穴）、`flora.rs`（树木/地被放置）、`biome.rs`、`save.rs`（v4 存档编解码/校验/原子写/读档）、`tests.rs` |
| `src/render/` | `mod.rs`（公开 API/Camera/GlyphMode）、`color.rs`（色调映射/编码）、`sky.rs`、`grids.rs`（派生网格/AO 缓存）、`lighting.rs`（软阴影/光束/DDA）、`ray.rs`（水面/植物/主光线）、`pipeline.rs`（tile 并行渲染/抗锯齿/时间累积）、`overlay.rs`（选框/粒子/准星/PPM）、`tests.rs` |
| `src/screens.rs` / `src/overlays.rs` / `src/ui.rs` | 标题/暂停/帮助/HUD/确认与物品栏/设置/指令面板；`Canvas`、宽字符不变量、`FrameEncoder` 差分编码与画质辅助 |
| `src/commands.rs` | 17 条指令的元数据、补全、解析与校验 |
| `src/settings.rs` | 设置模型、默认值归一化、原子读写 `%APPDATA%\octopus\settings.json` |
| `src/texture/` / `src/texture_pack.rs` | `texture/mod.rs`（公开 API/采样/图标/材质包覆盖）、`base.rs` / `variants.rs` / `plants.rs` / `decor.rs`（程序化 16×16 纹理图案）、`tests.rs`；`texture_pack.rs` 负责本地 PNG 材质包加载/映射/染色/回退 |
| `src/audio.rs` | 38 种程序化音效合成与 Windows `waveOut` 混音线程（非 Windows 静默） |
| `src/player.rs` / `src/block.rs` / `src/math.rs` | 玩家物理与碰撞、方块定义（255 个 ID；扩展材料表见 `src/block/expansion.rs`）与材料栏（30 页、252 种可选材料，物品栏分四类标签）、向量/噪声/哈希/随机数 |
| `src/parallel.rs` | 常驻 `WorkerPool`：原子代际发布任务、自旋/泊车混合、主线程参与与 panic 传播 |
| `src/pointer.rs` / `src/ime.rs` | Windows 指针锁定输入层、中英文键盘布局与输入法模式切换（切出窗口/退出自动恢复） |
| `src/launcher.rs` | 内嵌字体安装、Windows Terminal 配置 JSONC 最小化修改、原子写入、版本化备份与恢复 |
| `src/art.rs` | 标题 ASCII/像素标识与装饰绘制 |

测试与被测模块同目录（如 `src/world/tests.rs`、`src/render/tests.rs`、`src/ui/tests.rs`、`src/app/tests.rs`、`src/main/tests.rs`），通过 `#[cfg(test)] mod tests;` 引入；较大的测试模块已从生产源码外移，便于浏览。

## 主循环与线程模型

`run_live` 启动后：

1. 主线程初始化终端（raw mode、alternate screen、鼠标、bracketed paste、UTF-8 代码页）、音频、指针捕获与 `App`。
2. `octopus-terminal` 线程独占终端写入与 `FrameEncoder` 差分状态；主线程通过 `Arc<(Mutex<OutputState>, Condvar)>` 提交 Canvas 快照，后到的帧覆盖未编码的旧帧（`overwritten` 计数），写入永远不阻塞主循环。
3. 主线程用 `WaitTimer`（Windows 为高精度可等待定时器，同时等输入句柄）等待输入或帧截止；输入仅消费 crossterm 已确认解析的事件，单独修饰键不会唤醒阻塞 `read()`。
4. `App::update(dt)` 处理物理、交互、提示计时、输入法/指针模式同步，并 `poll_save()` 收割后台存档结果；随后 `render_to_canvas` 生成 Canvas 并提交写入线程。
5. 下一步帧截止由 `advance_frame_deadline` 推进：错过 deadline 立即开始下一帧，不额外空等；模态界面的 `preferred_frame_duration` 将循环上限降到 100 ms，输入到达时仍立即渲染。

其他后台线程：`WorkerPool`（光追、八分格与网格重建）、`octopus-save`（存档编解码与落盘）、音频混音线程。`TerminalGuard` 的 `Drop` 负责恢复终端、指针、输入法、音频与代码页，panic 展开时同样生效。

## 后台增量保存

`SaveService` 与 `App` 的协作方式：

- 每个保存任务携带 `SaveJob { path, seed, revision, meta, data }`。`data` 为 `Full(Vec<u8>)`（完整 512 MiB 方块快照）或 `Delta { base_revision, overrides: Vec<(u32, u8)> }`（自上次成功保存以来的编辑列表）。
- `App` 记录上次成功落盘的 `saved_revision`；若 `world.edits_since(saved_revision)` 可用则提交 Delta，否则（首次保存、切换世界后、编辑日志超过 65,536 条被清空时）提交 Full。
- 工作线程持有上次成功保存的 `(revision, encoding, payload)`（压缩后约 27 MiB）。收到 Delta 后先校验 `base_revision`。若编辑列表为空且版本未变，直接复用编码载荷，否则解码并应用编辑后重新编码。两种路径都会写入新的玩家状态、时间与校验和，原子替换完整 v4 文件。
- 只有写盘成功后才更新线程内基准 `(revision, encoding, payload)`；任何失败（基准不匹配、写盘失败、panic 捕获）都不会推进基准或破坏旧文件，主线程也不会推进 `saved_revision`。
- 同一时刻只允许一个保存任务在途；期间的新请求按 Auto/Explicit 合并为一次后续保存。游玩时每 60 秒触发一次自动保存。写盘失败会提示并保留上次成功的基准，排队的手动保存也会显示失败。线程断开后，下次保存将重建线程并提交完整快照。
- `save_current`（返回标题、`/seed` 切换、新建世界、退出、测试）等待在途任务结束，将队列中的请求合并到最新快照并等待写盘结果，保留原有失败阻止退出/切换的行为；等待发生在 worker 编码/写盘时，主线程不做重活。
- `SaveService` 的 `Drop` 关闭任务通道并 `join`，退出时未完成的任务会先落盘完成。

## 模态场景缓存

非标题、非游玩的模态状态（暂停、帮助[非标题入口]、设置[非标题入口]、确认新世界、物品栏、指令）共享同一相机与冻结时间。`render_to_canvas` 用 `SceneCacheKey`（像素尺寸、宽高比、相机位置/朝向、小时、`world.render_key()`、视距与画质）匹配缓存：

- 命中且距上次渲染不足 0.25 秒时，直接复制缓存的场景像素，跳过整幅光线追踪（只更新覆盖层与差分编码）。
- 超过 0.25 秒或 key 变化时重渲染并刷新缓存；`modal_cache_hits` 计入 `OCTOPUS_LIVE_STATS`。
- 标题与游玩态不使用该缓存，保持完整帧率与动画。

## Unsafe 与平台边界

- `unsafe` 仅出现在性能热路径（渲染指针/tile 并行、WorkerPool 任务调用）、Win32 FFI（终端写入/等待定时器/音频 `waveOut`/指针锁定/IME/注册表/字体）与少量 UTF-8/数组索引优化中。
- 每个 `unsafe` 块/`unsafe fn` 带 `// SAFETY:` 不变量说明（指针范围、生命周期、线程分工与独占/共享约束）。
- Windows 专属逻辑用 `#[cfg(target_os = "windows")]` 隔离；非 Windows 平台保留无音频、无指针锁定的安全回退实现。
- 保持 `panic = "unwind"`：`TerminalGuard` 依赖 Drop 恢复终端，WorkerPool 依赖 `catch_unwind` 传播并收集工作线程 panic。

## 生成文件布局

仓库把自动生成内容按生命周期分开，避免把旧包、实验结果和当前构建互相覆盖：

| 路径 | 责任 | 入口 |
| --- | --- | --- |
| `target/cargo/` | Cargo 的标准缓存和可执行文件 | `cargo build`、`cargo run` |
| `target/artifacts/packages/` | 本地 Windows 快照包 | `python tools/artifacts.py package` |
| `target/artifacts/qa/` | 截图、基准和地形对照 | `python tools/artifacts.py capture`、`tools/terrain_qa.py` |
| `target/private/` | 本机材质构建，禁止进入分发包 | `tools/private_minecraft.py` |
| `target/cargo/legacy/`、`target/artifacts/qa/legacy-runs/` | 整理前已有的缓存和实验快照 | 只读追溯 |
| `archive/releases/`、`archive/source/` | 手工保存的历史版本 | 见 [`archive/README.md`](../archive/README.md) |

`dist/`、`legacy/`、`target/release/`、`target/qa/` 和 `target/package/` 是迁移前路径，不再作为新产物入口。已有内容不会被构建脚本自动删除。

## 测试、格式化与 CI

- `cargo fmt --check`：全仓库格式检查。
- `cargo clippy --all-targets -- -D warnings`：静态检查门禁，清理冗余条件、冗余转换、参数过多等历史警告。
- `cargo test --release`：237 项通过、3 项按设计忽略（音频设备、字体注册表与手动网格基准），覆盖世界生成、存档往返/损坏拒绝、后台增量保存、渲染逐位一致、指令、UI、JSONC 终端配置、材质包等；固定种子地形哈希与全纹理像素哈希用于防止重构回归。
- `.github/workflows/ci.yml`：Windows 运行格式、Clippy 与 release 测试；Linux 运行编译与 Clippy 检查。
- Cargo 构建、临时 QA 产物和分发包分区存放于 `target/`。目录约定及复测、打包方法见 [构建与打包](BUILD.md)。
