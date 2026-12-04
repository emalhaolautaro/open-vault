# Roadmap & TODO — Reescritura en Rust + Iced

> Reescritura completa desde cero en **Rust + Iced** (sin Electron, sin JS/TS), con rediseño visual previo en **OpenPencil**.

---

## Fase 0 — Identidad, Diseño y Planificación
- [x] **Definir nuevo nombre e identidad:** **ØPΞN VΛULT** (`open-vault`), paleta `#0B0B0F` (negro azulado dominante) + `#1A0F2E` (violeta profundo en superficies) + `#8A2BE2` (violeta eléctrico solo en acentos/botones/indicadores/logo) + `#A0A0B8` (gris lavanda).
- [x] **Definir paleta de colores y tokens visuales** (`#0D0E12` base / `#13151B` canvas / `#1B1E27` cards / `#F59E0B` ámbar / `#E6E8EE`–`#9CA3B2` plata).
- [x] **Diseñar pantallas en OpenPencil ([app.op](design/app.op)):**
  - [x] **Home:** Sidebar fija colapsable (`Inicio`, `Búsqueda` · `Estantería VHS`, `Seguir viendo`, `Descargas` · `Ajustes`) + Hero banner + filas horizontales (*Seguir viendo*, *Tendencias*).
  - [x] **Búsqueda:** Buscador por título/director/año + filtros (género, orden, calidad, año) + chips rápidos + grilla de posters `2:3`.
  - [x] **Detalle de película:** Backdrop, poster, sinopsis, metadatos, selector de calidad torrent (`720p / 1080p / 2160p` + seeds), subtítulos detectados y botones (`Reproducir`, `Descargar offline`, `♥ Guardar en estantería`).
  - [x] **Estantería VHS (Favoritos):** Vista de ancho completo con lomos VHS procedurales; al pasar/seleccionar una cinta, sobresale y gira mostrando la portada original `2:3` + barra inferior de detalle y reproducción rápida.
  - [x] **Seguir viendo:** Historial con barra de progreso, última película destacada y reanudación rápida.
  - [x] **Descargas:** Descargas activas (progreso, velocidad, peers, pausar/cancelar) y completadas listas para reproducción offline + indicador de disco.
  - [x] **Reproductor:** Video fullscreen, barra de progreso + buffer, volumen, popover de subtítulos (auto + cargar `.srt`) y controles overlay.
  - [x] **Ajustes:** Configuración en UI de proveedores de datos (URLs de catálogo/torrents, subtítulos y TMDB API Key + probar conexión), reproducción/subtítulos y carpeta de descargas/caché.
- [x] **Cerrar alcance del MVP:** Chromecast queda para **v2**; **DLNA descartado**.

---

## Fase 1 — Spikes Técnicos y Arquitectura Rust
- [x] **Inicializar workspace de Cargo** separado en crates:
  - `crates/core` (`kino-core`: modelos, config persistente, y próximos servicios API/torrents/subtítulos)
  - `crates/app` (`kino-app`: shell navegable en **Iced 0.14** con paleta aprobada y sidebar colapsable)
- [ ] **Spike de Reproductor de Video en Rust + Iced:**
  - Evaluar y validar `libmpv` vs `gstreamer` / `iced_video_player` en Linux (soporte MKV, H.264/H.265, pistas de audio y subtítulos SRT/ASS sin tirones).
- [ ] **Spike de Streaming Torrent:**
  - Validar `librqbit` (u otra alternativa en Rust) con descarga secuencial y reproducción instantánea con seek.
- [ ] **Spike de Lomos VHS Procedurales (bajo consumo):**
  - Investigar generación 100% liviana y cacheada en disco: extracción rápida de 2 colores dominantes del poster (downscale ~32×32 px en <1 ms) + logo oficial de TMDB (`/movie/{id}/images`, PNG transparente rotado 90°) o fallback tipográfico + badges de año/calidad.

---

## Fase 2 — Core de Servicios en Rust (sin UI)
- [ ] **Catálogo y Búsqueda (YTS API):** cliente HTTP async (`reqwest`), búsqueda, paginación, filtros por género y orden.
- [ ] **Enriquecimiento de Metadatos (TMDB API):** consulta por `imdb_id` (`es-AR`), descarga de backdrops/posters/logos y caché local en disco.
- [ ] **Motor de Torrents y Descargas Offline:**
  - Streaming instantáneo desde magnet link.
  - Descarga completa con progreso en tiempo real, cancelación, borrado y reproducción local offline.
- [ ] **Motor de Subtítulos:**
  - Búsqueda por `imdb_id` (priorizando español), descarga y descompresión de `.zip` → `.srt`.
  - Detección y normalización de encoding (`UTF-8`, `ISO-8859-1`, `Windows-1252`).
  - Carga de subtítulos locales (archivo / drag & drop).
- [ ] **Persistencia Local:**
  - Almacenamiento local (SQLite o JSON estructurado) para: Favoritos, Ver más tarde, Historial / *Seguir viendo* (timestamp), Descargas, Caché de metadatos y Ajustes de usuario.
- [ ] *(v2)* **Chromecast:** descubrimiento y envío por Chromecast con servidor HTTP local de video y subtítulos VTT. *(DLNA descartado.)*

---

## Fase 3 — Interfaz en Iced
- [ ] **Sistema de tema y componentes base:** colores sólidos, tipografía, botones, inputs, cards, modales y toasts replicando el `.op` de OpenPencil.
- [ ] **Shell principal:** sidebar fija izquierda con navegación + área de contenido con transiciones limpias.
- [ ] **Vista Home:** Hero banner + filas horizontales + estado de carga (skeletons).
- [ ] **Vista Descubrir:** buscador con debounce, filtros y grilla responsive con caché de imágenes.
- [ ] **Vista / Panel de Detalle:** selector de calidad con indicador de seeds y acciones.
- [ ] **Vista Mi Biblioteca (Estantería VHS):** renderizado liviano de lomos cacheados + interacción al pasar/seleccionar un VHS.
- [ ] **Vista Descargas:** progreso en vivo y reproducción offline.
- [ ] **Reproductor integrado:** controles overlay auto-ocultables, barra con buffer, menú de subtítulos y atajos de teclado.
- [ ] **Vista Ajustes:** persistencia de preferencias sin reiniciar la app.

---

## Fase 4 — Pulido y Empaquetado
- [ ] **Optimización de memoria y caché** (límite de caché de imágenes/posters y limpieza de temporales de streaming).
- [ ] **Manejo robusto de errores** (sin conexión, torrent sin seeds, API caída, subtítulos no disponibles).
- [ ] **Empaquetado Linux** (binario release optimizado + `.deb` / AppImage).
