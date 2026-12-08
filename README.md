# Mediaend

自托管的私人音乐流媒体 PWA。Rust 单体后端 + Vue 3 前端，直接读取服务器上的音乐目录，按需调用 ffmpeg 转码，支持歌词随播放滚动。移动端优先，日间/夜间模式，Docker 一键部署，内存控制在 1 GB 以内。

## 特性

- **多格式音乐库**：递归扫描音乐目录，读取 ffprobe 元数据、内嵌封面和文件夹封面。
- **按需转码**：浏览器原生支持的格式直接流式播放；WMA、APE、ALAC、AIFF、DSD 等自动转成 MP3 并缓存，支持 HTTP Range 拖动进度。
- **断点回退**：前端直接播放失败时，会自动切换为转码流重试，并保留当前播放位置。
- **滚动歌词**：读取同名 `.lrc` 或内嵌歌词，高亮当前行、平滑滚动、点击歌词跳转；支持偏移量、双语同时刻合并、增强型 LRC，以及 UTF-8 / UTF-16 / GB18030 编码。
- **完整播放体验**：播放队列、随机/循环模式、音量记忆、Media Session 锁屏控制、恢复上次播放。
- **PWA**：可安装到主屏幕，Service Worker 缓存应用外壳、封面和歌词，离线也能打开界面。
- **现代化界面**：移动端优先、玻璃拟态、专辑网格、搜索排序、日间/夜间模式。
- **资源友好**：Tokio 固定 2 个工作线程，最多 2 个并发 ffmpeg，磁盘缓存上限可配，不把音频读进内存。

## 快速开始

需要 Docker 与 Docker Compose v2。

```bash
git clone <repo-url> mediaend
cd mediaend

# 把你的音乐放进来（或修改 .env 里的 MEDIAEND_MUSIC_DIR 指向已有目录）
mkdir -p music
cp -r ~/Music/* music/

cp .env.example .env    # 可选：调整端口、缓存大小、时区
docker compose up -d --build
```

打开 `http://localhost:8080`。首次启动会在后台扫描音乐库，规模较大时需要一点时间，页面顶部会显示扫描状态。

> 音乐目录以只读方式挂载到容器的 `/music`；`/data` 使用命名卷，保存元数据缓存、转码缓存和封面缓存，删除该卷不会影响音乐文件。

### 使用已有音乐目录

```bash
# .env
MEDIAEND_MUSIC_DIR=/mnt/nas/Music
MEDIAEND_PORT=8080
```

```bash
docker compose up -d --build
```

### 安装为 PWA

用浏览器打开页面后选择“安装应用”。注意：Service Worker 与安装能力要求 **HTTPS**（`localhost` 例外）。通过域名或局域网 IP 访问时，请在前面放一个带 TLS 的反向代理。

## 目录结构

```
.
├── src/                 # Rust 后端（axum）
│   ├── api.rs           # REST API
│   ├── library.rs       # 扫描、元数据、缓存
│   ├── lyrics.rs        # LRC 解析
│   ├── media.rs         # ffmpeg 转码 / 封面缓存 / 磁盘淘汰
│   └── http.rs          # Range 文件响应
├── frontend/            # Vue 3 + Vite + PWA
│   └── src/
│       ├── components/  # 音乐库、播放器、正在播放、歌词
│       ├── stores/      # 播放器 / 音乐库状态
│       └── styles/      # 设计变量与全局样式
├── Dockerfile
├── docker-compose.yml
└── .env.example
```

## 配置

Docker Compose 常用变量（写在 `.env`）：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MEDIAEND_MUSIC_DIR` | `./music` | 宿主机音乐目录，挂载为容器内 `/music`（只读） |
| `MEDIAEND_PORT` | `8080` | 宿主机访问端口 |
| `MEDIAEND_CACHE_MAX_MB` | `4096` | 转码/封面磁盘缓存上限（MB），超出后按最旧文件淘汰 |
| `MEDIAEND_TRANSCODE_BITRATE` | `192` | 转码 MP3 码率（64–320 kbps） |
| `TZ` | `Asia/Shanghai` | 容器时区 |
| `RUST_LOG` | `mediaend=info` | 日志级别 |

后端还支持以下环境变量（Dockerfile / 本地运行均可）：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MEDIAEND_DATA_DIR` | `./data` | 元数据、缓存根目录 |
| `MEDIAEND_CACHE_DIR` | `$DATA_DIR/cache` | 转码/封面缓存目录 |
| `MEDIAEND_STATIC_DIR` | `./frontend/dist` | 前端构建产物目录 |
| `MEDIAEND_THREADS` | `2` | Tokio 工作线程数 |
| `MEDIAEND_TRANSCODE_JOBS` | `2` | 并发转码任务数 |
| `MEDIAEND_SCAN_JOBS` | `4` | 并发 ffprobe 扫描数 |
| `MEDIAEND_FFMPEG` | `ffmpeg` | ffmpeg 可执行文件路径 |
| `MEDIAEND_FFPROBE` | `ffprobe` | ffprobe 可执行文件路径 |

## 歌词

把歌词文件放在音频旁边，文件名相同、扩展名为 `.lrc`：

```
Music/
└── Artist/
    └── Album/
        ├── 01 - Song.flac
        └── 01 - Song.lrc
```

支持标准 LRC：

```lrc
[ti:Song]
[ar:Artist]
[offset:+100]
[00:01.00]第一句
[00:12.50][00:20.00]副歌（一行多个时间戳）
[00:24.00]<00:24.00>增强型 <00:24.50>行内时间
```

