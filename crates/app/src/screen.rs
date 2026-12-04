#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    VhsShelf,
    ContinueWatching,
    Downloads,
    Settings,
    Detail,
    Player,
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Search => "Búsqueda",
            Self::VhsShelf => "Estantería VHS",
            Self::ContinueWatching => "Seguir viendo",
            Self::Downloads => "Descargas",
            Self::Settings => "Ajustes",
            Self::Detail => "Detalle",
            Self::Player => "Reproductor",
        }
    }
}
