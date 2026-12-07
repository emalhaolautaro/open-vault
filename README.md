# ØPΞN VΛULT

**ØPΞN VΛULT** is a native, lightweight, cross-platform desktop cinema client built with **Rust + Iced** — no Electron, no Chromium, no JavaScript/TypeScript.

Built from scratch as a ground-up rewrite of an earlier Electron prototype, ØPΞN VΛULT prioritizes native performance, a restrained dark aesthetic with its own identity, and strict control over memory, temporary files, and privacy.

---

## Key Features (v0.3.0)

- **Live TMDB Catalog (`es-AR`):** Trending, Top Rated, live search, discover across all 19 official TMDB genres, pagination, and full movie metadata.
- **Instant Ephemeral Torrent Streaming (`librqbit` + `axum`):** Click Play from Home, Detail, or your VHS Shelf to stream immediately via a hardened loopback-only `LocalStreamServer` (`127.0.0.1`, HTTP/1.1 keep-alive, `ConstantTimeEq` Bearer auth, `206` Range). Two-phase `list_only` -> `only_files` prevents preallocating extra torrent files; temporary stream data lives on real disk under `cache_dir/open-vault/streams` (never `/tmp` `tmpfs` RAM) and is wiped automatically on stop and startup.
- **Offline Downloads & Disk Control:** Single shared tuned `librqbit` session (`disable_upload`, `fastresume`, `peer_limit: 64`) with live progress, speed, ETA, pause/resume, preserved incomplete downloads across restarts, 50 GB quota enforcement, automatic RAM release on completion, offline-first playback, and real disk deletion (`safe_delete_download_dir`).
- **Hardware-Accelerated `mpv` Playback + Auto *Continue Watching*:** Launches `mpv` with `--hwdec=auto-safe`, `0o700` runtime IPC socket (`loadfile` + `Authorization: Bearer` hidden from `cmdline`), real pause/seek/subtitle IPC controls via the `VideoBackend` trait, and 30 s throttled atomic `library.json` persistence.
- **Hardened Multi-Language Subtitles:** Downloads format- and rating-matched subtitles for **all available languages** concurrently (via `scraper`, `isolang`, and `zip 9.9`) into isolated `.ov-subs/` folders from `yts-subs.com` (default) or `OpenSubtitles v3` (`videoHash` + `videoSize`), with Zip Bomb, Zip Slip, symlink, and SSRF guards plus UTF-8 / Windows-1252 normalization. Provider URLs are strictly config-driven (`config.json` / in-app Settings) with zero hidden fallbacks.
- **Tactile VHS Shelf (Favorites):** Horizontal scrollable shelf displaying pure original cover art when pulled out and title-only spines tinted from poster colors.

---

## Design & Architecture Principles

- **Independent software aesthetic:** dominated by deep blue-black (`#0B0B0F`), with deep violet surfaces (`#1A0F2E`), lavender-gray secondary typography (`#A0A0B8`), and electric violet (`#8A2BE2`) reserved strictly for primary actions, active indicators, and logo accents.
- **Bounded memory ("close the app and it's gone"):**
  - Single shared SSRF-safe `reqwest 0.13` HTTP/2 client + `Semaphore(10)` image fetching, `w342` grid posters, `lru` + zero-copy `bytes::Bytes` cache, off-UI-thread palette extraction, and `300x450` WebP persistent VHS covers.
  - Ephemeral streams live on real disk (`cache_dir/open-vault/streams`) and `0o700` IPC sockets live in `runtime_dir` / `TempDir`, both wiped automatically on exit and startup.
  - Persistent storage is reserved only for explicit user data: settings, your **VHS Shelf (Favorites)**, *Continue Watching*, and movies you deliberately download for offline viewing (all saved via crash-safe atomic writes).
- **Decoupled providers (Dependency Injection):**
  - Catalog browsing, search, genres, Spanish/localized metadata, HD backdrops, and posters come directly from **TMDB**.
  - Torrent and subtitle providers are decoupled by `imdb_id` through configurable URLs in **Settings** (`config.json`), making mirror swaps or future providers drop-in replacements with zero UI changes.
- **Rust safety & integrity:**
  - `#![forbid(unsafe_code)]` enforced workspace-wide.
  - Zero `.unwrap()` calls in production code (`clippy::unwrap_used`).
  - Pure-Rust TLS (`rustls`), with no system OpenSSL dependency across Linux, Windows, and macOS.
  - Every source file under `crates/*/src/` is kept strictly under 200 lines.
  - API keys stored separately from `config.json` in `secrets.json` (`0600` permissions on Unix, behind a `SecretStore` trait ready for native OS keyrings).

---

## Workspace Layout

```text
├── Cargo.toml
├── ARCHITECTURE.md      # System architecture, data flows & security boundaries
├── design/app.op        # UI blueprints & design tokens (OpenPencil)
├── crates/
│   ├── core/            # Domain models, DI ports, storage, cache, TMDB/YTS, librqbit, subtitles, mpv IPC
│   └── app/             # Native Iced 0.14 UI (encapsulated controllers, views, components, theme, SVGs)
└── README.md
```

See [ARCHITECTURE.md](./ARCHITECTURE.md) for the full module map, Mermaid data-flow diagrams, security boundaries, and embedded-player extension guide.

---

## Getting Started

