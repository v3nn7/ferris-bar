//! Multi-language internationalization (i18n) module for FerrisShell.
//!
//! Zero external dependencies (`std` only, Rust 2021).
//! Supported languages: Polish (`pl`), English (`en`), German (`de`),
//! Spanish (`es`), French (`fr`), and Ukrainian (`uk`).

/// Supported UI languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    /// Polski
    Pl,
    /// English
    En,
    /// Deutsch
    De,
    /// Español
    Es,
    /// Français
    Fr,
    /// Українська
    Uk,
}

impl Default for Lang {
    fn default() -> Self {
        Self::En
    }
}

impl Lang {
    /// All supported languages in display order.
    pub const ALL: [Lang; 6] = [
        Lang::Pl,
        Lang::En,
        Lang::De,
        Lang::Es,
        Lang::Fr,
        Lang::Uk,
    ];

    /// ISO 639-1 two-letter language code.
    pub const fn code(self) -> &'static str {
        match self {
            Lang::Pl => "pl",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::Uk => "uk",
        }
    }

    /// Endonym (native display name) for language pickers.
    pub const fn native_name(self) -> &'static str {
        match self {
            Lang::Pl => "Polski",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::Uk => "Українська",
        }
    }

    /// Parse a language code (case-insensitive, trimmed).
    /// Also accepts regional tags such as `pl-PL` or `en_US`.
    pub fn from_code(code: &str) -> Option<Lang> {
        let trimmed = code.trim();
        let primary = trimmed
            .split(['-', '_'])
            .next()
            .unwrap_or(trimmed);

        if primary.eq_ignore_ascii_case("pl") {
            Some(Lang::Pl)
        } else if primary.eq_ignore_ascii_case("en") {
            Some(Lang::En)
        } else if primary.eq_ignore_ascii_case("de") {
            Some(Lang::De)
        } else if primary.eq_ignore_ascii_case("es") {
            Some(Lang::Es)
        } else if primary.eq_ignore_ascii_case("fr") {
            Some(Lang::Fr)
        } else if primary.eq_ignore_ascii_case("uk") {
            Some(Lang::Uk)
        } else {
            None
        }
    }
}

/// Load the configured language from an INI snippet (e.g. `lang=pl`).
///
/// Ignores blank lines, `#`/`;` comments, and `[section]` headers.
/// Falls back to [`Lang::En`] when the key is missing or unrecognized.
pub fn load_lang_ini(content: &str) -> Lang {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with('[')
        {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("lang") {
                let cleaned = v.trim().trim_matches('"').trim_matches('\'');
                if let Some(lang) = Lang::from_code(cleaned) {
                    return lang;
                }
            }
        }
    }
    Lang::En
}

/// Format a language selection as an INI entry (`lang=<code>\n`).
pub fn format_lang_ini(lang: Lang) -> String {
    format!("lang={}\n", lang.code())
}

/// Translate a UI string key for `lang`.
///
/// Fallback order: requested `lang` -> [`Lang::En`] -> `key` itself.
/// When called with a `'static` key literal, the returned reference is also `'static`.
pub fn tr<'a>(lang: Lang, key: &'a str) -> &'a str {
    if let Some(s) = lookup(lang, key) {
        return s;
    }
    if lang != Lang::En {
        if let Some(s) = lookup(Lang::En, key) {
            return s;
        }
    }
    key
}

