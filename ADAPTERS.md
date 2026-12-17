# Maker Save Studio · 游戏适配协议 v2

一款游戏对应一份 UTF-8 JSON，最多 256 KiB。项目定义数据含义，桌面程序负责读档、渲染、校验和另存。v1 的固定 Key 配置仍可读取。新接入使用 v2。

## 文件和验证

- 独立 Maker 项目使用根目录的 `save-studio.json` 和 `.maker-mcp/config.json`。TTM 工作区优先使用 `source/save-studio.json`，项目身份从 `maker/.maker-mcp/config.json` 获取。在「添加游戏」中只选择一个项目。也支持选择 TTM 的 maker 或 source 文件夹，工具只读取所选项目。适配文件属于开发工具，勿加入游戏包。
- 添加游戏还会读取对应 `.project/project.json` 的 `project_id`（Spark 短 ID）和 `taptap_publish.developer_id/app_id`，并经本机 CLI 核对上架与绑定。适配中的 `project_id` 必须是 Maker UUID。发现同名错误配置时暂停该项目的查询和草稿导出，请修正后点击「重载适配」。
- 示例 [果园](protocol/samples/orchard.adapter.json) 展示单键、经营趋势和布尔开关。[探险](protocol/samples/relic.adapter.json) 展示多键和内嵌 JSON。示例 ID 仅用于预览。可从 [复制用 Prompt](protocol/适配Prompt.txt) 的末尾取最小示例。
- [JSON Schema](protocol/save-studio.schema.json) 为 Draft 2020-12，可在编辑器外部关联。请勿把 `$schema` 写进适配文件。校验器还检查组件引用、示例值、路径、字节上限和键组等跨字段约束。

在解压目录使用 PowerShell 运行下列命令。第一个参数是适配文件，第二个可选参数是脱敏的原始存档 JSON 正文。组合模式使用完整的键值对象。

```powershell
.\CheckAdapter.exe .\samples\orchard.adapter.json .\samples\orchard.save.json
.\CheckAdapter.exe .\samples\relic.adapter.json .\samples\relic.save.json
```

校验器不联网且不写文件。退出码 0 表示通过，1 表示失败。与工作区配置相邻时额外核对 UUID。传入原始 JSON 会执行解码、绑定校验、再次编码和回读。BQ1 的原件请在桌面程序内导入。

## 存档定义

| 字段 | 约定 |
| --- | --- |
| `version` | 整数 2 |
| `project_id` | 小写、带连字符的标准 UUID |
| `title` | 本地预览名称，非空且少于 300 UTF-8 字节。已上架列表以官方名称为准 |
| `codec` | 一般使用 `json`。仅已支持的烧烤摊格式使用 `bbq-bq1` |
| `keys` | 非空主键数组，首项为默认值。每个 Key 为 1–196 个 ASCII 字母、数字或 `.-_:` |
| `history` | 可选的独立备份键数组。和主键合计至多 64 项，不得重复 |
| `bundle` | 可选，默认 false。true 表示每份存档由固定主键共同构成，最多 12 个，不带历史键 |
| `jsonStrings` | 可选，最多 12 个互不重复、互不嵌套的 JSON Pointer。指出哪些原始字段值是 JSON 字符串 |
| `sample` | 预览用脱敏对象，形状为解码之后的数据模型，须覆盖全部绑定与内嵌路径，禁止放真实玩家数据 |
| `ui` | 内联 A2UI 1.0 表面。下面的组件目录是本程序支持的范围 |

单键模式下各候选 Key 是独立存档，使用同一套绑定，不会按名称猜测新旧。组合模式按完整键名挂在根对象下，例如 `/hero/hp`。程序连续读取两轮，任一键缺失、身份不符或发生变化时取消本次读取。两轮比对无法提供服务端事务快照。

若 `/bag/items` 的原值是序列化的 JSON 数组，把 `/bag/items` 放到 `jsonStrings` 中。预览的 `sample` 中直接写数组。导出时只重新序列化变动过的内嵌字段，未改动内层保留原字符串。无法解析的字符串会报错。外层导出为 JSON 正文，可能重新排版。

