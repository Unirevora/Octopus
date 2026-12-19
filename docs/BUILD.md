# 构建、截图与打包

## 文件放在哪里

| 位置 | 用途 | 进 Git？ |
| --- | --- | --- |
| `src/`、`assets/` | Rust 源码、嵌入字体和许可；可从这里重新构建 | 是 |
| `docs/`、`tools/`、`.github/` | 维护文档、正式展示截图、生成工具和 CI | 是 |
| `target/debug/`、`target/release/` | Cargo 调试/优化构建与各自缓存。若显式选择目标平台，额外有一层目标三元组 | 否 |
| `target/qa/` | 测试截图、原始 ANSI、像素图和性能数据。每次验证单独命名；需要比较两份源码时把副本放在 `target/qa/worktrees/` 下，不覆盖常规构建 | 否 |
| `target/package/` | 供本地试玩或分发的 Windows 快照；不同二进制互不覆盖 | 否 |

`dist/` 与 `legacy/` 不参与构建，也不再是常驻目录。旧版本程序与旧源码快照如需保留，应在项目之外可恢复地归档。历史文件的版本对应关系在 [更新日志](../CHANGELOG.md#历史文件对照)。存档、用户设置、材质包与终端配置见 [README](../README.md#存档设置与终端配置)，不属于以上构建缓存。

## 日常开发

在仓库根目录使用已锁定的依赖版本：

```powershell
cargo build --locked
cargo build --release --locked
cargo run --release --locked -- --no-save --texture-pack none --play
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
python -m unittest discover -s tools -p test_artifacts.py
```

Windows 原生默认启动文件是 `target\release\octopus.exe`。Linux/macOS 用 `target/release/octopus`。若改过 Cargo 的目标平台，以 Cargo 报告的实际文件为准。

## 重现截图和性能记录

截图工具需要 Python 3.10+ 与 Pillow。它固定使用 Cargo 的 Release 构建，默认种子 100、160×45 格，并禁用读写存档与个人材质包。尺寸可用 `--cols`（80–500 列）和 `--rows`（24–180 行）调整，可重复指定 `--scene` 选择视图。

```powershell
python tools/artifacts.py capture --run first-smoke --scene play --scene inventory --scene command
python tools/artifacts.py capture --run lighting --scene dawn --scene sunset --scene night
```

PNG 和原始 ANSI 成对放在 `target/qa/screenshots/capture-<run>/`。重跑请换 `--run` 名，避免覆盖之前的对照；选定展示图时再有意复制到 `docs/`。转换使用随项目附带的等宽字体；系统 CJK 字体不同可能改变文字像素。纯场景 PPM 导出和基准同样放在 QA 子目录，不混进普通构建或打包文件：

```powershell
.\target\release\octopus.exe --no-save --texture-pack none --seed 100 --time 12 --export target/qa/pixels/noon.ppm
New-Item -ItemType Directory -Force target/qa/benchmarks | Out-Null
.\target\release\octopus.exe --benchmark 240 --no-save --texture-pack none --cols 160 --rows 45 --threads 12 --glyphs octant --seed 100 --time 12 |
    Tee-Object -FilePath target/qa/benchmarks/seed100-noon.txt
```

同一组性能对照应保留使用的源码版本、工作线程数、时间、种子、画质与尺寸。原始流程和性能口径另见 [渲染性能](PERFORMANCE.md)。

## 打包与发布

```powershell
python tools/artifacts.py package
```

在 Windows 上构建并打印最终路径 `target/package/octopus-<版本>-snapshot-windows-<架构>-<校验和前缀>/`，其中有可直接运行的 `OCTOPUS.exe`，以及只含 EXE、字体声明与许可的 ZIP 和 SHA-256 校验文件。架构从实际二进制读取。同一 ZIP 已存在且内容完整时重用；同名目录内容不完整或被改动时，脚本不覆盖。包名中的 `snapshot` 说明这是本地快照，即使与上一正式版本的版本号相同，也不是那个旧包。

正式发布需另行审核版本号、更新日志和兼容性，并明确选择要上传的 ZIP。仓库的脚本只创建文件，CI 只做构建和打包验证，不打 tag、不发 Release。