/// Complete list of known translation keys (90 keys).
pub const ALL_KEYS: &[&str] = &[
    // Common (18)
    "save",
    "cancel",
    "close",
    "apply",
    "restore",
    "search",
    "refresh",
    "delete",
    "rename",
    "copy",
    "cut",
    "paste",
    "open",
    "new",
    "yes",
    "no",
    "ok",
    "back",
    // Settings (18)
    "settings.title",
    "settings.system",
    "settings.sound",
    "settings.display",
    "settings.power",
    "settings.personalization",
    "settings.network",
    "settings.apps",
    "settings.time",
    "settings.shell",
    "settings.telemetry",
    "settings.about",
    "settings.language",
    "settings.ms_telemetry",
    "settings.disable_ms_telemetry",
    "settings.restore_defaults",
    "settings.appearance",
    "settings.shortcuts",
    // Files (22)
    "files.home",
    "files.quick_access",
    "files.drives",
    "files.recent",
    "files.desktop",
    "files.downloads",
    "files.documents",
    "files.pictures",
    "files.music",
    "files.videos",
    "files.trash",
    "files.sort",
    "files.terminal",
    "files.zip",
    "files.unzip",
    "files.items",
    "files.selected",
    "files.free_of",
    "files.name",
    "files.size",
    "files.type",
    "files.properties",
    // TaskMgr (12)
    "taskmgr.processes",
    "taskmgr.performance",
    "taskmgr.startup",
    "taskmgr.end_task",
    "taskmgr.run_new",
    "taskmgr.cpu",
    "taskmgr.memory",
    "taskmgr.disk",
    "taskmgr.uptime",
    "taskmgr.name",
    "taskmgr.status",
    "taskmgr.network",
    // Power (6)
    "power.lock",
    "power.sleep",
    "power.restart",
    "power.shutdown",
    "power.signout",
    "power.hibernate",
    // Shell (14)
    "shell.start",
    "shell.notifications",
    "shell.clear_all",
    "shell.dnd",
    "shell.clipboard",
    "shell.screenshot",
    "shell.volume",
    "shell.muted",
    "shell.today",
    "shell.brightness",
    "shell.wifi",
    "shell.bluetooth",
    "shell.airplane",
    "shell.calendar",
];

fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let val = match lang {
        Lang::Pl => lookup_pl(key),
        Lang::En => lookup_en(key),
        Lang::De => lookup_de(key),
        Lang::Es => lookup_es(key),
        Lang::Fr => lookup_fr(key),
        Lang::Uk => lookup_uk(key),
    };
    val
}

fn lookup_en(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Save",
        "cancel" => "Cancel",
        "close" => "Close",
        "apply" => "Apply",
        "restore" => "Restore",
        "search" => "Search",
        "refresh" => "Refresh",
        "delete" => "Delete",
        "rename" => "Rename",
        "copy" => "Copy",
        "cut" => "Cut",
        "paste" => "Paste",
        "open" => "Open",
        "new" => "New",
        "yes" => "Yes",
        "no" => "No",
        "ok" => "OK",
        "back" => "Back",
        // Settings
        "settings.title" => "Settings",
        "settings.system" => "System",
        "settings.sound" => "Sound",
        "settings.display" => "Display",
        "settings.power" => "Power",
        "settings.personalization" => "Personalization",
        "settings.network" => "Network",
        "settings.apps" => "Apps",
        "settings.time" => "Time & Language",
        "settings.shell" => "Shell",
        "settings.telemetry" => "Telemetry & Privacy",
        "settings.about" => "About",
        "settings.language" => "Language",
        "settings.ms_telemetry" => "Microsoft Telemetry",
        "settings.disable_ms_telemetry" => "Disable Microsoft Telemetry",
        "settings.restore_defaults" => "Restore Defaults",
        "settings.appearance" => "Appearance",
        "settings.shortcuts" => "Shortcuts",
        // Files
        "files.home" => "Home",
        "files.quick_access" => "Quick Access",
        "files.drives" => "Drives",
        "files.recent" => "Recent",
        "files.desktop" => "Desktop",
        "files.downloads" => "Downloads",
        "files.documents" => "Documents",
        "files.pictures" => "Pictures",
        "files.music" => "Music",
        "files.videos" => "Videos",
        "files.trash" => "Recycle Bin",
        "files.sort" => "Sort",
        "files.terminal" => "Terminal",
        "files.zip" => "Compress to ZIP",
        "files.unzip" => "Extract",
        "files.items" => "items",
        "files.selected" => "selected",
        "files.free_of" => "free of",
        "files.name" => "Name",
        "files.size" => "Size",
        "files.type" => "Type",
        "files.properties" => "Properties",
        // TaskMgr
        "taskmgr.processes" => "Processes",
        "taskmgr.performance" => "Performance",
        "taskmgr.startup" => "Startup",
        "taskmgr.end_task" => "End Task",
        "taskmgr.run_new" => "Run New Task",
        "taskmgr.cpu" => "CPU",
        "taskmgr.memory" => "Memory",
        "taskmgr.disk" => "Disk",
        "taskmgr.uptime" => "Uptime",
        "taskmgr.name" => "Name",
        "taskmgr.status" => "Status",
        "taskmgr.network" => "Network",
        // Power
        "power.lock" => "Lock",
        "power.sleep" => "Sleep",
        "power.restart" => "Restart",
        "power.shutdown" => "Shut Down",
        "power.signout" => "Sign Out",
        "power.hibernate" => "Hibernate",
        // Shell
        "shell.start" => "Start",
        "shell.notifications" => "Notifications",
        "shell.clear_all" => "Clear All",
        "shell.dnd" => "Do Not Disturb",
        "shell.clipboard" => "Clipboard",
        "shell.screenshot" => "Screenshot",
        "shell.volume" => "Volume",
        "shell.muted" => "Muted",
        "shell.today" => "Today",
        "shell.brightness" => "Brightness",
        "shell.wifi" => "Wi-Fi",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Airplane Mode",
        "shell.calendar" => "Calendar",
        _ => return None,
    })
}

