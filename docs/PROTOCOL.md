# Osbridge 局域网协议 v1

本文说明 Windows 1.5.3对 `osbridge-lan-v1` 的实现。与 1.5.1 相比，端口和消息格式保持不变，新增取消与超时处理，并调整了设备发现和聊天发送方式。另见 [Windows 1.5.1 协议](https://github.com/eat-bnanana/Osbridge-win/blob/v1.5.1/docs/PROTOCOL.md) 和 [macOS 版协议](https://github.com/eat-bnanana/Osbridge/blob/main/docs/PROTOCOL.md)。

| 用途 | 默认端口 | 消息或接口 | 成功响应 |
| --- | --- | --- | --- |
| 发现设备 | UDP 48922 | `osbridge:hello` 广播 | 无需应答 |
| 发送文件和剪贴板内容 | TCP 48921 | `POST /api/inbox` | HTTP 201 |
| 发送聊天消息 | TCP 48921 | `POST /api/chat` | HTTP 200 |

## 发现设备

Windows 客户端启动时发送广播，之后约每 3 秒发送一次。手动重新扫描或成功保存本机名称时也会立即广播。每份数据报使用 UTF-8 编码的 JSON，长度应控制在 8192 字节以内。

[设备发现逻辑](../src-tauri/src/discovery.rs) 优先使用具有私有 IPv4 地址的局域网网卡，跳过常见 VPN、隧道和虚拟网卡。若没有合适的普通网卡，仍可使用外部 Hyper-V 交换机等桥接接口。发送端分别绑定所选网卡的地址，向 `255.255.255.255` 和可用的子网广播地址发送报文。

```json
{
  "type": "osbridge:hello",
  "id": "device-1",
  "name": "Windows PC",
  "host": "192.168.1.18",
  "port": 48921,
  "platform": "windows",
  "at": 1800000000000
}
```

- `id` 是设备的稳定标识。Windows 首次运行时生成 UUID，后续复用。接收端忽略空 ID 和本机 ID，按设备 ID 更新列表。
- `name` 是显示名称，改名时保留原有设备 ID。`platform` 在 Windows 上为 `windows`，在 macOS 上为 `darwin`。
- 连接对端时，Windows 使用收到数据报的源 IP 和报文中的 HTTP 端口 `port`。`host` 仅作参考。`port` 可以是整数或十进制字符串，缺失或超出 1 至 65535 时使用 `48921`。
- `at` 是 Unix 时间戳，单位为毫秒。在线状态以本机最近收到广播的时间计算，满 12 秒标记离线，满 24 秒从列表移除。

为兼容其他客户端，接收端允许 UTF-8 BOM，兼容 `Id`、`Name`、`Port` 和 `Platform`。字段名 `type` 使用小写，其值可为 `osbridge:hello`、`hello` 或 `osbridge-hello`，忽略 ASCII 大小写。

## 传输文件

每个文件使用一次 HTTP/1.1 请求。请求体直接写入原始文件内容。下例的正文是 5 个 ASCII 字节 `hello`，末尾不附加换行。

```http
POST /api/inbox HTTP/1.1
Host: 192.168.1.20:48921
Content-Type: application/octet-stream
Content-Length: 5
X-File-Name: notes%2Etxt
X-Sender: Windows%20PC
X-Sender-Id: device-1
Connection: close

hello
```

### 请求头与编码

收件接口要求以下四个请求头。HTTP 头名称不区分大小写。

| 请求头 | 取值 |
| --- | --- |
| `Content-Length` | 十进制字节数。发送前确定长度，不使用分块传输 |
| `X-File-Name` | 仅含文件名，按 UTF-8 字节进行百分号编码 |
| `X-Sender` | 发送端的设备显示名称，同样使用百分号编码 |
| `X-Sender-Id` | 与发现报文中的 `id` 一致的设备标识，直接写入 |

Windows 发送端只保留 ASCII 字母和数字，其余字节编码成 `%HH`。例如 `项目 A.txt` 编码为 `%E9%A1%B9%E7%9B%AE%20A%2Etxt`。空格使用 `%20`，接收端将 `+` 视为字面字符。

### 保存与确认

1. 接收端解码文件名，将反斜杠统一为正斜杠，取最后一段并去除首尾空白。拒绝空文件名、`.`、`..`、控制字符以及含有 `:`、`<`、`>`、`"`、`|`、`?` 或 `*` 的名称。
2. 将正文写入接收目录的 `.osbridge-*.part` 临时文件，核对写入字节数后再提示用户确认。拒绝、超时或确认前检测到发送端断开连接时会清理临时文件。
3. 默认逐个确认。若开启自动接收，且 `X-Sender-Id` 对应最近 12 秒内发现的在线设备，则自动保存。同名文件默认保留两份，例如 `notes (1).txt`。手动确认时也可选择覆盖。
4. 重命名成功后返回 HTTP 201，响应中的 `name` 是实际保存的文件名，`size` 是字节数。

```json
{"ok":true,"name":"notes.txt","size":5}
```

Windows 按队列逐个发送。显式选择的点号开头文件可以发送，递归展开文件夹时跳过点号开头的条目和符号链接。单个源文件无法打开时记录失败并继续发送后续文件。协议不保留目录层级，暂不支持断点续传。Windows 发送端兼容 HTTP 200 和 201，读取完整的响应头后即可判断结果，无需等待对方关闭连接。

### 超时与取消

以下时限适用于 Windows 1.5.3，详见 [文件发送实现](../src-tauri/src/transfer.rs) 和 [接收服务](../src-tauri/src/inbox.rs)。

| 阶段 | 时限 | 计时方式 |
| --- | --- | --- |
| 建立 TCP 连接 | 5 秒 | 从发起连接开始 |
| 写入请求头或文件内容 | 30 秒 | 每次写入有进展后重新计时，大文件的总传输时间可以超过 30 秒 |
| 读取请求头或文件内容 | 30 秒 | 接收端要求在时限内读完请求头，随后每次等待下一段文件内容也有独立时限 |
| 等待用户确认接收 | 60 秒 | 接收端收齐文件并发出确认请求后开始 |
| 等待接收端响应 | 65 秒 | 发送端写完文件后开始，包括对方确认所需时间 |

每个待确认文件独立计时。Windows 接收端在用户拒绝时返回 HTTP 403 和 `{"ok":false,"error":"rejected"}`。确认超时也返回 HTTP 403，正文为 `{"ok":false,"error":"timeout"}`，并附加响应头 `X-Osbridge-Reason: timeout`。为兼容未提供该响应头的客户端，Windows 发送端等待至少 60 秒后收到 403 也会按确认超时处理。

发送端写完请求体后应保持连接，等收到响应再关闭。提前关闭 TCP 写入端可能被接收端视为取消发送。取消发送会关闭当前文件的 TCP 连接，不另发取消请求。接收端若在等待确认时检测到连接断开，会关闭确认窗口并清理临时文件。

取消或等待确认超时会停止本批次后续文件的发送。已保存的文件不会撤回，若连接在响应到达前中断，重试前请先核对对方是否已保存文件。

## 发送剪贴板

剪贴板复用 `POST /api/inbox`。用户选择目标设备并触发发送后，Windows 会重新读取剪贴板，依次优先选用下表中可用的格式。

| Windows 剪贴板内容 | 发出的文件 |
| --- | --- |
| 文件列表 `CF_HDROP` | 直接发送原文件。目录展开为文件队列，递归时跳过以点开头的项目 |
| `application/pdf`、`Portable Document Format` 或 `PDF` | 将原始字节保存为 `.pdf` |
| 位图 `CF_DIBV5` 或 `CF_DIB` | 补齐 BMP 文件头并保存为 `.bmp` |
| 文本 `CF_UNICODETEXT` | 将 UTF-16 文本转换为 UTF-8 并保存为 `.txt` |

生成的文件保存在发送端的 `%APPDATA%\Osbridge\Clipboard` 目录。接收端按普通文件处理，沿用接收确认与同名文件规则。空白文本、空剪贴板或不支持的内容不会发出请求。

## 聊天室

发送端为一条消息生成唯一 ID，并将同一份 UTF-8 JSON 并行发送给当前在线设备。下例的正文为单行 JSON，共 124 字节，末尾不附加换行。

```http
POST /api/chat HTTP/1.1
Host: 192.168.1.20:48921
Content-Type: application/json
Content-Length: 124
X-Sender: Windows%20PC
X-Sender-Id: device-1

{"type":"osbridge:chat","id":"message-1","senderId":"device-1","senderName":"Windows PC","text":"你好","at":1800000000000}
```

- 正文须包含示例中的六个字段，采用相同的大小写。`type` 为 `osbridge:chat`，接收端也接受 `chat`。`at` 为 Unix 毫秒时间戳。
- `id` 和 `senderId` 不得为空。`senderId` 必须与 `X-Sender-Id` 一致，且不能是接收设备自己的 ID。`senderName` 直接使用 JSON 字符串，若为空白则使用解码后的 `X-Sender`。
- 文本去除首尾空白后须为 1 至 4000 个 Unicode 标量值。整个 JSON 正文编码后不得超过 16 KiB（16384 字节），须以实际字节数设置 `Content-Length`。
- Windows 在本机保留最近 500 条聊天记录，按记录中的消息 `id` 去重。首次接收和重复接收都返回 HTTP 200，重复消息不会再次显示或触发通知。

```json
{"ok":true,"id":"message-1"}
```

[Windows 聊天发送端](../src-tauri/src/chat.rs) 直接连接设备，禁用代理和 HTTP 重定向。每条消息最多同时发起 32 个请求，单次连接限时 3 秒，整条消息的发送共用 6 秒时限。

- 至少一台设备返回 HTTP 2xx 时，本机将消息标为已发送。若只有部分设备返回成功，会额外提示部分送达。此状态无法确认成员是否已读。
- 若全部设备返回 HTTP 404，提示对方版本不支持聊天室。其他无成功响应的情况提示发送失败。
- 应用重启时，上次仍处于「发送中」的本机消息会标为发送失败。

## 错误响应

接口返回 UTF-8 JSON，错误响应示例为 `{"ok":false,"error":"rejected"}`。

| HTTP 状态码 | 常见原因 |
| --- | --- |
| 400 | 缺少请求头、长度错误、正文不完整、文件名或聊天消息无效 |
| 403 | 用户拒绝接收或确认超时 |
| 404 | 使用了其他方法或未定义的路径 |
| 408 | 等待下一段文件内容或读取聊天正文超时 |
| 413 | 聊天 JSON 正文超过 16 KiB |
| 500 | 设置不可用，或无法创建接收目录、写入临时文件或保存文件 |

## 网络与安全

Windows 当前使用 IPv4 监听 UDP 和 HTTP。设备发现接受私有地址和本机回环地址，排除仅匹配已忽略网卡子网的来源。HTTP 服务仅处理来自私有地址、链路本地地址或本机回环的请求。请仅在可信的专用网络中允许防火墙访问上述端口。

协议采用明文广播和 HTTP 传输。设备名称和 ID 由发送端自行声明，无法证明发送方身份。请谨慎启用自动接收，打开文件前核对来源和文件类型。聊天消息会发往所有在线设备，发送剪贴板内容前请确认当前内容和目标设备。
