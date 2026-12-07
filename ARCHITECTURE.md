# Architecture & Data Flow — ØPΞN VΛULT

This document describes the modular architecture, security boundaries, memory/storage model, and end-to-end data flows of **ØPΞN VΛULT** (`v0.3.0+`), built in **Rust 2024 + Iced 0.14** with `#![forbid(unsafe_code)]`, zero `.unwrap()` in production code, and every source file strictly under 200 lines.

---

## 1. Workspace Overview

```mermaid
flowchart TB
    subgraph App["openvault-app (Native Iced 0.14 UI)"]
        Root["OpenVaultApp (8 encapsulated fields)"]
        Shell["ShellState (nav, fullscreen, VHS)"]
        Catalog["CatalogState + MovieStore (normalized HashMap)"]
        Downloads["DownloadsState (DownloadManager snapshot)"]
        Playback["PlaybackState (VideoBackend controller)"]
        ImgStore["ImageStore (Semaphore + Bytes handles)"]
        Views["Stateless Views (Home, Search, Detail, VHS, Downloads, Player, Settings)"]
        Tasks["Async Task Bridges (tasks, tasks_downloads, tasks_stream)"]
    end

    subgraph Core["openvault-core (Pure Rust Domain & Infrastructure)"]
        Ports["Ports & Services (AppServices, LibraryStore, VideoBackend)"]
        Providers["Providers (Shared SSRF-safe reqwest 0.13, TMDB, YTS)"]
        Torrent["Torrent Engine (Shared librqbit Session, 2-phase list_only, axum LocalStreamServer)"]
        Subs["Subtitles Engine (scraper yts-subs, OpenSubtitles v3, isolang, zip 9.9)"]
        Player["Player & IPC (MpvSession, Unix JSON IPC, MpvVideoBackend)"]
        Storage["Storage & Cache (SessionDir 0o700, atomic_write 0o600, lru Bytes ImageCache)"]
    end

    Root --> Shell & Catalog & Downloads & Playback & ImgStore
    Root --> Views
    Tasks --> Providers & Torrent & Subs & Player
    Root --> Ports
    Ports --> Storage & Player & Providers
```

### Design Rules
- **Crate-first simplicity:** Hand-rolled parsers, HTTP servers, encoders, and caches are avoided in favor of audited pure-Rust crates (`reqwest 0.13` with `rustls`, `axum` + `tower-http` + `mime_guess`, `librqbit 9`, `scraper`, `isolang`, `lru`, `bytes`, `url`, `percent-encoding`, `getrandom`, `hex`, `subtle`, `tempfile`, `unicode-normalization`, `opener`).
- **Strict encapsulation:** `OpenVaultApp` delegates domain state to private-field controllers (`ShellState`, `CatalogState`, `DownloadsState`, `PlaybackState`, `ImageStore`).
- **Normalized entities:** `MovieStore` stores each `Movie` once in `HashMap<String, Movie>`, referenced by ID lists (`trending_ids`, `top_rated_ids`, `search_ids`).
- **Production purity:** `openvault_core::mock` is gated behind `#[cfg(any(test, feature = "mock"))]` and never ships in production binaries.

---

## 2. Module Map

### `crates/core/src/`
| Module | Responsibility |
|---|---|
| `models/` | Domain entities (`Movie`, `TorrentSource`, `DownloadItem`, `WatchProgress`, `SubtitleTrack`, `SearchFilter`). |
| `ports.rs`, `services.rs` | Trait boundaries (`LibraryStore`, `VideoBackend`, `MpvVideoBackend`, `AppServices` holding `library` + shared `HttpClient`). |
| `storage.rs`, `config.rs`, `store.rs` | Cross-platform paths (`config_dir`, `data_local_dir`, `cache_dir`, `runtime_dir`), `0o700` `SessionDir`, crash-safe `atomic_write` (`tempfile::NamedTempFile::persist`), `0o600` `FileSecretStore`, and `JsonLibraryStore`. |
| `cache.rs` | `lru::LruCache<String, Bytes>` RAM cache, `300x450` WebP persistent VHS cover encoding, and pure `extract_palette`. |
| `providers/` | Shared SSRF-safe `build_http_client()` (`PublicOnlyDnsResolver` + HTTPS-only), `fetch_image_bytes` host allowlist, `TmdbClient` (`w342` list cards / `w500` detail / `w1280` backdrops, `unicode-normalization` genres), and `YtsClient`. |
| `torrent/` | Single shared tuned `TorrentEngine` (`librqbit::Session` with `disable_upload`, `peer_limit: 64`, `fastresume`), 2-phase `list_only` -> `only_files`, `EphemeralStream` in `cache_dir`, `DownloadManager` with quota & resume, and `axum` `LocalStreamServer` (`127.0.0.1`, HTTP keep-alive, `ConstantTimeEq` Bearer auth). |
| `subtitles/` | Strict config-driven dispatch (`yts-subs.com` via `scraper` + format/rating ranking, or `OpenSubtitles v3` via `videoHash` + `videoSize`), `isolang` ISO 639-1 mapping across all available languages (concurrent `JoinSet` bounded to 8), and hardened `.zip`/Windows-1252 decoding (`decode.rs`). |
| `player/` | `MpvSession` (`--hwdec=auto-safe`, `--idle=once`, `"--"` end-of-options, no token in `cmdline`), JSON IPC commands (`loadfile`, `http-header-fields`, `pause`, `seek`, `sid`, `time-pos`/`duration`), and symlink-safe `.ov-subs/` scanner. |

