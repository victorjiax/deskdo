# DeskDo

**DeskDo** 是一款 100% **纯 Rust** 编写的开源 Windows 桌面工具与桌面插件，融合了 **[Go2Do](https://go2do.app/)** 的 Google Tasks / Calendar 工作区体验与 **[DeskCal](https://taekit93.github.io/deskcal/)** 的桌面底层透明日历插件形态。

- **零 Electron / 零 WebView2 / 零 Node.js / 零中转服务器**：单文件 ~5.7 MB `.exe` 直连 Google API。
- **极致轻量与现代美学**：内置 824 KB 静态裁切 `Noto Sans SC` 字库（零堆分配，替代 24 MB 系统字库）、纯 Rust `egui::Painter` 矢量图标、零 MSAA/深度缓冲、单线程懒加载 Tokio/HTTP 与 Windows 工作集自动回收；内嵌多分辨率 `.ico` 图标（任务栏 / 资源管理器 / 托盘全覆盖）。
- **隐私优先**：OAuth 令牌通过 Windows DPAPI 加密存储在 **Windows 凭据管理器**；本地缓存采用原子写入 + `.bak` 自动备份。

## 核心特性

### 1. Go2Do 风格主工作区
- **多视图切换**：清单视图（List）、高/中/低优先级看板（Priority Board）、完整月历与当日议程视图（Calendar）。
- **智能视图与多清单**：今天 / 明天 / 已逾期 / 全部任务 / 已完成归档（支持恢复）、自定义多列表与即时搜索（`Ctrl+F`）。
- **自然语言快速添加（`Ctrl+N` / 全局 `Ctrl+Alt+N`）**：
  - 支持中英文及数字日期时间解析（如 `明天下午三点半开会 #工作 !高`、`Send proposal tomorrow at 9 am #Work`、`12月28日 提交报销`）。
  - `#清单` 自动匹配、`!高/!中/!低` 优先级识别，支持直接创建 Google Tasks 或 Google 日历日程。
- **离线优先与队列同步**：断网时可正常浏览和编辑本地缓存任务，所有变更写入待同步队列，联网后自动按顺序推送到 Google。
- **支持 Chat / Docs 分配任务**：拉取 `showAssigned=true`，标注来自 Google Chat / Google Docs 的待办。

### 2. DeskCal 风格 Windows 桌面插件
- **贴附桌面底层**：通过纯 Rust `windows-sys` 调用 Win32 API（`WS_EX_TOOLWINDOW` + `GWLP_HWNDPARENT` 挂靠桌面宿主 + `HWND_BOTTOM`），不占任务栏和 `Alt+Tab`，不遮挡日常窗口，且按下 `Win+D` 显示桌面时依然可见。
- **月历彩点 + 当日日程 + 原地勾选**：支持多日历颜色圆点、点击日期查看时间轴、插件内直接勾选待办（带 3 秒撤销倒计时）以及直接回车新增任务。
- **高度可定制**：6 套主题（Dark / Light / Midnight / Forest / Rose / Paper）、6 种强调色、45%–100% 透明度滑块、字体缩放、隐藏顶栏极简模式、位置锁定与锁定时鼠标穿透。
- **原生系统托盘与开机自启**：纯 Win32 `Shell_NotifyIconW` 托盘图标 + 右键菜单，免管理员权限写入 `HKCU\...\Run` 实现开机静默自启（`--minimized`）。

## 快速构建与运行

### 在 Windows 上直接编译运行
```bash
cargo run --release
```

### 在 Linux 上交叉编译 Windows x64 可执行文件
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

首次启动默认进入**演示模式**，可直接体验主工作区与桌面插件。连接自己的 Google 账号只需在 Google Cloud Console 创建一个免费的桌面应用 OAuth Client ID，详细步骤见 [`docs/GOOGLE_OAUTH_SETUP.md`](docs/GOOGLE_OAUTH_SETUP.md)。

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
