# Google OAuth 2.0 配置指南 (Google Cloud Console)

DeskDo 是完全开源、无后端服务器的纯本地桌面工具：所有请求直接发往 Google API，OAuth 令牌加密保存在 **Windows 凭据管理器**（Windows Credential Manager）中。

因此你需要使用自己的 Google Cloud OAuth **桌面应用（Desktop App）** 凭据：

## 1. 创建 Google Cloud 项目并启用 API

1. 打开 [Google Cloud Console](https://console.cloud.google.com/)。
2. 新建一个项目（例如 `DeskDo`）。
3. 进入 **APIs & Services → Library（API 和服务 → 库）**，搜索并启用以下两个 API：
   - **Google Calendar API**
   - **Google Tasks API**

## 2. 配置 OAuth 同意屏幕（OAuth Consent Screen）

1. 进入 **APIs & Services → OAuth consent screen**（或 Google Auth Platform）。
2. 选择 **External（外部）**，填写应用名称（如 `DeskDo`）和联系邮箱。
3. 在 **Scopes（权限范围）** 中添加：
   - `https://www.googleapis.com/auth/calendar.readonly`（只读日历，或在需要创建/编辑日程时使用 `https://www.googleapis.com/auth/calendar.events` + `https://www.googleapis.com/auth/calendar.calendarlist.readonly`）
   - `https://www.googleapis.com/auth/tasks`
4. 在 **Test users（测试用户）** 中添加你自己的 Gmail 邮箱（测试模式下无需通过 Google 审核即可长期自用）。

## 3. 创建桌面应用 OAuth 客户端 ID

1. 进入 **APIs & Services → Credentials（凭据）**。
2. 点击 **Create Credentials → OAuth client ID**。
3. **Application type（应用类型）** 选择 **Desktop app（桌面应用）**。
4. 填写名称并点击创建，获取：
   - **Client ID**（形如 `xxxx.apps.googleusercontent.com`）
   - **Client Secret**（可选；Google Desktop OAuth 结合 PKCE 支持填入或不填，填写时兼容性最好）

## 4. 在 DeskDo 中登录

1. 打开 DeskDo → **设置 (Settings) → 账号与同步 (Account & Sync)**。
2. 填入 **Client ID**（和可选的 **Client Secret**），或者设置环境变量 `DESKDO_GOOGLE_CLIENT_ID` / `DESKDO_GOOGLE_CLIENT_SECRET`。
3. 点击 **连接 Google 账号 (Connect Google Account)**：
   - DeskDo 会在本地 `http://127.0.0.1:<随机端口>/oauth2callback` 启动临时回调监听；
   - 自动打开默认浏览器完成 PKCE 授权；
   - 授权完成后自动交换 `access_token` 和 `refresh_token`，并将令牌安全写入 Windows 凭据管理器。
4. 如需断开，点击 **退出登录 (Sign Out)** 即可撤销远端 Token 并清除本地凭据与缓存。