fn lookup_pl(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Zapisz",
        "cancel" => "Anuluj",
        "close" => "Zamknij",
        "apply" => "Zastosuj",
        "restore" => "Przywróć",
        "search" => "Szukaj",
        "refresh" => "Odśwież",
        "delete" => "Usuń",
        "rename" => "Zmień nazwę",
        "copy" => "Kopiuj",
        "cut" => "Wytnij",
        "paste" => "Wklej",
        "open" => "Otwórz",
        "new" => "Nowy",
        "yes" => "Tak",
        "no" => "Nie",
        "ok" => "OK",
        "back" => "Wstecz",
        // Settings
        "settings.title" => "Ustawienia",
        "settings.system" => "System",
        "settings.sound" => "Dźwięk",
        "settings.display" => "Wyświetlacz",
        "settings.power" => "Zasilanie",
        "settings.personalization" => "Personalizacja",
        "settings.network" => "Sieć",
        "settings.apps" => "Aplikacje",
        "settings.time" => "Czas i język",
        "settings.shell" => "Powłoka",
        "settings.telemetry" => "Telemetria i prywatność",
        "settings.about" => "O systemie",
        "settings.language" => "Język",
        "settings.ms_telemetry" => "Telemetria Microsoft",
        "settings.disable_ms_telemetry" => "Wyłącz telemetrię Microsoft",
        "settings.restore_defaults" => "Przywróć domyślne",
        "settings.appearance" => "Wygląd",
        "settings.shortcuts" => "Skróty",
        // Files
        "files.home" => "Start",
        "files.quick_access" => "Szybki dostęp",
        "files.drives" => "Dyski",
        "files.recent" => "Ostatnie",
        "files.desktop" => "Pulpit",
        "files.downloads" => "Pobrane",
        "files.documents" => "Dokumenty",
        "files.pictures" => "Obrazy",
        "files.music" => "Muzyka",
        "files.videos" => "Wideo",
        "files.trash" => "Kosz",
        "files.sort" => "Sortuj",
        "files.terminal" => "Terminal",
        "files.zip" => "Spakuj do ZIP",
        "files.unzip" => "Rozpakuj",
        "files.items" => "elementów",
        "files.selected" => "zaznaczono",
        "files.free_of" => "wolne z",
        "files.name" => "Nazwa",
        "files.size" => "Rozmiar",
        "files.type" => "Typ",
        "files.properties" => "Właściwości",
        // TaskMgr
        "taskmgr.processes" => "Procesy",
        "taskmgr.performance" => "Wydajność",
        "taskmgr.startup" => "Uruchamianie",
        "taskmgr.end_task" => "Zakończ zadanie",
        "taskmgr.run_new" => "Uruchom nowe zadanie",
        "taskmgr.cpu" => "Procesor",
        "taskmgr.memory" => "Pamięć",
        "taskmgr.disk" => "Dysk",
        "taskmgr.uptime" => "Czas pracy",
        "taskmgr.name" => "Nazwa",
        "taskmgr.status" => "Status",
        "taskmgr.network" => "Sieć",
        // Power
        "power.lock" => "Zablokuj",
        "power.sleep" => "Uśpij",
        "power.restart" => "Uruchom ponownie",
        "power.shutdown" => "Zamknij system",
        "power.signout" => "Wyloguj się",
        "power.hibernate" => "Hibernuj",
        // Shell
        "shell.start" => "Start",
        "shell.notifications" => "Powiadomienia",
        "shell.clear_all" => "Wyczyść wszystko",
        "shell.dnd" => "Nie przeszkadzać",
        "shell.clipboard" => "Schowek",
        "shell.screenshot" => "Zrzut ekranu",
        "shell.volume" => "Głośność",
        "shell.muted" => "Wyciszono",
        "shell.today" => "Dzisiaj",
        "shell.brightness" => "Jasność",
        "shell.wifi" => "Wi-Fi",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Tryb samolotowy",
        "shell.calendar" => "Kalendarz",
        _ => return None,
    })
}