### `crates/app/src/`
| Module | Responsibility |
|---|---|
| `app.rs`, `app_view.rs`, `app_actions.rs` | Iced `boot`/`update`/`subscription`/`view` wiring and cross-controller orchestration. |
| `shell.rs` | Navigation history, sidebar toggle, fullscreen (`F11`), VHS selection, and status notices. |
| `app_catalog.rs`, `movie_store.rs` | TMDB catalog loading, 250 ms debounced abortable search, pagination, detail enrichment, and normalized `MovieStore`. |
| `app_downloads.rs`, `tasks_downloads.rs` | `DownloadManager` lifecycle, 1 s polling while active, RAM/seeding release on completion, and multi-language subtitle download. |
| `app_player.rs`, `tasks_stream.rs` | `PlaybackState` driven through `Arc<dyn VideoBackend>`, offline-first launch, instant ephemeral streaming, 2 s IPC progress polling, 30 s throttled `library.json` persistence, and `opener` fallback. |
| `image_store.rs` | Shared `HttpClient` + `Semaphore(10)` image fetcher, zero-copy `Bytes` -> `image::Handle`, and off-UI-thread `extract_palette`. |
| `views/`, `components/`, `theme/` | Stateless Iced 0.14 views, `LazyLock`-cached Lucide SVG icons, and dark-cinema theme tokens. |

---

## 3. Core Data Flows

### 3.1 Catalog Browsing & Image Pipeline
```mermaid
sequenceDiagram
    participant UI as OpenVaultApp / CatalogState
    participant HTTP as Shared HttpClient (reqwest 0.13)
    participant TMDB as TMDB API & image.tmdb.org
    participant Cache as ImageStore + lru Bytes Cache

    UI->>HTTP: fetch_catalog / debounced search (250ms abortable)
    HTTP->>TMDB: HTTPS + PublicOnlyDnsResolver
    TMDB-->>UI: Movie list (w342 posters, w1280 backdrops)
    UI->>UI: MovieStore.set_catalog() (single entity map)
    UI->>Cache: enqueue_movies()
    Cache->>HTTP: Semaphore(10) bounded HTTP/2 fetches
    HTTP-->>Cache: zero-copy Bytes + off-thread extract_palette()
    Cache-->>UI: Message::ImageLoaded (Bytes -> iced::image::Handle)
```

### 3.2 Instant Ephemeral Streaming & `mpv` IPC
```mermaid
sequenceDiagram
    participant User as User (Home / Detail / VHS)
    participant Play as PlaybackState
    participant Engine as Shared TorrentEngine (librqbit)
    participant Server as axum LocalStreamServer (127.0.0.1)
    participant Subs as Subtitles (yts-subs / OpenSubtitles)
    participant MPV as mpv (0o700 IPC Socket)
    participant Lib as JsonLibraryStore

    User->>Play: Click Play
    alt Downloaded locally
        Play->>MPV: Launch local file (-- + canonical .ov-subs/*.srt)
    else Instant Ephemeral Stream
        Play->>Engine: 2-phase add (list_only -> only_files[video]) in cache_dir
        Engine-->>Server: ManagedTorrent::stream(video_idx)
        Play->>Subs: Download ALL format-matched languages (max 8 concurrent) -> .ov-subs/
        Play->>MPV: Launch mpv --idle=once --input-ipc-server=<0o700 sock>
        MPV->>MPV: IPC set http-header-fields (Bearer token) + loadfile /stream
        MPV->>Server: HTTP/1.1 Keep-Alive Range requests (206 Partial Content)
    end
    loop Every 2s while playing
        Play->>MPV: IPC get_property time-pos / duration
        Play->>Lib: upsert_progress_in_memory() (flush to disk every 30s + pause/stop)
    end
    User->>Play: Stop / Close mpv
    Play->>Lib: atomic flush library.json
    Play->>Engine: EphemeralStream::stop() (remove torrent & delete cache_dir stream)
```

