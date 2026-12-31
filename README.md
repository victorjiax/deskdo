<div align="center">

# DeskDo

**纯 Rust 打造 · 轻量现代的 Windows 桌面日历、待办与专注工作区**

[![Release](https://img.shields.io/github/v/release/victorjiax/deskdo?color=10B981&label=Release&style=flat-square)](https://github.com/victorjiax/deskdo/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0EA5E9?style=flat-square&logo=windows)](https://github.com/victorjiax/deskdo/releases/latest)
[![Pure Rust](https://img.shields.io/badge/100%25-Pure%20Rust-F97316?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/github/license/victorjiax/deskdo?color=6366F1&style=flat-square)](LICENSE)

*单文件绿色便携 · 零 Electron / 零 WebView2 · Google Calendar / Tasks 双向同步 · 桌面双插件磁吸对齐 · 任务栏日历浮窗 & 内嵌胶囊 · 内置代理加速自动更新*

[立即下载最新版](https://github.com/victorjiax/deskdo/releases/latest) · [核心亮点](#-核心亮点) · [界面预览](#-界面预览) · [自然语言语法](#-自然语言快速添加语法) · [快捷键](#-快捷键速查) · [从源码构建](#-从源码构建)

</div>

---

<p align="center">
  <img src="docs/images/hero-workspace.jpg" alt="DeskDo 主工作区预览" width="100%" />
</p>

## ✨ 为什么选择 DeskDo？

| 维度 | DeskDo 实现 | 带来体验 |
| --- | --- | --- |
| **极致轻量** | 100% 纯 Rust (`egui/eframe` + 原生 Win32 API)，无 Electron、无 WebView2、无 Node.js 运行时 | 单文件便携 `deskdo.exe`（仅 **5.3 MB**），双击即用，不污染系统 |
| **低内存清晰渲染** | Windows 系统字库走只读共享内存映射（`CreateFileMappingW` / 0 KB 私有堆占用）+ 纯矢量图标 + High-DPI | 清晰锐利不模糊，后台常驻内存极低，工作集自动回收 |
| **开箱即用 & 隐私优先** | 官方 Release 内置桌面端 OAuth 凭据，点击即可拉起浏览器授权；不登录也可纯本地离线使用 | Token 经 Windows DPAPI 加密存入系统凭据管理器；零第三方中转服务器 |
| **桌面 + 任务栏全场景** | 主工作区 + 桌面日历插件 + 桌面四象限插件 + 任务栏日历浮窗 + Win32 原生内嵌任务栏胶囊 | 无论在桌面、任务栏还是全屏工作中，一眼掌控日程与待办 |
| **内置一键更新** | 支持从 GitHub Releases 自动检查并流式下载更新，默认预置 `https://gh-proxy.com/` 加速镜像并自动多线路故障转移 | 下载完点击「重启更新」，自动原地替换并删除旧版本，零黑窗脚本 |

---

## 🖼️ 界面预览

### 1. 一体化现代主工作区（五大视图）
- **清单（List）**：支持「今日 / 明天 / 逾期 / 全部 / 已完成」智能视图与自定义任务清单，支持内联快速添加、手动日期/时间/重复/优先级选择、子任务与可折叠「今日概览」侧边栏（收起为极简数字轨道）。
- **四象限矩阵（Matrix）**：艾森豪威尔四象限（`Q1` 紧急重要 / `Q2` 重要不紧急 / `Q3` 紧急不重要 / `Q4` 不紧急不重要），四象限标签随备注双向同步至 Google Tasks。
- **优先级看板（Board）**：按高 / 中 / 低优先级分栏展示，支持拖拽调整任务优先级并同步至云端。
- **多来源日历（Calendar）**：支持月视图与周视图，同时聚合 Google Calendar 与只读 `.ics` 订阅日历（自动识别 Zoom / Teams / Google Meet 会议链接），支持**按日历来源自定义 8 色配色**并实时同步至全端。
- **番茄专注（Focus）**：自定义 15 / 25 / 45 / 60 分钟专注周期，关联待办任务，专注完成后自动弹窗确认完成状态并沉淀专注记录。

---

### 2. 桌面底层透明双插件 + 零内存磁吸对齐 HUD

<p align="center">
  <img src="docs/images/desktop-widgets.jpg" alt="DeskDo 桌面日历与四象限双插件磁吸对齐预览" width="100%" />
</p>

- **桌面日历插件（月 / 周 / 天实时切换）**：纯 Win32 挂靠桌面底层，不占任务栏与 `Alt+Tab`，按 `Win+D` 返回桌面时依然常驻；支持缩放自适应行高、底部固定快速添加（支持切换待办/日程与日期时间选择），永不遮挡事项。
- **桌面四象限待办插件**：独立透明度、字体缩放、位置锁定与鼠标穿透，支持弹窗快速添加并指定象限与日期。
- **双插件磁吸对齐（`< 128 B` 内存开销）**：拖动插件靠近另一个插件或屏幕边缘时自动磁吸对齐/等距停靠（按住 `Alt` 临时跳过）；缩放或移动时顶部自动浮现临时 HUD，显示实时尺寸 `W × H`、一键切换「移动对齐」与「等高对齐」。
- **多屏一键归位**：拔掉外接显示器后，可在「设置 → 桌面与任务栏」一键将插件拉回主屏可见区域。

---

### 3. 任务栏日历浮窗 & Win32 原生内嵌胶囊

<p align="center">
  <img src="docs/images/taskbar-flyout.jpg" alt="DeskDo 任务栏日历浮窗与 Win32 内嵌任务栏胶囊预览" width="100%" />
</p>

- **任务栏日历浮窗（`Alt+C` / 单击托盘 / 替换系统时钟点击）**：锚定在任务栏上方，一屏聚合迷你月历、当日日程与待办、自然语言快速添加、内嵌番茄钟与实时天气（支持自动定位与手动搜索城市）。
- **Win32 原生内嵌任务栏胶囊（`WS_CHILD` 挂靠 `Shell_TrayWnd`）**：无需独立渲染上下文（< 0.2 MB 内存），在任务栏托盘左侧或任务栏左侧平滑轮播「番茄专注倒计时 · 实时天气 · 下场日程 · 今日待办」，自动跟随 Windows 任务栏浅/深色主题。

---

## 🏗️ 系统架构一览

```mermaid
flowchart LR
    UI["主工作区 / 桌面双插件 / 任务栏浮窗<br/>Pure Rust egui + Win32 原生胶囊"]
    NLP["自然语言解析引擎<br/>日期 · 时间 · 重复 · 优先级 · 四象限 · #清单"]
    Store["本地原子存储<br/>deskdo_data/config.json & cache.json<br/>JSON 快照备份 + .bak 容灾"]
    Sync["单线程 Tokio 异步后台 Worker<br/>按需初始化 rustls 原生根证书"]
    Google["Google Tasks & Calendar API<br/>OAuth 2.0 PKCE + DPAPI 凭据管理器"]
    ICS["ICS 公共/工作日历订阅<br/>RRULE 展开 + 会议链接提取"]
    Weather["Open-Meteo 实时天气<br/>自动定位 / 城市搜索"]
    Updater["内置自更新模块<br/>gh-proxy.com / ghfast.top / GitHub 直连<br/>PE + SHA256 校验 + 原子替换删除旧版"]

    UI --> NLP --> Store
    UI <--> Store
    UI <--> Sync
    Sync <--> Google
    Sync --> ICS
    Sync --> Weather
    Sync --> Updater
```

---

## 🚀 快速上手

### 1. 直接下载（推荐）
1. 前往 [GitHub Releases](https://github.com/victorjiax/deskdo/releases/latest) 下载最新的单文件便携版 **`deskdo.exe`**。
2. 放在任意可写文件夹（如 `D:\Tools\DeskDo\deskdo.exe`），双击即可运行：
   - 数据默认保存在程序同级目录的 `deskdo_data/` 下（也可在「设置 → 更新与数据」中自定义迁移路径，或通过 `--data-dir <路径>` 指定）。
   - 日志自动滚动写入 `deskdo_data/deskdo.log`（单文件上限 1 MB）。
3. **连接 Google 账号**：打开「设置 → 账号与同步」，点击 **「连接 Google 账号」** 直接拉起默认浏览器完成 OAuth 2.0 授权即可双向同步（不登录也可在本地离线完整使用）。

### 2. 软件内一键自动更新
- 打开 **「设置 → 更新与数据 → 软件更新」**（或点击设置左下角版本号）：
  - 默认开启 **GitHub 下载加速代理**，预置 `https://gh-proxy.com/`，并支持自定义任意前缀镜像（如 `https://ghfast.top/`）或 `{url}` 模板；若代理异常会自动切换备用镜像并回退直连 GitHub。
  - 下载过程实时显示进度条，自动校验文件大小、Windows PE (`MZ`) 头与 Release SHA256。
  - 下载完成后点击 **「重启更新」**，程序自动保存数据、原地替换新版 `deskdo.exe` 并自动清理删除旧版本。

---

## 💬 自然语言快速添加语法

全入口（全局 `Ctrl+Alt+N`、应用内 `Ctrl+N`、主清单、桌面日历插件、任务栏浮窗）共用同一套中英文自然语言解析器：

| 示例输入 | 自动解析结果 |
| --- | --- |
| `明天14:30架构评审 #工作 !高` | 截止日期：明天 · 提醒：`14:30` · 清单：`工作` · 优先级：`高` |
| `明早9点健身 每天 !q2` | 截止日期：明天 · 提醒：`09:00` · 重复：`每天` · 象限：`Q2` |
| `2027-03-15 10:00+季度复盘 每月` | 截止日期：`2027-03-15` · 提醒：`10:00` · 重复：`每月` |
| `3天后提交报销单 !中` | 截止日期：3 天后 · 优先级：`中` |
| `周五下午3点产品同步 工作日` | 截止日期：本周五 · 提醒：`15:00` · 重复：`工作日` |

- **日期支持**：`今天 / 明天 / 后天 / 大后天 / N天后 / 本周X / 下周X / YYYY-MM-DD / M月D日 / M-D`
- **时间支持**：`14:30 / 9点半 / 明早9点 / 下午3点 / 14:30+标题`
- **重复规则**：`每天 / 工作日 / 每周 / 每月`（支持勾选完成后自动生成下一次待办）
- **标签与分类**：`#清单名`、`!高 / !中 / !低`（或 `!p1..p3`）、`!q1..q4`

---

## ⌨️ 快捷键速查

| 快捷键 | 作用域 | 功能 |
| --- | --- | --- |
| `Ctrl + Alt + N` | 全局 | 唤起主窗口并打开快速添加弹窗 |
| `Ctrl + Alt + D` | 全局 | 显示 / 隐藏主窗口 |
| `Alt + C` | 全局 | 展开 / 收起任务栏日历浮窗 |
| `Ctrl + N` | 应用内 | 快速添加任务 / 日程 |
| `Ctrl + K` | 应用内 | 打开命令面板 |
| `Ctrl + F` | 应用内 | 聚焦搜索框 |
| `Ctrl + ,` | 应用内 | 打开设置面板 |

*(所有快捷键均可在「设置 → 更新与数据 → 快捷键」中自定义修改。)*

---

## 🛠️ 从源码构建

### 环境要求
- Rust `1.80+`（推荐使用 `rustup` 管理）
- Windows 原生编译：直接执行 `cargo build --release`
- Linux 交叉编译 Windows x64 单文件版本：需安装 `mingw-w64` 与 `x86_64-pc-windows-gnu` target

### 编译与测试命令

```bash
# 运行全部单元测试与端到端集成测试
cargo test

# Windows 本地编译单文件 Release
cargo build --release

# Linux 交叉编译 Windows x64 单文件便携版
rustup target add x86_64-pc-windows-gnu
sudo apt-get install -y mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
# 产物位置：target/x86_64-pc-windows-gnu/release/deskdo.exe
```

### 注入自定义内置 Google OAuth 凭据（可选）

如果希望自己构建的发行版同样具备「零配置一键拉起浏览器登录」，可在编译期或 GitHub Actions Secrets 中设置以下环境变量（无需写入源码）：

```bash
export DESKDO_DEFAULT_GOOGLE_CLIENT_ID="你的桌面端 Client ID"
export DESKDO_DEFAULT_GOOGLE_CLIENT_SECRET="你的桌面端 Client Secret"
cargo build --release --target x86_64-pc-windows-gnu
```

详细 Google Cloud OAuth 配置步骤请参阅 [`docs/GOOGLE_OAUTH_SETUP.md`](docs/GOOGLE_OAUTH_SETUP.md)。

---

## 🔒 隐私与数据安全

- **零中转服务器**：所有 Google API、ICS 订阅、天气查询与 GitHub 更新请求均直接从本机发起（自动遵循 Windows 系统代理或手动代理设置）。
- **本地加密与容灾**：OAuth Refresh/Access Token 经 Windows DPAPI 加密存储在系统凭据管理器中；本地数据采用原子写入 + `.bak` 自动恢复，并支持在设置中一键导出/恢复完整 JSON 快照。
- 隐私政策与使用条款见 [`docs/privacy.html`](docs/privacy.html) 与 [`docs/terms.html`](docs/terms.html)。

---

## 📄 开源协议

本项目基于 [MIT License](LICENSE) 开源，欢迎提交 Issue 与 Pull Request！