fn lookup_de(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Speichern",
        "cancel" => "Abbrechen",
        "close" => "Schließen",
        "apply" => "Übernehmen",
        "restore" => "Wiederherstellen",
        "search" => "Suchen",
        "refresh" => "Aktualisieren",
        "delete" => "Löschen",
        "rename" => "Umbenennen",
        "copy" => "Kopieren",
        "cut" => "Ausschneiden",
        "paste" => "Einfügen",
        "open" => "Öffnen",
        "new" => "Neu",
        "yes" => "Ja",
        "no" => "Nein",
        "ok" => "OK",
        "back" => "Zurück",
        // Settings
        "settings.title" => "Einstellungen",
        "settings.system" => "System",
        "settings.sound" => "Sound",
        "settings.display" => "Anzeige",
        "settings.power" => "Energie",
        "settings.personalization" => "Personalisierung",
        "settings.network" => "Netzwerk",
        "settings.apps" => "Apps",
        "settings.time" => "Zeit & Sprache",
        "settings.shell" => "Shell",
        "settings.telemetry" => "Telemetrie & Datenschutz",
        "settings.about" => "Info",
        "settings.language" => "Sprache",
        "settings.ms_telemetry" => "Microsoft-Telemetrie",
        "settings.disable_ms_telemetry" => "Microsoft-Telemetrie deaktivieren",
        "settings.restore_defaults" => "Standardwerte wiederherstellen",
        "settings.appearance" => "Erscheinungsbild",
        "settings.shortcuts" => "Tastenkürzel",
        // Files
        "files.home" => "Start",
        "files.quick_access" => "Schnellzugriff",
        "files.drives" => "Laufwerke",
        "files.recent" => "Zuletzt verwendet",
        "files.desktop" => "Desktop",
        "files.downloads" => "Downloads",
        "files.documents" => "Dokumente",
        "files.pictures" => "Bilder",
        "files.music" => "Musik",
        "files.videos" => "Videos",
        "files.trash" => "Papierkorb",
        "files.sort" => "Sortieren",
        "files.terminal" => "Terminal",
        "files.zip" => "Als ZIP komprimieren",
        "files.unzip" => "Entpacken",
        "files.items" => "Elemente",
        "files.selected" => "ausgewählt",
        "files.free_of" => "frei von",
        "files.name" => "Name",
        "files.size" => "Größe",
        "files.type" => "Typ",
        "files.properties" => "Eigenschaften",
        // TaskMgr
        "taskmgr.processes" => "Prozesse",
        "taskmgr.performance" => "Leistung",
        "taskmgr.startup" => "Autostart",
        "taskmgr.end_task" => "Task beenden",
        "taskmgr.run_new" => "Neuen Task ausführen",
        "taskmgr.cpu" => "CPU",
        "taskmgr.memory" => "Arbeitsspeicher",
        "taskmgr.disk" => "Datenträger",
        "taskmgr.uptime" => "Betriebszeit",
        "taskmgr.name" => "Name",
        "taskmgr.status" => "Status",
        "taskmgr.network" => "Netzwerk",
        // Power
        "power.lock" => "Sperren",
        "power.sleep" => "Energie sparen",
        "power.restart" => "Neu starten",
        "power.shutdown" => "Herunterfahren",
        "power.signout" => "Abmelden",
        "power.hibernate" => "Ruhezustand",
        // Shell
        "shell.start" => "Start",
        "shell.notifications" => "Benachrichtigungen",
        "shell.clear_all" => "Alle löschen",
        "shell.dnd" => "Nicht stören",
        "shell.clipboard" => "Zwischenablage",
        "shell.screenshot" => "Bildschirmfoto",
        "shell.volume" => "Lautstärke",
        "shell.muted" => "Stummgeschaltet",
        "shell.today" => "Heute",
        "shell.brightness" => "Helligkeit",
        "shell.wifi" => "WLAN",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Flugzeugmodus",
        "shell.calendar" => "Kalender",
        _ => return None,
    })
}