### 3.3 Persistent Storage Layout
| Data | Location | Lifecycle & Permissions |
|---|---|---|
| Config (`config.json`) | `dirs::config_dir()/open-vault/` | Persistent, atomic write |
| API Keys (`secrets.json`) | `dirs::config_dir()/open-vault/` | Persistent, atomic write, `0o600` on Unix |
| Library (`library.json`) | `dirs::data_local_dir()/open-vault/` | Persistent (VHS favorites + Continue Watching), atomic write |
| VHS Covers (`*.webp`) | `dirs::data_local_dir()/open-vault/vhs-cache/` | Persistent `300x450` WebP, deleted on unfavorite |
| Offline Movies | User-configured `downloads_dir/<movie_id>/` | Persistent, 50 GB quota, `fastresume`, `.ov-subs/`, `safe_delete_download_dir` |
| Ephemeral Streams | `dirs::cache_dir()/open-vault/streams/` | Real disk (never `/tmp` `tmpfs`), wiped on stop & startup |
| Runtime IPC Sockets | `dirs::runtime_dir()` / `tempfile::TempDir` | `0o700`, wiped automatically on `Drop` |

---

## 4. Security Boundaries

1. **Network / SSRF:** Every outbound HTTP request shares `PublicOnlyDnsResolver` (blocking loopback, RFC1918, link-local `169.254.0.0/16`, CGNAT, and multicast) with `https_only(true)`. Image downloads enforce a strict host allowlist (`image.tmdb.org` + configured catalog host). TMDB/IMDb IDs are validated (`^\d+$` / `^tt\d{7,10}$`) before URL interpolation.
2. **Torrent Isolation:** `TorrentEngine` uses 2-phase `list_only` -> `only_files` so unselected files in multi-file torrents are never created or preallocated. App-downloaded subtitles live exclusively inside `.ov-subs/` and are scanned without following symlinks (`DirEntry::file_type()`).
3. **Local Streamer & `mpv`:** `LocalStreamServer` binds strictly to `127.0.0.1:0`, authenticates with a 128-bit `getrandom` token compared via `subtle::ConstantTimeEq`, caps concurrency (16), and enforces request timeouts. `mpv` receives the stream URL and `Authorization: Bearer` header over a `0o700` Unix IPC socket (never in `cmdline`), uses `"--"` before local targets, and Windows/fallback playback uses `opener` instead of shell invocation.
4. **Archive & Disk Safety:** Subtitle `.zip` extraction enforces compressed/inflated size ceilings (Zip Bomb) and rejects traversal/absolute paths (Zip Slip). Deletion uses canonical containment (`safe_delete_download_dir`).

---

## 5. Guide for Upcoming Changes (Embedded Video Player)

The refactor specifically prepares **ØPΞN VΛULT** for rendering video directly inside the Iced window, subject to two strict non-negotiable requirements learned from 4K 10-bit HEVC testing:

1. **Mandatory GPU Hardware Decoding & Zero-Copy Rendering:**
   - **Do NOT** use CPU `videoconvert`/`videoscale` pipelines or per-frame RAM copies on the UI thread (e.g., `gstreamer_iced`'s software `AppSink` + blocking UI loop freezes 4K 10-bit HEVC playback).
   - Any embedded `VideoBackend` implementation (`crates/core/src/ports.rs`) MUST decode via GPU hardware acceleration (VA-API / NVDEC / VideoToolbox / D3D11VA — e.g., `libmpv` OpenGL/Vulkan render API into a `wgpu` texture) with zero blocking calls on Iced's UI thread.
2. **Unified Subtitle Selector (Embedded `.mkv` First, External `.srt` Second, All Available):**
   - The player dropdown must expose **every** available track with its source clearly labeled, ordered by:
     1. **Embedded container tracks (`.mkv`) first** (frame-accurate sync guaranteed), prioritizing Spanish → English → remaining languages.
     2. **External `.ov-subs/*.srt` tracks second** (all downloaded languages from `yts-subs.com` / `OpenSubtitles`), so the user can compare quality and pick the best translation.
     3. **Off ("Desactivados")** disabling both internal and external tracks cleanly (never rendering duplicate captions).
- `PlaybackState` (`crates/app/src/app_player.rs`) and `views/player.rs` already operate solely through `Arc<dyn VideoBackend>` (play/pause, relative seek, subtitle track selection, progress polling, and lifecycle cleanup) — swapping `MpvVideoBackend` for a GPU-accelerated embedded backend requires zero changes to catalog, downloads, subtitles, or library persistence.
