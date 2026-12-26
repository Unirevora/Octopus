# 构建、截图与打包

## 文件放在哪里

| 位置 | 用途 | 进 Git？ |
| --- | --- | --- |
| `src/`、`assets/` | Rust 源码、嵌入字体和许可；可从这里重新构建 | 是 |
| `docs/`、`tools/`、`.github/` | 维护文档、正式展示截图、生成工具和 CI | 是 |
| `target/cargo/debug/`、`target/cargo/release/` | Cargo 调试/优化构建与各自缓存。若显式选择目标平台，额外有一层目标三元组 | 否 |
| `target/artifacts/qa/` | 测试截图、原始 ANSI、像素图、性能数据和地形对照。每次验证单独命名，不覆盖常规构建 | 否 |
| `target/artifacts/packages/` | 供本地试玩或分发的 Windows 快照；不同二进制互不覆盖 | 否 |
| `target/private/` | 仅本机材质构建和私有嵌入资源，禁止打包或分享 | 否 |
| `target/cargo/legacy/`、`target/artifacts/qa/legacy-runs/` | 本次整理前已存在的缓存和实验快照，仅供追溯 | 否 |
| `archive/releases/`、`archive/source/` | 手工保存的旧版程序和源码快照，不参与构建 | 是目录约定，内容否 |

所有自动生成内容都留在 `target/`，不再把包和缓存混放在根目录。`dist/` 与 `legacy/` 是停用的旧路径。旧版本程序与旧源码快照统一按 [历史归档约定](../archive/README.md) 放在 `archive/releases/` 或 `archive/source/`，不参与构建。存档、用户设置、材质包与终端配置见 [README](../README.md#存档设置与终端配置)，不属于以上构建缓存。

本次整理已把本机原有的 `target/package/` 和 `target/qa/` 内容原样迁移到对应的新目录，并把旧的 `target/debug/`、`target/release/` 收拢到 `target/cargo/legacy/`，带日期的实验缓存收拢到 `target/artifacts/qa/legacy-runs/`。这些内容只供追溯，新的构建不会继续写入旧路径。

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

Windows 原生默认启动文件是 `target\cargo\release\octopus.exe`。Linux/macOS 用 `target/cargo/release/octopus`。若改过 Cargo 的目标平台，以 Cargo 报告的实际文件为准。

## 重现截图和性能记录

截图工具需要 Python 3.10+ 与 Pillow。它固定使用 Cargo 的 Release 构建，默认种子 100、160×45 格，并禁用读写存档与个人材质包。尺寸可用 `--cols`（80–500 列）和 `--rows`（24–180 行）调整，可重复指定 `--scene` 选择视图。

```powershell
python tools/artifacts.py capture --run first-smoke --scene play --scene inventory --scene command
python tools/artifacts.py capture --run building --scene stairs --scene fixtures
python tools/artifacts.py capture --run lighting --scene dawn --scene sunset --scene night
```

PNG 和原始 ANSI 成对放在 `target/artifacts/qa/screenshots/capture-<run>/`。重跑请换 `--run` 名，避免覆盖之前的对照；选定展示图时再有意复制到 `docs/`。转换使用随项目附带的等宽字体；系统 CJK 字体不同可能改变文字像素。纯场景 PPM 导出和基准同样放在 QA 子目录，不混进普通构建或打包文件：

```powershell
.\target\cargo\release\octopus.exe --no-save --texture-pack none --seed 100 --time 12 --export target/artifacts/qa/pixels/noon.ppm
New-Item -ItemType Directory -Force target/artifacts/qa/benchmarks | Out-Null
.\target\cargo\release\octopus.exe --benchmark 240 --no-save --texture-pack none --cols 160 --rows 45 --threads 12 --glyphs octant --seed 100 --time 12 |
    Tee-Object -FilePath target/artifacts/qa/benchmarks/seed100-noon.txt
```

同一组性能对照应保留使用的源码版本、工作线程数、时间、种子、画质与尺寸。原始流程和性能口径另见 [渲染性能](PERFORMANCE.md)。

## 打包与发布

```powershell
python tools/artifacts.py package
```

在 Windows 上构建并打印最终路径 `target/artifacts/packages/octopus-<版本>-snapshot-windows-<架构>-<校验和前缀>/`，其中有可直接运行的 `OCTOPUS.exe`，以及只含 EXE、字体声明与许可的 ZIP 和 SHA-256 校验文件。架构从实际二进制读取。同一 ZIP 已存在且内容完整时重用；同名目录内容不完整或被改动时，脚本不覆盖。包名中的 `snapshot` 说明这是本地快照，即使与上一正式版本的版本号相同，也不是那个旧包。

需要查看所有标准路径时运行 `python tools/artifacts.py paths`。这个命令只打印路径，不创建、移动或删除文件。

准备正式发布时先核对 Cargo 版本、更新日志和存档兼容性，再运行 `python tools/artifacts.py package --release`。产物目录仍按校验和区分，目录内的 `octopus-<版本>-windows-<架构>.zip` 与对应的 `.zip.sha256` 可直接作为 Release 附件，两者的文件名相互匹配。

两种打包方式都只创建本地文件。CI 验证构建和打包，不创建标签或发布 Release。私有材质构建和个人存档均不进入分发包。
