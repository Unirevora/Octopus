# 历史归档

这里是旧版文件的唯一项目内归档入口。它与构建缓存、QA 结果和当前分发包分开。

| 目录 | 内容 |
| --- | --- |
| `archive/releases/` | 旧版可执行文件、ZIP 和校验文件，按版本保存 |
| `archive/source/` | 旧版源码快照，按版本或提交保存 |

归档文件不参与构建，也不从这里发布。当前构建产物统一写入 `target/`，其中
`target/cargo/` 是 Cargo 缓存，`target/artifacts/packages/` 是本地分发包，
`target/artifacts/qa/` 是验证结果，`target/private/` 只存个人材质构建。

旧的 `dist/` 和 `legacy/` 路径已经停用。若外部仍保留这些目录中的文件，迁移时
按上表分别放入 `releases/` 或 `source/`，并保留原文件名和版本说明。

当前 checkout 没有发现可直接迁移的 `dist/` 或 `legacy/` 文件，两个归档目录先以空目录保留，作为后续历史文件的固定入口。
