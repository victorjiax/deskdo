# DeskDo

**DeskDo** 是一款 100% **纯 Rust** 编写的开源、单文件便携式 Windows 日历与待办工作区，原生集成了 **Google Tasks / Google Calendar 双向同步**、**桌面透明小组件（月/周/天日历 + 艾森豪威尔四象限）**、**任务栏日历浮窗**、**Win32 原生内嵌任务栏胶囊**、**番茄专注**与**实时天气**。

- **极致轻巧，零运行依赖**：零 Electron / 零 WebView2 / 零 Node.js / 零中转服务器，单文件 ~6.5 MB `deskdo.exe` 直连 Google API，支持绿色便携数据目录（默认保存在 `.exe` 同级 `deskdo_data/`）。
- **低内存与清晰渲染**：内置静态裁切中文字库 + 自动回退 Windows 系统 CJK 字库（完整覆盖全部中文城市与生僻字）、纯 Rust `egui::Painter` 矢量图标、原生 High-DPI 感知与工作集自动回收。
- **隐私优先**：OAuth 令牌通过 Windows DPAPI 加密存储在 **Windows 凭据管理器**；本地缓存采用原子写入 + `.bak` 自动备份，离线可完整使用，联网后自动按队列同步。

## 核心特性

### 1. 现代一体化主工作区
- **五大视图**：清单（List）、四象限矩阵（Matrix）、高/中/低优先级看板（Board）、高密度月/周日历（Calendar）、番茄专注（Focus）。
- **今日概览侧边栏**：支持收起为极简数字轨道（仅展示任务量），展开态提供可点击跳转的今日完成进度、下一场日程与专注状态卡。
- **全入口统一自然语言添加（`Ctrl+N` / 全局 `Ctrl+Alt+N` / 主清单 / 四象限 / 桌面组件 / 任务栏浮窗）**：
  - 支持免空格 24 小时制与口语时间（如 `明天14:30开会 #工作 !高`、`明早9点健身 每天 !q2`、`3天后提交报销`、`12-30 复盘`）。
  - 自动解析截止日期、提醒时间、重复规则（每天/工作日/每周/每月）、优先级（`!高/!中/!低`）、四象限（`!q1..q4`）与 `#清单` 归属。
- **Google 双向同步 + 只读 ICS 日历订阅**：支持一键浏览器 OAuth 2.0 (PKCE) 登录，兼容 Google Chat / Docs 分配任务，并支持订阅任意 `.ics` 公共/工作日历（自动提取 Zoom/Teams/Meet 会议链接）。

### 2. 任务栏日历浮窗与 Win32 原生内嵌胶囊
- **任务栏日历浮窗（`Alt+C` / 托盘单击 / 接管系统时钟点击）**：锚定在 Windows 右下角，一屏集成迷你月历、当日日程与待办、自然语言快添、内嵌番茄钟与实时天气。
- **纯 Win32 原生内嵌任务栏胶囊（`WS_CHILD` 挂靠 `Shell_TrayWnd`）**：无需额外 OpenGL 上下文（< 0.2 MB 内存），轮播展示专注倒计时、实时天气、下场日程与今日待办，自动跟随 Windows 任务栏明暗主题（`SystemUsesLightTheme`），支持左键展开浮窗、中键切条、右键菜单切换停靠位置。

### 3. 桌面底层透明小组件
- **桌面日历插件（支持月 / 周 / 天三种视图实时切换）** 与 **桌面四象限待办插件**：纯 Rust `windows-sys` 挂靠桌面底层，不占任务栏与 `Alt+Tab`，按下 `Win+D` 显示桌面时依然常驻；支持拖动、四角缩放、透明度调节、位置锁定与鼠标穿透。
- **多主题与透明度**：支持多套深/浅色主题与强调色（含自动跟随 Windows 主题与壁纸强调色）、主窗口与桌面插件独立透明度调节、原生系统托盘与免管理员权限开机自启（`--minimized`）。

## 快速构建与运行

### 在 Windows 上直接编译运行
```bash
cargo run --release
```

### 在 Linux 上交叉编译 Windows x64 单文件版本
```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
# 输出文件：target/x86_64-pc-windows-gnu/release/deskdo.exe
```

### 运行测试
```bash
cargo test
```

## Google OAuth 配置

首次启动默认进入**演示模式**，离线即可体验全部工作区、桌面组件与任务栏浮窗功能。如需同步个人 Google Tasks / Calendar，可在设置中一键连接 Google 账号，或参考 [`docs/GOOGLE_OAUTH_SETUP.md`](docs/GOOGLE_OAUTH_SETUP.md) 配置自定义 OAuth Client ID。

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
