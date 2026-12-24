<p align="center">
  <img src="ui/assets/app-icon.png" alt="Osbridge 图标" width="128" height="128">
</p>

<h1 align="center">Osbridge for Windows</h1>

<p align="center">
  局域网文件传输工具。在同一网络中的 Windows 和 Mac 之间直接传文件、发送剪贴板内容和聊天。
</p>

<p align="center">
  <a href="https://github.com/eat-bnanana/Osbridge-win/releases/latest">
    <img src="https://img.shields.io/github/v/release/eat-bnanana/Osbridge-win?label=Release&color=147AF2" alt="Release">
  </a>
  <img src="https://img.shields.io/badge/Windows-x64-0078D4" alt="Windows x64">
  <img src="https://img.shields.io/badge/Rust-stable-111111?logo=rust&logoColor=white" alt="Rust stable">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/protocol-osbridge--lan--v1-6B5CE7" alt="Protocol">
  <a href="CHANGELOG.md">
    <img src="https://img.shields.io/badge/changelog-1.6.0-2CB574" alt="Changelog">
  </a>
</p>

<p align="center">
  <a href="#下载">下载</a> ·
  <a href="#功能">功能</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#使用说明">使用说明</a> ·
  <a href="#界面">界面</a> ·
  <a href="CHANGELOG.md">更新日志</a> ·
  <a href="docs/PROTOCOL.md">协议</a> ·
  <a href="https://github.com/eat-bnanana/Osbridge">macOS 版</a>
</p>

---

## 简介

两台电脑连到同一 Wi-Fi 或有线局域网，打开 Osbridge，选中对方后就可以拖入文件发送。文件由设备直接传输，无需注册账号或上传网盘。