- `[offset:±毫秒]` 会应用到所有行。
- 双语歌词中相同时间戳的两行会合并显示。
- 文件编码自动识别 UTF-8、带 BOM 的 UTF-16，以及 GB18030（常见中文 LRC）。
- 没有 `.lrc` 时会回退到音频内嵌歌词：带时间戳则滚动，否则作为纯文本展示。
- 歌词文件上限 2 MB。

## 格式与转码

直接播放（原文件不改动、支持 Range 拖动）：

- MP3
- M4A / MP4（AAC）
- FLAC
- WAV（PCM）
- OGG / OPUS / WebM（取决于浏览器）

其余格式（WMA、APE、ALAC、AIFF、DSD/DSF/DFF、AC3、DTS、TTA、WavPack、MKA、裸 AAC 等）在第一次播放时由 ffmpeg 转成 44.1 kHz 立体声 MP3（默认 192 kbps），写入 `/data/cache/transcode` 后通过 Range 提供。同一个文件再次播放直接读缓存。

- 若某个“理论支持”的格式在浏览器中实际解码失败，前端会自动以 `?force=transcode` 重新请求，并从原位置继续。
- 缓存文件名包含源文件修改时间，音乐文件更新后会自动生成新缓存。
- 缓存总大小超过 `MEDIAEND_CACHE_MAX_MB` 时，按最后访问时间淘汰最旧文件。
- 提取的封面缓存在 `/data/cache/covers`；也支持同目录的 `cover.jpg`、`folder.jpg`、`front.jpg`、`album.jpg`（含 `.png` / `.webp`）。

## 本地开发

依赖：Rust 1.80+、Node.js 20.19+、ffmpeg（包含 ffprobe）。

```bash
# 终端 1：后端（默认 http://localhost:8080）
cargo run

# 终端 2：前端（http://localhost:5173，/api 已代理到 8080）
cd frontend
npm install
npm run dev
```

准备好音乐目录后可指定路径：

```bash
MEDIAEND_MUSIC_DIR="$PWD/music" \
MEDIAEND_DATA_DIR="$PWD/data" \
MEDIAEND_STATIC_DIR="$PWD/frontend/dist" \
cargo run
```

生产构建与本地单体运行：

```bash
cd frontend && npm ci && npm run build && cd ..
cargo build --release
MEDIAEND_MUSIC_DIR="$PWD/music" ./target/release/mediaend
```

Rust 单元测试：

```bash
cargo test
```

## API

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/health` | 健康检查 |
| `GET` | `/api/status` | 扫描状态、曲目数、启动时间 |
| `GET` | `/api/library` | 音乐库与统计 |
| `POST` | `/api/scan` | 触发后台重新扫描 |
| `GET` | `/api/tracks/:id/stream` | 音频流（支持 `Range`；`?force=transcode` 强制转码） |
| `GET` | `/api/tracks/:id/cover` | 封面（`?v=mtime` 用于缓存失效） |
| `GET` | `/api/tracks/:id/lyrics` | 解析后的歌词 JSON |

`:id` 是相对路径的 URL-safe Base64，只能映射到已经扫描到的文件，不接受任意文件路径。

## 资源与 1 GB 限制

- Tokio 默认只开 **2 个工作线程**（`MEDIAEND_THREADS`）。
- 最多 **2 个并发 ffmpeg**（`MEDIAEND_TRANSCODE_JOBS`），每个转码进程内存占用很小。
- 音频通过 `ReaderStream` 从磁盘流式返回，支持 Range，不会整首读入内存。
- 元数据以 JSON 缓存，启动时先展示缓存再后台增量扫描。
- 转码缓存是**磁盘**缓存，默认 4 GB，不占内存。
- `docker-compose.yml` 已设置 `mem_limit: 1g`、`cpus: 2.0`。

在常见的小型音乐库与 2 并发转码下，后端常驻内存远低于 1 GB。

## 反向代理与安全

Mediaend 本身**没有内置登录认证**，请勿直接暴露到公网。推荐放在反向代理认证或 VPN 后面，例如 Caddy：

```caddyfile
music.example.com {
    basic_auth {
        alice $2a$14$REPLACE_WITH_CADDY_HASH
    }
    reverse_proxy 127.0.0.1:8080
}
```

生成密码哈希：`caddy hash-password`。也可以使用 Tailscale、WireGuard 等只允许私人网络访问。

容器以非 root 用户 `10001:10001` 运行。默认使用命名卷因此无需处理权限；如果将 `/data` 改成宿主机目录挂载，请先：

```bash
sudo mkdir -p ./data
sudo chown -R 10001:10001 ./data
```

## 故障排查

**页面能打开但没有歌**  
确认音乐目录挂载正确，且扩展名在支持列表内；点右上角刷新按钮重新扫描，并查看 `docker compose logs -f mediaend`。

**提示转码失败**  
确认容器内存在 ffmpeg：`docker compose exec mediaend ffmpeg -version`。本地运行请安装 ffmpeg 并确保在 `PATH` 中。

**PWA 无法安装 / 无法离线**  
Service Worker 需要 HTTPS 或 `localhost`。局域网 IP 的 http 访问不具备安装条件。

**扫描很慢**  
首次扫描需要为每个文件执行一次 ffprobe；之后按文件大小与修改时间增量复用缓存。可适当调高 `MEDIAEND_SCAN_JOBS`，但会占用更多 CPU。

**封面不显示**  
确认音频内嵌了封面，或同目录存在 `cover.jpg` / `folder.jpg` 等文件；也可尝试删除 `/data/cache/covers` 后刷新。

## License

[MIT](./LICENSE)