fn lookup_es(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Guardar",
        "cancel" => "Cancelar",
        "close" => "Cerrar",
        "apply" => "Aplicar",
        "restore" => "Restaurar",
        "search" => "Buscar",
        "refresh" => "Actualizar",
        "delete" => "Eliminar",
        "rename" => "Cambiar nombre",
        "copy" => "Copiar",
        "cut" => "Cortar",
        "paste" => "Pegar",
        "open" => "Abrir",
        "new" => "Nuevo",
        "yes" => "Sí",
        "no" => "No",
        "ok" => "Aceptar",
        "back" => "Atrás",
        // Settings
        "settings.title" => "Configuración",
        "settings.system" => "Sistema",
        "settings.sound" => "Sonido",
        "settings.display" => "Pantalla",
        "settings.power" => "Energía",
        "settings.personalization" => "Personalización",
        "settings.network" => "Red",
        "settings.apps" => "Aplicaciones",
        "settings.time" => "Hora e idioma",
        "settings.shell" => "Shell",
        "settings.telemetry" => "Telemetría y privacidad",
        "settings.about" => "Acerca de",
        "settings.language" => "Idioma",
        "settings.ms_telemetry" => "Telemetría de Microsoft",
        "settings.disable_ms_telemetry" => "Desactivar telemetría de Microsoft",
        "settings.restore_defaults" => "Restaurar valores predeterminados",
        "settings.appearance" => "Apariencia",
        "settings.shortcuts" => "Atajos",
        // Files
        "files.home" => "Inicio",
        "files.quick_access" => "Acceso rápido",
        "files.drives" => "Unidades",
        "files.recent" => "Recientes",
        "files.desktop" => "Escritorio",
        "files.downloads" => "Descargas",
        "files.documents" => "Documentos",
        "files.pictures" => "Imágenes",
        "files.music" => "Música",
        "files.videos" => "Vídeos",
        "files.trash" => "Papelera",
        "files.sort" => "Ordenar",
        "files.terminal" => "Terminal",
        "files.zip" => "Comprimir en ZIP",
        "files.unzip" => "Extraer",
        "files.items" => "elementos",
        "files.selected" => "seleccionados",
        "files.free_of" => "libre de",
        "files.name" => "Nombre",
        "files.size" => "Tamaño",
        "files.type" => "Tipo",
        "files.properties" => "Propiedades",
        // TaskMgr
        "taskmgr.processes" => "Procesos",
        "taskmgr.performance" => "Rendimiento",
        "taskmgr.startup" => "Inicio",
        "taskmgr.end_task" => "Finalizar tarea",
        "taskmgr.run_new" => "Ejecutar nueva tarea",
        "taskmgr.cpu" => "CPU",
        "taskmgr.memory" => "Memoria",
        "taskmgr.disk" => "Disco",
        "taskmgr.uptime" => "Tiempo activo",
        "taskmgr.name" => "Nombre",
        "taskmgr.status" => "Estado",
        "taskmgr.network" => "Red",
        // Power
        "power.lock" => "Bloquear",
        "power.sleep" => "Suspender",
        "power.restart" => "Reiniciar",
        "power.shutdown" => "Apagar",
        "power.signout" => "Cerrar sesión",
        "power.hibernate" => "Hibernar",
        // Shell
        "shell.start" => "Inicio",
        "shell.notifications" => "Notificaciones",
        "shell.clear_all" => "Borrar todo",
        "shell.dnd" => "No molestar",
        "shell.clipboard" => "Portapapeles",
        "shell.screenshot" => "Captura de pantalla",
        "shell.volume" => "Volumen",
        "shell.muted" => "Silenciado",
        "shell.today" => "Hoy",
        "shell.brightness" => "Brillo",
        "shell.wifi" => "Wi-Fi",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Modo avión",
        "shell.calendar" => "Calendario",
        _ => return None,
    })
}