本仓库提供 **Windows 客户端**，使用 Rust 和 Tauri 2 开发，与 [macOS 客户端](https://github.com/eat-bnanana/Osbridge) 共用 `osbridge-lan-v1` 协议。

**Windows 1.6.0** 增加设备私聊和表情，并同步 macOS 的 8 GB 单文件限制及压缩建议。详见[更新日志](CHANGELOG.md)。

## 功能

- **自动发现设备**　查看同一局域网内的 Mac 和 Windows 电脑。优先使用局域网网卡，跳过常见的 VPN 和虚拟网卡。
- **多文件发送**　从资源管理器拖入文件或一次选择多个文件，按队列发送。单个文件最多 8 GB，选择文件夹或加入 20 个以上文件时会建议先压缩。可查看进度、速度和预计剩余时间，也可中途取消。
- **发送剪贴板**　预览文本、图片、PDF 或复制的文件，按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> 发给选中的设备。
- **聊天室**　向附近设备群发或选择设备私聊，支持表情，并按会话显示未读提醒和本机聊天记录。
- **接收确认**　默认逐个确认，60 秒内未操作会自动拒绝。遇到同名文件时，可以选择保留两个文件或覆盖原文件。
- **传输记录**　打开或定位接收的文件，重试失败或取消的发送，删除本地文件并查看结果。
- **本机设置**　更改设备名和保存位置，切换中英文、浅色或深色外观，配置开机启动和系统托盘。
- **检查更新**　启动时检查 GitHub Releases，也可以在「设置」中手动检查。

<p align="center">
  <img src="docs/images/screenshot-overview.png" alt="Osbridge 概览页，显示附近设备和最近传输" width="860">
</p>

## 下载

1. 从 [Windows 版 Releases](https://github.com/eat-bnanana/Osbridge-win/releases/latest) 下载 [Osbridge-1.6.0-Windows.zip](https://github.com/eat-bnanana/Osbridge-win/releases/download/v1.6.0/Osbridge-1.6.0-Windows.zip)。
2. 解压到固定目录，双击 `Osbridge.exe` 即可运行。若系统缺少 WebView2，请安装 [Microsoft Edge WebView2 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。
3. 首次启动时，如 Windows 防火墙询问网络权限，请仅允许应用访问可信的专用网络。

当前提供 Windows x64 免安装包，尚未进行代码签名。Windows 可能提示发布者未知，请确认下载来源后再运行。

如需校验下载文件，请在下载目录打开 PowerShell，运行以下命令，将输出的哈希值与 [SHA-256 校验文件](https://github.com/eat-bnanana/Osbridge-win/releases/download/v1.6.0/Osbridge-1.6.0-Windows.zip.sha256) 中的值对比。

```powershell
Get-FileHash -Algorithm SHA256 .\Osbridge-1.6.0-Windows.zip
```

## 快速开始

1. 在两台电脑上打开 Osbridge，确保它们连接到同一个局域网。
2. 在「概览」中点击对方设备，进入「发送文件」。
3. 拖入文件，点击「开始发送」。若没有在线设备，应用会提示并重新扫描。接收方确认后，文件默认保存在 Windows「下载」目录下的 `Osbridge` 文件夹中。
4. 接收完成后，点击窗口顶部的「打开文件」或「打开所在文件夹」。之后也可以在「概览」或「传输记录」中点击接收的文件名来定位文件。

## 使用说明

### 更改本机名称

在「设置」中编辑「本机名称」，点击「保存」或按 <kbd>Enter</kbd>。保存成功后，侧栏和聊天室会显示新名称，应用也会立即向附近设备广播。这个名称只用于 Osbridge，不会更改 Windows 的计算机名。

设备列表刷新或切换页面时会保留未保存的文字。保存失败时可以继续编辑并重试。

### 取消发送与超时

- 发送中或等待对方确认时，在「发送文件」、概览的「最近传输」或「传输记录」点击「取消发送」，也可在应用窗口内按 <kbd>Ctrl</kbd> + <kbd>.</kbd>。
- 取消后，本批次停止发送。普通文件队列中尚未成功的文件会保留，已经送达的文件不会撤回。可继续发送队列，也可在「传输记录」中对单个失败或取消的文件点击「重新发送」。
- 进度到达 100% 后，若仍显示「等待对方接收」，请等对方确认。接收端的确认倒计时为 60 秒，到期自动拒绝。若始终没有收到回应，发送端会在文件发出后最多等待 65 秒。重试前请先向对方确认文件是否已保存，避免重复发送。

### 发送剪贴板

先选择接收设备，再复制内容。返回「发送文件」页时会自动重新读取剪贴板，也可以点击「刷新」。核对预览后点击「发送剪贴板」或按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd>。应用会读取发送时的剪贴板内容，将文本、图片或 PDF 保存为文件再发送。复制的文件会按原文件发送。

### 聊天室

打开「聊天室」后，可选择聊天室向所有在线设备群发，也可以选择一台设备进行私聊。输入文字或用表情选择器添加表情后点击「发送」。群聊和私聊分别显示消息与未读数。群发会并行发送，并在仅部分设备收到、对方版本不支持或发送失败时给出提示。

### 管理文件和记录

- 在「设置」中更改「文件保存位置」。单个文件不能超过 8 GB。要保留整个文件夹的目录结构，请先将文件夹压缩为 ZIP 再发送。队列包含文件夹内容或达到 20 个文件时，应用会显示压缩建议。
- 「最近传输」和「传输记录」会为长文件名保留常见扩展名和重名序号，例如 `… (2).pdf`。将鼠标悬停在文件名上可查看全名。
- 「删除记录」和「清空记录」只影响传输历史。「删除本地文件」会删除磁盘上的接收文件，并将记录标记为「本地文件已删除」。
- 设置、传输记录和聊天记录保存在 `%APPDATA%\Osbridge`。发送剪贴板时生成的文件保存在该目录下的 `Clipboard` 文件夹中。

### 网络与安全

文件和聊天消息通过局域网明文传输。请在可信网络中使用，核对发送方和文件名后再接收。开启「自动接收」后，已发现的在线设备发来的文件会直接保存。

如果没有发现对方，请确认两台电脑所在网络允许设备互访，访客网络或无线隔离可能阻止发现。可在「设置」中打开防火墙设置，检查专用网络是否允许 Osbridge 使用 UDP `48922` 和 TCP `48921`，再回到「概览」点击「重新扫描」。

## 界面

本页五张截图均使用示例设备、文件和聊天内容。设置页截图来自 1.5.2 开发版。

| 页面 | 作用 |
| --- | --- |
| 概览 | 查看网络状态、附近设备和最近传输 |
| 发送文件 | 选择接收设备，管理文件队列、发送剪贴板或取消发送 |
| 聊天室 | 查看在线设备、发送文字消息和阅读聊天记录 |
| 传输记录 | 查看收发历史、打开接收的文件或重试发送 |
| 设置 | 管理设备名、接收偏好、网络访问和外观 |

<p align="center">
  <img src="docs/images/screenshot-send.png" alt="发送文件页" width="860">
</p>

<p align="center">
  <img src="docs/images/screenshot-chat.png" alt="局域网聊天室" width="860">
</p>

<p align="center">
  <img src="docs/images/screenshot-history.png" alt="传输记录页" width="860">
</p>

<p align="center">
  <img src="docs/images/screenshot-settings.png" alt="设置页" width="860">
</p>

## 协议

| 用途 | 端口 | 接口 |
| --- | --- | --- |
| 设备发现 | UDP `48922` | 广播 `osbridge:hello` |
| 文件接收 | TCP `48921` | `POST /api/inbox` |
| 聊天消息 | TCP `48921` | `POST /api/chat` |

设备约每 3 秒广播一次，连续 12 秒未收到心跳时标记为离线。文件先写入临时文件，接收确认后保存为最终文件名。完整约定见 [局域网协议](docs/PROTOCOL.md)。

## 从源码构建

需要 Rust stable（MSVC 工具链）、Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载、Windows SDK 和 WebView2 运行时。

在 Developer PowerShell 中克隆仓库并运行测试和调试版。

```powershell
git clone https://github.com/eat-bnanana/Osbridge-win.git
cd Osbridge-win
cargo test --locked --manifest-path .\src-tauri\Cargo.toml
cargo run --locked --manifest-path .\src-tauri\Cargo.toml
```

如已安装 Node.js，可运行 `node --test scripts/test-device-name.mjs` 检查设备名编辑、更新检测和发送操作。测试使用模拟设备，不会更改本机设置。

在仓库根目录构建发布版。

```powershell
.\build-release.ps1
.\start-rust.cmd
```

构建脚本默认使用 crates.io。构建 1.6.0 源码会生成 `dist\Osbridge.exe`、`dist\Osbridge-1.6.0-Windows.zip` 和对应的 `.zip.sha256` 校验文件。如需使用 rsproxy 镜像，可运行 `.\build-release.ps1 -UseRsProxy`。

`start-rust.cmd` 优先启动 `dist\Osbridge.exe`，其次尝试 `src-tauri\target\release\osbridge-windows.exe`。如果两者都不存在，脚本会执行 `cargo run --locked`。

如需自行制作 NSIS 安装包，可在仓库根目录使用 Tauri CLI。

```powershell
cargo install tauri-cli --version '^2' --locked
cargo tauri build
```

## 项目结构

```text
Osbridge-win/
├── src-tauri/           Rust 后端、Tauri 配置和 Windows 图标
├── ui/                  界面、样式、脚本和插画
├── docs/                协议文档和界面截图
├── scripts/             前端测试和可选的 Cargo 镜像配置
├── build-release.ps1    发布版构建脚本
├── start-rust.cmd       本地启动脚本
├── CHANGELOG.md         更新日志
└── README.md
```

## 版本

启动时和手动检查时，应用优先查询 GitHub API。若接口限流或无法访问，会尝试从[官方发布页](https://github.com/eat-bnanana/Osbridge-win/releases/latest)获取最新正式版。发现新版或检测失败时，可在「设置」中点击「前往下载」。升级时请从系统托盘退出旧版，解压新包并替换原来的 `Osbridge.exe`，设置和记录会保留。

## 许可

本仓库目前未附加开源许可证。如需二次分发或修改后再发布，请先与仓库作者确认。
