# 架构与工程说明

## 模块划分

项目是单一 Rust 二进制 crate（`src/main.rs` 为入口），按职责拆分为模块与子目录：

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` / `src/main/` | CLI、终端生命周期、游戏主循环和高精度定时器。`headless.rs` 处理导出与基准，`output.rs` 管理画布交换和写出线程 |
| `src/app.rs` / `src/app/` | 状态机和输入分派。`inventory.rs` 管理目录、检索、取放和九格，`console.rs` 管理指令编辑、历史与执行，`save.rs` 管理存档调度，`scene.rs` 负责渲染和覆盖层 |
| `src/save_service.rs` | 后台增量存档线程：全量/增量任务协议、基准 RLE 载荷持有、失败保留基准与原子落盘 |
| `src/world/` | `generation/land.rs` 生成分水岭和山麓，`watershed.rs` 切出河湖，`sediment.rs`、`karst.rs`、`outcrops.rs` 和 `woodland.rs` 填充地层、洞穴、地貌与植被。`weather.rs` 计算雨影和温湿度，`spawn.rs` 选择出生点 |
| `src/render/` | `mod.rs`（公开 API/Camera/GlyphMode）、`color.rs`（色调映射/编码）、`sky.rs`、`grids.rs`（派生网格/AO 缓存）、`lighting.rs`（软阴影/光束/DDA）、`ray.rs`（水面/植物/主光线）、`pipeline.rs`（tile 并行渲染/抗锯齿/时间累积）、`overlay.rs`（选框/粒子/准星/PPM）、`tests.rs` |
| `src/screens.rs` / `src/overlays.rs` / `src/ui.rs` | 标题/暂停/帮助/HUD/确认与物品栏/设置/指令面板；`Canvas`、宽字符不变量、`FrameEncoder` 差分编码与画质辅助 |
| `src/commands.rs` | 17 条指令的元数据、补全、解析与校验 |
| `src/settings.rs` | 设置模型、默认值归一化、原子读写 `%APPDATA%\octopus\settings.json` |
| `src/texture/` / `src/texture_pack.rs` | `texture/mod.rs`（公开 API/采样/图标/材质包覆盖）、`base.rs` / `variants.rs` / `plants.rs` / `decor.rs`（程序化 16×16 纹理图案）、`tests.rs`；`texture_pack.rs` 负责本地 PNG 材质包加载/映射/染色/回退 |
| `src/audio.rs` | 38 种程序化音效合成与 Windows `waveOut` 混音线程（非 Windows 静默） |
| `src/geometry.rs` 和 `src/player/` | 以 1/16 格定义部件。`collision.rs` 按轴扫掠玩家包围盒并校验半阶净空，`edits.rs` 在编辑预览上处理邻接、门联动和碰撞，预检通过后统一写入 |
| `src/block.rs` 和 `src/block/` | `expansion.rs` 定义整块扩展材料，`shapes.rs` 列出楼梯、台阶、门窗等形状及其基础材料。目录和快捷栏使用低 10 位规范 ID，放置状态存入高 6 位 |
| `src/parallel.rs` | 常驻 `WorkerPool`：原子代际发布任务、自旋/泊车混合、主线程参与与 panic 传播 |
| `src/pointer.rs` / `src/ime.rs` | Windows 指针锁定输入层、中英文键盘布局与输入法模式切换（切出窗口/退出自动恢复） |
| `src/launcher.rs` | 内嵌字体安装、Windows Terminal 配置 JSONC 最小化修改、原子写入、版本化备份与恢复 |
| `src/art.rs` | 标题 ASCII/像素标识与装饰绘制 |

测试与被测模块同目录（如 `src/world/tests.rs`、`src/render/tests.rs`、`src/ui/tests.rs`、`src/app/tests.rs`、`src/main/tests.rs`），通过 `#[cfg(test)] mod tests;` 引入；较大的测试模块已从生产源码外移，便于浏览。

## 主循环与线程模型

`run_live` 启动后：

1. 主线程初始化终端（raw mode、alternate screen、鼠标、bracketed paste、UTF-8 代码页）、音频、指针捕获与 `App`。
2. `octopus-terminal` 线程独占终端写入与 `FrameEncoder` 差分状态；主线程交换已完成画布和可复用缓冲区，后到的帧覆盖未编码的旧帧（`overwritten` 计数），主线程无需等待整帧写入。
3. 主线程用 `WaitTimer`（Windows 为高精度可等待定时器，同时等输入句柄）等待输入或帧截止；输入仅消费 crossterm 已确认解析的事件，单独修饰键不会唤醒阻塞 `read()`。
4. `App::update(dt)` 处理物理、交互、提示计时、输入法/指针模式同步，并 `poll_save()` 收割后台存档结果；随后 `render_to_canvas` 生成 Canvas 并提交写入线程。
5. 下一步帧截止由 `advance_frame_deadline` 推进：错过 deadline 立即开始下一帧，不额外空等；模态界面的 `preferred_frame_duration` 将循环上限降到 100 ms，输入到达时仍立即渲染。

