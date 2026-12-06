# Roadmap & TODO — ØPΞN VΛULT (Rust + Iced)

> Ground-up rewrite in **Rust + Iced 0.14** (no Electron, no JS/TS), built with trait-based Dependency Injection and cross-platform support (**Linux, Windows, macOS**).

---

## Phase 0 — Identity, Cleanup & Design
- [x] **Remove legacy Electron/JS codebase** while preserving full Git history.
- [x] **Define identity & palette:** **ØPΞN VΛULT** (`open-vault`) — dominant blue-black (`#0B0B0F`), deep violet surfaces (`#1A0F2E`), electric violet accents (`#8A2BE2`), and lavender-gray secondary text (`#A0A0B8`).
- [x] **Design core screens in OpenPencil** ([design/app.op](design/app.op)).
- [x] **Scope decisions:** Chromecast deferred to **v2**; **DLNA dropped**.

---

## Phase 1 — Cargo Workspace, Modular Architecture & Base UI
- [x] **Cargo workspace** (`crates/core` + `crates/app`) with `#![forbid(unsafe_code)]` and `clippy::unwrap_used = "warn"`.
- [x] **Dependency Injection (`crates/core`):** `CatalogProvider`, `LibraryStore`, `DownloadService`, `SubtitleProvider` traits + `AppServices` container with mock implementations and integration tests.
- [x] **Native SVG icons (`iced` `svg` feature):** Lucide MIT SVGs in `crates/app/assets/lucide/` embedded via `include_bytes!` with dynamic palette tinting.
- [x] **Full Iced 0.14 UI:**
  - [x] Borderless collapsible sidebar with **ØPΞN VΛULT** wordmark.
  - [x] **Home:** full-bleed Hero with floating pill search bar, *Continue Watching*, *Trending*, and *Top Rated* rails.
  - [x] **Search:** live search + `pick_list` filters (all **19 official TMDB genres**, sort order, quality) + pagination (*Load more*).
  - [x] **Detail:** full-bleed banner with clean `2:3` poster, synopsis, actions anchored bottom-left over dark scrim, torrent quality selector, and subtitles panel.
  - [x] **VHS Shelf (Favorites):** horizontal scrollable shelf displaying clean original cover art when pulled out and title-only spines tinted from poster colors.
  - [x] **Continue Watching** & **Downloads:** complete responsive views.
  - [x] **Player UI:** fullscreen dark cinema layout with playback controls, buffer/progress scrubber, and subtitle popover.
  - [x] **Settings:** in-app configuration (no `.env`) + live *Test connection* button.
  - [x] **True Fullscreen** (`F11` shortcut + player button) and responsive half-screen layouts.
  - [x] **Unified loading screens** (Home and Detail skeletons preventing piecemeal pop-in).
  - [x] **Modular refactor:** every source file under `crates/*/src/` strictly under 200 lines.

---

## Phase 2 — Live Data, Bounded Memory & Cross-Platform Persistence
- [x] **TMDB primary catalog (`es-AR`):** trending, top rated, search, discover by genre/sort, and on-demand full details (`director`, runtime, `imdb_id`).
- [x] **Torrent source lookup by `imdb_id`:** configurable YTS mirror provider (`https://movies-api.accel.li/api/v2`).
- [x] **Memory & ephemeral session management ("close the app and it's gone"):**
  - [x] `SessionDir` in the OS temp folder with automatic `Drop` cleanup and startup orphan cleanup.
  - [x] Bounded in-memory `ImageCache` + persistent cache only for VHS favorites + fast 32×32 dominant palette extractor.
- [x] **Local persistence & secrets:**
  - [x] `JsonLibraryStore` (`library.json` for VHS Shelf and *Continue Watching*, cleaning up VHS cached assets on unfavorite).
  - [x] `SecretStore` trait + `FileSecretStore` (`secrets.json` separated from `config.json`, `0600` on Unix).
- [x] **Automated test suite (`crates/core`):** 17/17 tests passing, 0 Clippy warnings, 0 `cargo audit` vulnerabilities.

---

## Phase 3 — Streaming, Downloads, Offline Playback & Native Player
- [ ] **Instant torrent streaming (`librqbit`):**
  - [x] Hardened `LocalStreamServer` (`127.0.0.1`-only, ephemeral session token, `HTTP Range` `206`/`416`, zero `CORS: *`).
  - [ ] Wire live sequential streaming from `TorrentEngine` into `SessionDir` and native playback.
- [x] **Persistent downloads & Offline viewing:**
  - [x] Full movie downloads into `<downloads_dir>/<movie_id>/` via `librqbit` (`rust-tls`) with live progress, speed, ETA, pause/resume, and automatic RAM/seeding release on completion.
  - [x] Trash action deletes both the registry entry and the full movie directory on disk (`safe_delete_download_dir`) immediately freeing disk space.
  - [x] **Offline-first viewing:** `Play` checks local disk first and launches downloaded movies directly without network/peers, with `OFFLINE` state and delete action in Detail.
- [ ] **Native video player (`libmpv`):**
  - [ ] Spike and integrate `libmpv` (MKV, H.264/H.265, audio tracks, and SRT/ASS subtitle rendering).
  - [ ] Wire `views/player.rs` controls (play/pause, seek, volume, live progress, automatic *Continue Watching* persistence).
- [ ] **Subtitle engine:**
  - [x] Hardened YIFY subtitle search & download by `imdb_id` (Spanish/English prioritized), `.zip` → `.srt` extraction (`zip 9.9.0`, Zip Bomb & Zip Slip & SSRF protection), UTF-8 / Windows-1252 normalization, and automatic multi-language download alongside offline movies (`<video>.<lang>.srt`).
  - [ ] Local `.srt` loading (file picker / drag & drop).

---

## Phase 4 — Polish, Custom Identity & Packaging
- [ ] **Full player keyboard shortcuts** (`Space`, `←/→`, `↑/↓` volume, `M` mute, `F`/`F11`, `Esc`).
- [ ] **Custom-designed SVG icon set** replacing Lucide.
- [ ] **Native OS keyring (`KeyringSecretStore`)** for Linux, Windows, and macOS (ready for paid providers).
- [ ] **Additional stream providers** (Stremio-compatible addon protocol / Prowlarr / paid providers behind the same trait).
- [ ] **Cross-platform packaging:** `.deb` / AppImage (Linux), Windows installer, and macOS bundle.

---

## v2 — Future Extensions
- [ ] **Chromecast:** LAN discovery and video + WebVTT subtitle casting with remote playback controls. *(DLNA dropped.)*