### Prerequisites
- Stable [Rust](https://www.rust-lang.org/) toolchain (`rustc` / `cargo`)
- [`mpv`](https://mpv.io/) installed and available in `PATH` (hardware-accelerated playback + JSON IPC)
- A free [TMDB API Key](https://www.themoviedb.org/settings/api) (entered directly in the in-app **Settings** view — no `.env` editing required)

### Commands
```bash
# Run the desktop app
cargo run -p openvault-app

# Run strict Clippy checks
cargo clippy --workspace --all-targets -- -D warnings

# Run tests
cargo test --workspace

# Audit dependencies for known advisories
cargo audit
```

### Keyboard Shortcuts
- **App:** `F11` — Toggle fullscreen mode.
- **Player (`mpv`):** `Space` play/pause, `←`/`→` seek, `j`/`J` cycle subtitle tracks, `z`/`x` adjust subtitle delay, `f` fullscreen, `q` quit and save progress.

---

## Roadmap & TODO

### Phase 0 — Identity, Cleanup & Design
- [x] **Remove legacy Electron/JS codebase** while preserving full Git history.
- [x] **Define identity & palette:** **ØPΞN VΛULT** (`open-vault`) — dominant blue-black (`#0B0B0F`), deep violet surfaces (`#1A0F2E`), electric violet accents (`#8A2BE2`), and lavender-gray secondary text (`#A0A0B8`).
- [x] **Design core screens in OpenPencil** ([design/app.op](design/app.op)).
- [x] **Scope decisions:** Chromecast deferred to **v2**; **DLNA dropped**.

### Phase 1 — Cargo Workspace, Modular Architecture & Base UI
- [x] **Cargo workspace** (`crates/core` + `crates/app`) with `#![forbid(unsafe_code)]` and `clippy::unwrap_used = "warn"`.
- [x] **Dependency Injection (`crates/core`):** `CatalogProvider`, `LibraryStore`, `DownloadService`, `SubtitleProvider` traits + `AppServices` container with mock implementations and integration tests.
- [x] **Native SVG icons (`iced` `svg` feature):** Lucide MIT SVGs in `crates/app/assets/lucide/` embedded via `include_bytes!` with dynamic palette tinting.
- [x] **Full Iced 0.14 UI:** Borderless collapsible sidebar, full-bleed Home Hero & rails, Search with all 19 official TMDB genres + pagination, Detail banner & quality/subtitle controls, tactile VHS Shelf (Favorites), Continue Watching, Downloads, Settings + live connection test, `F11` fullscreen, unified loading skeletons, and strict `< 200` lines per source file.

### Phase 2 — Live Data, Bounded Memory & Cross-Platform Persistence
- [x] **TMDB primary catalog (`es-AR`):** trending, top rated, search, discover by genre/sort, and on-demand full details (`director`, runtime, `imdb_id`).
- [x] **Torrent source lookup by `imdb_id`:** configurable YTS mirror provider (`https://movies-api.accel.li/api/v2`).
- [x] **Memory & ephemeral session management ("close the app and it's gone"):** `SessionDir` with automatic `Drop` and startup orphan cleanup, bounded in-memory `ImageCache`, and 32×32 dominant palette extractor for VHS spines.
- [x] **Local persistence & secrets:** `JsonLibraryStore` (`library.json`) and `SecretStore` / `FileSecretStore` (`secrets.json` with `0600` permissions on Unix).

### Phase 3 — Streaming, Downloads, Offline Playback & Subtitles
- [x] **Instant torrent streaming (`librqbit`):** Hardened `LocalStreamServer` (`127.0.0.1`-only, session token auth, `HTTP Range` `206`/`416`, zero `CORS: *`) and `EphemeralStream` in `SessionDir` with automatic RAM & temp cleanup on close.
- [x] **Persistent downloads & Offline-first viewing:** Full downloads via `librqbit` (`rust-tls`) with live progress, speed, ETA, pause/resume, automatic RAM/seeding release on completion, `OFFLINE` Detail state, and real disk deletion (`safe_delete_download_dir`).
- [x] **Hardware-accelerated `mpv` playback & IPC (`crates/core/src/player/`):** `MpvSession` (`--hwdec=auto-safe`, `--start` resume, auto `--sub-file`) + live JSON IPC polling saving **Continue Watching** progress automatically.
- [x] **Hardened multi-language subtitle engine:** Concurrent format- and rating-matched downloads across **all available languages** via `yts-subs.com` and `OpenSubtitles v3` (`videoHash` + `videoSize`), with `zip 9.9.0` Zip Bomb / Zip Slip / SSRF protection and UTF-8 / Windows-1252 decoding.
- [ ] **Local `.srt` loading** (file picker / drag & drop).

### Phase 4 — Embedded Player, Polish, Custom Identity & Packaging
- [ ] **Embedded GPU-accelerated in-app video player:** Render video directly inside the ØPΞN VΛULT window using **hardware GPU decoding + zero-copy rendering** (VA-API / NVDEC / VideoToolbox / D3D11VA via `libmpv` render API / `wgpu` — never CPU `videoconvert` or blocking UI loops), with auto-hiding cinema controls.
- [ ] **Unified subtitle selector (`.mkv` embedded + `.srt` external):** Expose **all** available subtitle tracks in a single dropdown — prioritizing **embedded `.mkv` tracks first** (exact sync) followed by **all downloaded `.srt` tracks** for maximum variety, with clean toggle on/off and zero duplicate rendering.
- [ ] **Full in-app player keyboard shortcuts** (`Space`, `←/→`, `↑/↓` volume, `M` mute, `F`/`F11`, `Esc`).
- [ ] **Custom-designed SVG icon set** replacing Lucide.
- [ ] **Native OS keyring (`KeyringSecretStore`)** for Linux, Windows, and macOS (ready for paid providers).
- [ ] **Additional stream providers** (Stremio-compatible addon protocol / Prowlarr / paid providers behind the same trait).
- [ ] **Cross-platform packaging:** `.deb` / AppImage (Linux), Windows installer, and macOS bundle.

### v2 — Future Extensions
- [ ] **Chromecast:** LAN discovery and video + WebVTT subtitle casting with remote playback controls. *(DLNA dropped.)*

---

## License

MIT
