# 指令手册

游玩时按 `/`（或全角 `／`、`、`）打开指令面板。输入行支持 `←/→/Home/End`、`Backspace/Delete`、`Ctrl+U/A/E`、`↑/↓` 历史、`Tab/Shift+Tab` 补全、`Esc` 关闭、`Enter` 执行；错误信息直接显示在面板内且不关闭面板，点击建议行会填入模板。

中文输入法提交的 Unicode 字符、全角 ASCII/空格与中文标点参数均可正常输入；解析前全角数字/字母/空格会归一化为半角，中文参数保持原样。

## 指令列表（17 条）

| 指令 | 示例 | 说明 |
| --- | --- | --- |
| `/help` | `/help` | 打开操作与指令说明 |
| `/time` | `/time set 18`、`/时间 黄昏`、`/time add 1.5`、`/time freeze`、`/time resume` | 设置、增减、冻结/恢复时间；时段支持 `day/noon/sunset/midnight` 与中文关键词 |
| `/tp` | `/tp 80 36 80`、`/tp spawn` | 传送到安全坐标或出生点；被阻挡/越界会报错 |
| `/fly` | `/fly`、`/fly on`、`/fly off` | 切换或设置飞行 |
| `/give` | `/give 草方块`、`/give diamond_block` | 在 98 种材料栏方块中选择；支持中英文名与数字 ID `0–100` |
| `/setblock` | `/setblock 80 40 80 brick` | 设置单个方块（全部 101 种方块），不可与玩家重叠 |
| `/fill` | `/fill 70 40 70 75 40 75 planks` | 填充长方体区域，最多 4096 格，端点顺序任意 |
| `/seed` | `/seed`、`/seed 2026` | 显示种子；带参数会先保存当前世界并备份，再生成该种子的新世界 |
| `/spawn` | `/spawn` | 返回出生点 |
| `/settings` | `/settings`、`/settings view 96`、`/settings quality high` | 打开设置面板，或直接修改视距、画质、音量、声音、材质包、恢复默认 |
| `/view` | `/view 96`、`/view 120`、`/视距 120` | 设置视距 48–160 格，实时生效 |
| `/quality` | `/quality low`、`/quality medium`、`/quality high`、`/画质 均衡` | 设置渲染精度：低 / 中 / 高（性能 / 均衡 / 精细） |
| `/volume` | `/volume 70`、`/volume 70%` | 设置主音量 0–100% |
| `/sound` | `/sound`、`/sound on`、`/sound off`、`/声音 off` | 切换或设置声音开关 |
| `/pack` | `/pack auto`、`/pack mc-vanilla-1.20.1`、`/pack none` | 选择本地材质包，下次启动生效 |
| `/save` | `/save`、`/保存` | 后台保存当前世界（首次为完整快照，之后为增量保存） |
| `/worldinfo` | `/worldinfo`、`/状态` | 显示世界尺寸、种子与当前群系 |

## 设置子命令

`/settings` 与 `/settings <项> <值>` 支持以下项目：

| 项目 | 取值 |
| --- | --- |
| `view` / `视距` | 48–160（格） |
| `quality` / `画质` | `low` / `medium` / `high` 或 低 / 均衡 / 精细 |
| `volume` / `音量` | 0–100（可带 `%`） |
| `sound` / `声音` | `on` / `off` / `true` / `false` 等 |
| `pack` / `材质包` | `auto` / `none` / 任意已安装包名 |
| `reset` / `恢复默认` | 恢复默认设置 |

## 按键补充

- `F5` 或暂停菜单“保存世界”会立即请求后台保存，完成后显示「世界已保存」。
- 暂停菜单的“返回标题”“新的世界”“保存并退出”以及 `/seed <新种子>` 会等待保存成功后才继续；失败时保留当前会话并提示原因。
- 标题页与暂停菜单的“设置”入口均可调整视距、渲染精度、声音、音量与本地材质包，修改即时保存到 `%APPDATA%\octopus\settings.json`。
- 设置修改中的视距与渲染精度实时生效；本地材质包在下次启动生效。