fn lookup_fr(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Enregistrer",
        "cancel" => "Annuler",
        "close" => "Fermer",
        "apply" => "Appliquer",
        "restore" => "Restaurer",
        "search" => "Rechercher",
        "refresh" => "Actualiser",
        "delete" => "Supprimer",
        "rename" => "Renommer",
        "copy" => "Copier",
        "cut" => "Couper",
        "paste" => "Coller",
        "open" => "Ouvrir",
        "new" => "Nouveau",
        "yes" => "Oui",
        "no" => "Non",
        "ok" => "OK",
        "back" => "Retour",
        // Settings
        "settings.title" => "Paramètres",
        "settings.system" => "Système",
        "settings.sound" => "Son",
        "settings.display" => "Affichage",
        "settings.power" => "Alimentation",
        "settings.personalization" => "Personnalisation",
        "settings.network" => "Réseau",
        "settings.apps" => "Applications",
        "settings.time" => "Heure et langue",
        "settings.shell" => "Shell",
        "settings.telemetry" => "Télémétrie et confidentialité",
        "settings.about" => "À propos",
        "settings.language" => "Langue",
        "settings.ms_telemetry" => "Télémétrie Microsoft",
        "settings.disable_ms_telemetry" => "Désactiver la télémétrie Microsoft",
        "settings.restore_defaults" => "Restaurer par défaut",
        "settings.appearance" => "Apparence",
        "settings.shortcuts" => "Raccourcis",
        // Files
        "files.home" => "Accueil",
        "files.quick_access" => "Accès rapide",
        "files.drives" => "Lecteurs",
        "files.recent" => "Récents",
        "files.desktop" => "Bureau",
        "files.downloads" => "Téléchargements",
        "files.documents" => "Documents",
        "files.pictures" => "Images",
        "files.music" => "Musique",
        "files.videos" => "Vidéos",
        "files.trash" => "Corbeille",
        "files.sort" => "Trier",
        "files.terminal" => "Terminal",
        "files.zip" => "Compresser en ZIP",
        "files.unzip" => "Extraire",
        "files.items" => "éléments",
        "files.selected" => "sélectionnés",
        "files.free_of" => "libres sur",
        "files.name" => "Nom",
        "files.size" => "Taille",
        "files.type" => "Type",
        "files.properties" => "Propriétés",
        // TaskMgr
        "taskmgr.processes" => "Processus",
        "taskmgr.performance" => "Performances",
        "taskmgr.startup" => "Démarrage",
        "taskmgr.end_task" => "Fin de tâche",
        "taskmgr.run_new" => "Exécuter une nouvelle tâche",
        "taskmgr.cpu" => "Processeur",
        "taskmgr.memory" => "Mémoire",
        "taskmgr.disk" => "Disque",
        "taskmgr.uptime" => "Temps de fonctionnement",
        "taskmgr.name" => "Nom",
        "taskmgr.status" => "Statut",
        "taskmgr.network" => "Réseau",
        // Power
        "power.lock" => "Verrouiller",
        "power.sleep" => "Mettre en veille",
        "power.restart" => "Redémarrer",
        "power.shutdown" => "Arrêter",
        "power.signout" => "Se déconnecter",
        "power.hibernate" => "Veille prolongée",
        // Shell
        "shell.start" => "Démarrer",
        "shell.notifications" => "Notifications",
        "shell.clear_all" => "Tout effacer",
        "shell.dnd" => "Ne pas déranger",
        "shell.clipboard" => "Presse-papiers",
        "shell.screenshot" => "Capture d'écran",
        "shell.volume" => "Volume",
        "shell.muted" => "Muet",
        "shell.today" => "Aujourd'hui",
        "shell.brightness" => "Luminosité",
        "shell.wifi" => "Wi-Fi",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Mode avion",
        "shell.calendar" => "Calendrier",
        _ => return None,
    })
}

