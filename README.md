# Maker Save Studio

面向 TapTap Maker 开发者的 Windows 存档工作台。输入玩家 UID，查看游戏进度，在本地修改允许编辑的字段并对比差异。**正式服只读，修改只另存为本地副本。**

[下载 Windows x64 版 · v0.4.0](https://github.com/citizenll/maker-save-studio/releases/download/v0.4.0/MakerSaveStudio-0.4.0-win-x64.zip) · [所有版本与校验文件](https://github.com/citizenll/maker-save-studio/releases) · [适配 Prompt](protocol/适配Prompt.txt) · [接入协议](ADAPTERS.md)

![果园示例，展示等级、金币、自动采摘、进度和采收趋势](docs/orchard.png)

## 先用示例试一遍

1. 解压 Windows 版 ZIP，运行 `MakerSaveStudio.exe`。无需安装 Rust、GPUI 或 TapTap CLI。
2. 点击右上角 **预览适配**，选择 `samples/orchard.adapter.json`。试着调整金币或切换自动采摘，点击 **预览修改** 查看前后差异。
3. 还原试改后，打开 `samples/relic.adapter.json`，再通过 **导入文件** 加载 `samples/relic.save.json`。这款游戏展示的是角色、生命值和背包。点击 **检查并导出**，用新文件名另存一份副本。

以上示例使用合成数据，可完全离线体验。适配文件中的内置示例仅供预览，要导出请先导入独立的测试存档。

## 接入自己的游戏

已有适配的游戏只需添加项目并连接自己的 Maker 会话。没有适配时，可以让能读取游戏源码的 AI 助手生成一份 `save-studio.json`，无需改动桌面程序。

| 步骤 | 操作 |
| --- | --- |
| 1. 添加游戏 | 登录本机 TapTap CLI，在左侧点 **添加游戏**，选择一个已上架的 Maker 项目或 TTM 工作区。工具只登记选中的游戏。 |
| 2. 生成适配 | 点击 **复制适配 Prompt**，粘贴到已打开该游戏源码的 AI 助手中。助手根据存读档代码查找 Key、字段单位和编辑限制。 |
| 3. 核对面板 | 点击 **预览适配**，打开生成的文件，核对示例、金额单位和可编辑字段。退出预览后，在对应游戏页点击 **重载适配**。 |
| 4. 查询存档 | 首次连接 **Maker 会话**，输入玩家 UID，检查已预填的 Key，再点 **查询存档**。未配置专属界面时可手填完整 Key，使用通用 JSON 编辑器。 |

| 项目类型 | 在「添加游戏」中选择 | 适配文件位置 |
| --- | --- | --- |
| 普通 Maker 项目 | 含 `.maker-mcp/config.json` 和 `.project/project.json` 的项目根目录 | `save-studio.json` |
| TTM 工作区 | 同时包含 `maker` 和 `source` 的工作区目录 | `source/save-studio.json` |

项目移动后再次添加即可更新路径。**游戏库管理** 支持重新核对上架状态和移除登记。移除登记会保留项目文件和玩家存档。由 0.3 版升级的用户请逐个添加游戏。

## 账号和数据

- **核对游戏库** 使用已登录的 TapTap CLI。支持 PATH 中的 `taptap-cli.exe` 或常见的全局 npm 安装 `@taptap/cli`。工具读取厂商应用列表并核对 Spark 绑定，只展示已登记、已上线且绑定匹配的游戏。
- **查询正式服** 需要有权限的 Maker 会话。在 Maker 后台「存档管理」查询一条有权访问的记录。在浏览器开发者工具的网络面板选中对应的 `saves` 请求，复制为 cURL。在本工具中点击 **Maker 会话 → 粘贴 cURL**。
- **保护登录信息** 程序解析 cURL 中的 Bearer，不执行命令。令牌保存在当前用户的 Windows 凭据管理器中。遇到 401 时更新会话，遇到 403 时检查项目权限。可以通过 **移除会话** 删除凭据。请勿把 cURL 交给 AI 或粘贴到 Issue。
- **本机设置** 游戏库位于 `%LOCALAPPDATA%\MakerSaveStudio\library-v2.json`，包含路径、绑定、名称和核验结果。启动只复核登记项目。临时网络故障时，可复用 24 小时内的核验结果。确认下架、绑定变化或核验过期后，相应游戏将暂停在线查询。

## 适配能力和限制

- 支持正式环境 `cliscore` 的单键 JSON、嵌套 JSON、固定多键组合和专用 BQ1 编解码。多键模式读取两轮并比较数据，无法保证跨键事务一致性。
- 借鉴 A2UI 1.0 的内联 `createSurface` 消息与 `@path` 绑定，使用本地组件目录。九种控件覆盖卡片、指标、进度、表格、柱状图和受限编辑。适配文件无法执行脚本或更改请求地址。
- 自定义加密、签名、动态分块和复杂业务联动可能需要额外的编解码器。导出的副本请在隔离环境里验证。
- 可用随包的 `CheckAdapter.exe` 离线检查适配与脱敏样例。在解压目录运行下列命令。

```powershell
.\CheckAdapter.exe .\samples\orchard.adapter.json .\samples\orchard.save.json
.\CheckAdapter.exe .\samples\relic.adapter.json .\samples\relic.save.json
```

[JSON Schema](protocol/save-studio.schema.json) · [果园示例](protocol/samples/orchard.adapter.json) · [探险示例](protocol/samples/relic.adapter.json) · [更新记录](CHANGELOG.md)

## 开发与许可

项目使用 Rust 和 GPUI 构建，采用 [MIT 许可证](LICENSE)。本项目为社区工具，与 TapTap 官方无隶属关系。

[构建与贡献](CONTRIBUTING.md) · [安全与隐私](SECURITY.md) · [第三方许可](THIRD_PARTY.md)
