# ØPΞN VΛULT

**ØPΞN VΛULT** is a native, lightweight, cross-platform desktop cinema client built with **Rust + Iced** — no Electron, no Chromium, no JavaScript/TypeScript.

Built from scratch as a ground-up rewrite of an earlier Electron prototype, ØPΞN VΛULT prioritizes native performance, a restrained dark aesthetic with its own identity, and strict control over memory, temporary files, and privacy.

---

## Design & Architecture Principles

- **Independent software aesthetic:** dominated by deep blue-black (`#0B0B0F`), with deep violet surfaces (`#1A0F2E`), lavender-gray secondary typography (`#A0A0B8`), and electric violet (`#8A2BE2`) reserved strictly for primary actions, active indicators, and logo accents.
- **Bounded memory ("close the app and it's gone"):**
  - Strictly bounded in-memory image cache so RAM usage stays predictable while browsing.
  - Ephemeral session data (browsing posters, streaming buffers, on-the-fly subtitles) lives in the OS temporary directory and is cleaned up automatically on exit (plus orphan cleanup on startup).
  - Persistent storage is reserved only for explicit user data: settings, your **VHS Shelf (Favorites)**, *Continue Watching*, and movies you deliberately download for offline viewing.
- **Decoupled providers (Dependency Injection):**
  - Catalog browsing, search, genres, Spanish/localized metadata, HD backdrops, and posters come directly from **TMDB**.
  - Torrent/stream source resolution is decoupled by `imdb_id` through a configurable provider URL in **Settings** (making mirror changes or future stream providers a drop-in swap with zero UI changes).
- **Rust safety & integrity:**
  - `#![forbid(unsafe_code)]` enforced workspace-wide.
  - Zero `.unwrap()` calls in production code (`clippy::unwrap_used`).
  - Pure-Rust TLS (`rustls`), with no system OpenSSL dependency across Linux, Windows, and macOS.
  - API keys stored separately from `config.json` in `secrets.json` (`0600` permissions on Unix, behind a `SecretStore` trait ready for native OS keyrings).

---

## Workspace Layout

```text
├── Cargo.toml
├── design/app.op        # UI blueprints & design tokens (OpenPencil)
├── crates/
│   ├── core/            # Domain models, trait ports, storage, bounded cache, TMDB & YTS clients
│   └── app/             # Native Iced 0.14 UI (modular views, components, theme, SVG icons)
├── README.md
└── TODO.md
```

---

## Getting Started

### Prerequisites
- Stable [Rust](https://www.rust-lang.org/) toolchain (`rustc` / `cargo`)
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
- `F11` — Toggle fullscreen mode.

---

## Roadmap

See [TODO.md](./TODO.md) for the complete milestone tracker, including completed phases and upcoming work (instant torrent streaming, persistent offline downloads, native `libmpv` playback, subtitle engine, custom SVG icon set, and Chromecast v2).

## License

MIT
