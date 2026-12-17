# 贡献指南

## 在 Windows x64 构建

使用 Windows 的 Rust MSVC 工具链、Visual Studio Build Tools 的 C++ 桌面工作负载、Windows SDK 和 Git。项目用 rust-toolchain.toml 固定 Rust 1.100.0。打包另需 PowerShell 7 和 Python 3.10 或更高版本。

在源码根目录运行以下命令。首次构建需要访问 GitHub 和 Cargo 依赖源。GPUI 锁定到 zed-industries/gpui 的指定提交，无需本机的兄弟目录或任意开发者的私有工程。

```powershell
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo fmt --check
cargo test --locked --features visual-test
cargo run --locked --bin maker-save-studio
```

测试默认仅使用合成夹具和隔离文件夹。凭据测试使用随机命名的临时凭据并清除。GPUI 无头测试将预览输出到 target。不要把个人游戏库截图当作公共示例。测试不需要 TapTap 账号。

```powershell
pwsh -File ./package.ps1
```

打包脚本静态链接 VC 运行库，校验两个离线样例和工作区 UUID，再在 dist 输出 Windows ZIP 和 SHA-256。仅显式列出的发布文件会被打包。请勿把工作目录整体上传。

## 代码入口

| 路径 | 职责 |
| --- | --- |
| src/catalog.rs、src/library.rs | 单项目识别、登记、重载、移除及核验缓存 |
| src/listings.rs | TapTap CLI 只读核对上架与 Spark 绑定 |
| src/maker.rs、src/vault.rs | 固定域名的只读请求、组合和分块一致性、Windows 凭据 |
| src/surface.rs、src/renderer.rs | A2UI 本地子集、字段约束与 GPUI 渲染 |
| src/main.rs、src/view.rs、src/input.rs | 状态、交互、编辑、差异和本地另存 |
| src/bbq.rs | BQ1 专用解码及校验 |
| src/bin/check-adapter.rs | 无需登录的离线校验器 |

## 提交变更

1. 新游戏优先在自己的项目里放 v2 适配，不必把项目资料加入公共仓库。
2. 新增控件时同步修改解析、渲染、Schema、适配 Prompt、协议文档及合成示例。检查缺失字段、越界、重复、孤立或成环组件、错误类型和未知动作。
3. 新编解码器须覆盖未知字段保留、损坏输入、分块缺失、读回一致性和不支持版本。禁止用真实玩家档或凭据做夹具。
4. 运行上述格式检查与测试。可选用已安装 jsonschema 4 的 Python 执行 `python tests/check_schema.py <本地 A2UI 仓库>` 检查外层消息。普通构建无需安装 A2UI。
5. 依赖或图标发生变化时请运行 `python notices.py` 并更新第三方声明，检查缺少独立许可文本的项目。反馈中使用合成项目和最小复现，请勿贴真实 UID、项目 ID、登录信息或私有路径。