其他后台线程：`WorkerPool`（光追、八分格与网格重建）、`octopus-save`（存档编解码与落盘）、音频混音线程。`TerminalGuard` 的 `Drop` 负责恢复终端、指针、输入法、音频与代码页，panic 展开时同样生效。

## 后台增量保存

`SaveService` 与 `App` 的协作方式：

- 完整快照共享 512 MiB 基础地图，另存扩展页和气候信息。0–254 直接存入一字节，255 为内存标记，按需分配的页记录实际 16 位 ID。每页覆盖 256 格，最后一个扩展方块被替换后释放该页。
- `App` 记录上次成功落盘的 `saved_revision`；若 `world.edits_since(saved_revision)` 可用则提交 Delta，否则（首次保存、切换世界后、编辑日志超过 65,536 条被清空时）提交 Full。
- v5 分段保存 8,192 组连续的 65,536 格。每段先写长度，再写较短的 RLE 或原始字节，最后按标记出现顺序写扩展 ID。河谷掩码和雨影场独立保留，玩家建造水池不改变原有河网。玩家状态包含九个可空的方块 ID 和当前槽号。
- 工作线程校验种子和基准版本，将编辑按分段稳定排序，仅读取并重新编码触及的段。未变更段和气候信息通过 `Arc` 复用。每次仍需校验、写出完整文件并原子替换。写盘失败时丢弃候选段，保留旧基准。
- 同一时刻只允许一个保存任务在途；期间的新请求按 Auto/Explicit 合并为一次后续保存。游玩时每 60 秒触发一次自动保存。写盘失败会提示并保留上次成功的基准，排队的手动保存也会显示失败。线程断开后，下次保存将重建线程并提交完整快照。
- `save_current`（返回标题、`/seed` 切换、新建世界、退出、测试）等待在途任务结束，将队列中的请求合并到最新快照并等待写盘结果，保留原有失败阻止退出/切换的行为；等待发生在 worker 编码/写盘时，首次保存或日志溢出时采用写时复制，只有后台压缩期间修改地图才会复制基础数组。
- `SaveService` 的 `Drop` 关闭任务通道并 `join`，退出时未完成的任务会先落盘完成。

## 非整块的渲染与拾取

主光线与准星先用 DDA 遍历格子，遇到非整块再与格内的包围盒求交。穿过空白部位时继续遍历。栅栏、墙、玻璃板和楼梯角根据四邻计算，不把连接状态写回存档。铁栏杆的镂空接受纹理透明度测试。选框从所有部件的并集提取轮廓，避免把楼梯接缝画成边。

完整构建光照网格时，先按字节标记扫描，再按扩展页纠正非整块。玻璃板透光，其余非整块使用独立光照分类，在阴影射线上执行实际几何求交。单格编辑用相同路径更新，以便重载前后结果一致。

## 模态场景缓存

非标题、非游玩的模态状态（暂停、帮助[非标题入口]、设置[非标题入口]、确认新世界、物品栏、指令）共享同一相机与冻结时间。`render_to_canvas` 用 `SceneCacheKey`（像素尺寸、宽高比、相机位置/朝向、小时、`world.render_key()`、视距与画质）匹配缓存：

- 缓存保存已转换为终端字符的背景。命中且距上次渲染不足 0.25 秒时，恢复背景并绘制当前覆盖层，省去光追和字形聚类。
- 超过 0.25 秒或 key 变化时重渲染并刷新缓存；`modal_cache_hits` 计入 `OCTOPUS_LIVE_STATS`。
- 标题与游玩态不使用该缓存，保持完整帧率与动画。

## Unsafe 与平台边界

- `unsafe` 主要出现在性能热路径（渲染指针/tile 并行、WorkerPool 任务调用）、Win32 FFI（终端写入/等待定时器/音频 `waveOut`/指针锁定/IME/注册表/字体）与少量 UTF-8/数组索引优化中。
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
- `cargo test --release --locked` 验证串行与并行地形、v4 迁移、v5 分段和增量、失败写盘、光照 DDA、界面、材质包与指令。音频设备、字体注册表和两项手动计时默认忽略。
- `.github/workflows/ci.yml`：Windows 运行格式、Clippy 与 release 测试；Linux 运行编译与 Clippy 检查。
- Cargo 构建、临时 QA 产物和分发包分区存放于 `target/`。目录约定及复测、打包方法见 [构建与打包](BUILD.md)。