fn lookup_uk(key: &str) -> Option<&'static str> {
    Some(match key {
        // Common
        "save" => "Зберегти",
        "cancel" => "Скасувати",
        "close" => "Закрити",
        "apply" => "Застосувати",
        "restore" => "Відновити",
        "search" => "Пошук",
        "refresh" => "Оновити",
        "delete" => "Видалити",
        "rename" => "Перейменувати",
        "copy" => "Копіювати",
        "cut" => "Вирізати",
        "paste" => "Вставити",
        "open" => "Відкрити",
        "new" => "Створити",
        "yes" => "Так",
        "no" => "Ні",
        "ok" => "ОК",
        "back" => "Назад",
        // Settings
        "settings.title" => "Налаштування",
        "settings.system" => "Система",
        "settings.sound" => "Звук",
        "settings.display" => "Дисплей",
        "settings.power" => "Живлення",
        "settings.personalization" => "Персоналізація",
        "settings.network" => "Мережа",
        "settings.apps" => "Програми",
        "settings.time" => "Час і мова",
        "settings.shell" => "Оболонка",
        "settings.telemetry" => "Телеметрія та приватність",
        "settings.about" => "Про систему",
        "settings.language" => "Мова",
        "settings.ms_telemetry" => "Телеметрія Microsoft",
        "settings.disable_ms_telemetry" => "Вимкнути телеметрію Microsoft",
        "settings.restore_defaults" => "Відновити типові",
        "settings.appearance" => "Вигляд",
        "settings.shortcuts" => "Гарячі клавіші",
        // Files
        "files.home" => "Головна",
        "files.quick_access" => "Швидкий доступ",
        "files.drives" => "Диски",
        "files.recent" => "Останні",
        "files.desktop" => "Робочий стіл",
        "files.downloads" => "Завантаження",
        "files.documents" => "Документи",
        "files.pictures" => "Зображення",
        "files.music" => "Музика",
        "files.videos" => "Відео",
        "files.trash" => "Кошик",
        "files.sort" => "Сортувати",
        "files.terminal" => "Термінал",
        "files.zip" => "Стиснути в ZIP",
        "files.unzip" => "Розпакувати",
        "files.items" => "елементів",
        "files.selected" => "вибрано",
        "files.free_of" => "вільно з",
        "files.name" => "Назва",
        "files.size" => "Розмір",
        "files.type" => "Тип",
        "files.properties" => "Властивості",
        // TaskMgr
        "taskmgr.processes" => "Процеси",
        "taskmgr.performance" => "Продуктивність",
        "taskmgr.startup" => "Автозапуск",
        "taskmgr.end_task" => "Завершити завдання",
        "taskmgr.run_new" => "Запустити нове завдання",
        "taskmgr.cpu" => "Процесор",
        "taskmgr.memory" => "Пам'ять",
        "taskmgr.disk" => "Диск",
        "taskmgr.uptime" => "Час роботи",
        "taskmgr.name" => "Назва",
        "taskmgr.status" => "Стан",
        "taskmgr.network" => "Мережа",
        // Power
        "power.lock" => "Заблокувати",
        "power.sleep" => "Сон",
        "power.restart" => "Перезавантажити",
        "power.shutdown" => "Вимкнути",
        "power.signout" => "Вийти",
        "power.hibernate" => "Гібернація",
        // Shell
        "shell.start" => "Пуск",
        "shell.notifications" => "Сповіщення",
        "shell.clear_all" => "Очистити все",
        "shell.dnd" => "Не турбувати",
        "shell.clipboard" => "Буфер обміну",
        "shell.screenshot" => "Знімок екрана",
        "shell.volume" => "Гучність",
        "shell.muted" => "Вимкнено звук",
        "shell.today" => "Сьогодні",
        "shell.brightness" => "Яскравість",
        "shell.wifi" => "Wi-Fi",
        "shell.bluetooth" => "Bluetooth",
        "shell.airplane" => "Режим польоту",
        "shell.calendar" => "Календар",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_all_codes_and_names() {
        assert_eq!(Lang::ALL.len(), 6);
        let expected = [
            (Lang::Pl, "pl", "Polski"),
            (Lang::En, "en", "English"),
            (Lang::De, "de", "Deutsch"),
            (Lang::Es, "es", "Español"),
            (Lang::Fr, "fr", "Français"),
            (Lang::Uk, "uk", "Українська"),
        ];
        for (lang, code, name) in expected {
            assert_eq!(lang.code(), code);
            assert_eq!(lang.native_name(), name);
            assert_eq!(Lang::from_code(code), Some(lang));
            assert_eq!(Lang::from_code(&code.to_uppercase()), Some(lang));
        }
    }

    #[test]
    fn from_code_regional_and_invalid() {
        assert_eq!(Lang::from_code("pl-PL"), Some(Lang::Pl));
        assert_eq!(Lang::from_code("  en_US "), Some(Lang::En));
        assert_eq!(Lang::from_code("de-AT"), Some(Lang::De));
        assert_eq!(Lang::from_code("es_MX"), Some(Lang::Es));
        assert_eq!(Lang::from_code("fr-CA"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("uk-UA"), Some(Lang::Uk));
        assert_eq!(Lang::from_code(""), None);
        assert_eq!(Lang::from_code("jp"), None);
    }

    #[test]
    fn ini_round_trip_all_languages() {
        for lang in Lang::ALL {
            let formatted = format_lang_ini(lang);
            assert_eq!(formatted, format!("lang={}\n", lang.code()));
            assert_eq!(load_lang_ini(&formatted), lang);
        }
    }

    #[test]
    fn ini_parsing_comments_sections_and_fallback() {
        let ini = "# FerrisShell language\n; comment\n[i18n]\n  lang = \"uk\" \n";
        assert_eq!(load_lang_ini(ini), Lang::Uk);
        assert_eq!(load_lang_ini("lang=DE\n"), Lang::De);
        assert_eq!(load_lang_ini("lang=invalid\n"), Lang::En);
        assert_eq!(load_lang_ini(""), Lang::En);
        assert_eq!(load_lang_ini("[other]\nfoo=bar\n"), Lang::En);
    }

    #[test]
    fn all_keys_translated_in_all_six_languages() {
        assert!(ALL_KEYS.len() >= 80);
        for lang in Lang::ALL {
            for &key in ALL_KEYS {
                let value = lookup(lang, key);
                assert!(
                    value.is_some(),
                    "missing translation for lang={} key={}",
                    lang.code(),
                    key
                );
                assert!(
                    !value.unwrap().is_empty(),
                    "empty translation for lang={} key={}",
                    lang.code(),
                    key
                );
                assert_eq!(tr(lang, key), value.unwrap());
            }
        }
    }

    #[test]
    fn no_duplicate_keys_in_all_keys() {
        let mut seen = std::collections::HashSet::new();
        for &key in ALL_KEYS {
            assert!(seen.insert(key), "duplicate key in ALL_KEYS: {key}");
        }
    }

    #[test]
    fn fallback_returns_key_for_unknown() {
        let unknown = "nonexistent.ui.string";
        for lang in Lang::ALL {
            assert_eq!(tr(lang, unknown), unknown);
        }
        let dynamic = String::from("dynamic.missing.key");
        assert_eq!(tr(Lang::Pl, &dynamic), dynamic.as_str());
    }

    #[test]
    fn spot_check_translations() {
        assert_eq!(tr(Lang::Pl, "save"), "Zapisz");
        assert_eq!(tr(Lang::Pl, "settings.title"), "Ustawienia");
        assert_eq!(tr(Lang::Pl, "files.trash"), "Kosz");
        assert_eq!(tr(Lang::Pl, "power.shutdown"), "Zamknij system");
        assert_eq!(tr(Lang::Pl, "shell.dnd"), "Nie przeszkadzać");

        assert_eq!(tr(Lang::En, "save"), "Save");
        assert_eq!(tr(Lang::De, "save"), "Speichern");
        assert_eq!(tr(Lang::Es, "save"), "Guardar");
        assert_eq!(tr(Lang::Fr, "save"), "Enregistrer");
        assert_eq!(tr(Lang::Uk, "save"), "Зберегти");

        assert_eq!(tr(Lang::De, "files.trash"), "Papierkorb");
        assert_eq!(tr(Lang::Es, "power.restart"), "Reiniciar");
        assert_eq!(tr(Lang::Fr, "taskmgr.processes"), "Processus");
        assert_eq!(tr(Lang::Uk, "shell.notifications"), "Сповіщення");
    }

    #[test]
    fn default_lang_is_en() {
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn static_lifetime_works_with_literal_key() {
        let s: &'static str = tr(Lang::Pl, "settings.language");
        assert_eq!(s, "Język");
    }
}