## 组件协议

使用 A2UI 1.0 的内联 `createSurface` 消息。以 `urn:maker-save-studio:1` 为本地组件目录，仅支持单个表面。数据模型由本地解码器提供。不执行脚本、函数、网络地址或模型动作，不支持流式增量消息。

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "save",
    "catalogId": "urn:maker-save-studio:1",
    "components": [
      {"id":"root","component":"Column","children":["level"]},
      {"id":"level","component":"Metric","label":"等级","format":"count","value":{"@path":"/player/level"}}
    ]
  }
}
```

- `surfaceId` 和 `id` 用 1–64 个 ASCII 字母、数字、点、下划线或短横线。入口为 `root`，必须是 Column 或 Card。组件 ID 唯一，每个非根节点有且只有一个父节点。最多 120 个节点，从深度 0 至 8。未知属性、环、悬空引用或孤立节点会报错。
- `value` 固定为 `{"@path":"/字段/子字段"}`。RFC 6901 路径以斜杠开头，最多 240 UTF-8 字节、24 层。数组从 0 开始，键名中的 `~` 编码为 `~0`，斜杠编码为 `~1`。列路径和图表的 `y` 相对每一行解析。
- 标题、标签最多 60 个字符，单位最多 12 个字符。表格与柱状图按源数组顺序取末尾 `limit` 条，默认 12，允许 1–50。空数组显示「暂无记录」。

| component | 必填属性 | 可选属性或约束 |
| --- | --- | --- |
| Column | children | 1–48 个子节点 ID |
| Row | children | 1–4 个 Text、Metric、Progress 或 Field |
| Card | title、children | 1–48 个子节点 ID |
| Text | text | 静态说明，最多 1200 字节 |
| Metric | label、value | format、unit |
| Progress | label、value、max | 数值绑定，上限为有限正数，条形裁到 0–100% |
| BarChart | label、value、y | limit、format。行内的 y 必须是数字 |
| Table | label、value、columns | limit。1–6 列，每列包含 label、path 和可选 format |
| Field | label、value、kind | 按类型声明边界。输入使用原始单位 |

`format` 可选 `plain`（默认，标量）、`count`（整数）、`cents`（整数分转人民币元）、`percent`（0–1）、`dateTime`（Unix 整数秒，UTC+8）或 `boolean`（是或否）。

## 编辑规则

1. v2 JSON 只有 `Field` 可编辑，一个路径只能声明一次。integer 和 number 必须提供 min/max，范围在 ±9007199254740991 内，整数不得有小数。string 必须提供 1–256 的 maxLength，boolean 不设范围。必填路径缺失或数据类型错误时，界面会暂停表单编辑。原始字段页只读。
2. 身份、时间、随机种子、支付、领取、签名、会话及账本信息必须只读。程序会额外拦截一些已知的敏感名称，无法通过字段名识别所有业务含义。联动结算、跨字段约束或校验和未实现时，请勿声明相关 Field。只载入自己审核过的适配。
3. 实际导出前再次检查路径、类型、范围和重编码后的解码结果，再新建文件并比较磁盘读回内容。没有云端写操作。无法把模拟数据导出为玩家档。
4. 专用 BQ1 的主键为 `bbq.j1.1` 至 `bbq.j1.4`，历史键为 `bbq.h1.1` 至 `bbq.h1.7`。经营分析以当前档位对象为根，历史由内置解码器提供。其声明式组件只读，专用编辑页处理现金分值、期初余额和 BQ1 校验。这个编码器不能借给别的游戏套用。
5. 如数据依赖未支持的加密、校验链、动态分块或复杂派生逻辑，可在项目内用可信的离线转换器输出脱敏 JSON 供只读查看。完整在线接入需要单独实现并验证该格式的原生编解码器。不得把敏感密钥写进适配文件。

