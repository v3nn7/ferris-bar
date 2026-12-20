//! Power menu action descriptors, safe command specs, and confirmation state.
//!
//! Ported from `modules/FerrisPowerMenu.cs` using `std` only (zero external crates).
//! This module describes actions and builds safe command specifications without
//! executing them or performing unsafe FFI calls.

use std::process::Command;

/// `ExitWindowsEx` logoff flag from `user32.dll`.
pub const EWX_LOGOFF: u32 = 0x0000_0000;

/// Segoe Fluent Icons / MDL2 Assets glyphs used by the power menu.
pub const GLYPH_LOCK: &str = "\u{E72E}";
pub const GLYPH_SLEEP: &str = "\u{E708}";
pub const GLYPH_SIGN_OUT: &str = "\u{F3B1}";
pub const GLYPH_RESTART: &str = "\u{E777}";
pub const GLYPH_SHUTDOWN: &str = "\u{E7E8}";
pub const GLYPH_REFRESH: &str = "\u{E72C}";
pub const GLYPH_CLOSE: &str = "\u{E8BB}";
pub const GLYPH_TASKBAR: &str = "\u{E7F4}";

/// UI strings matching `FerrisPowerMenu.cs`.
pub const MENU_TITLE: &str = "Zasilanie i sesja";
pub const MENU_SUBTITLE: &str = "Wybierz akcję systemową lub zarządzaj powłoką FerrisBar";
pub const FOOTER_RESTORE_LABEL: &str = "Przywróć pasek Windowsa";
pub const FOOTER_CANCEL_LABEL: &str = "Anuluj";
pub const CONFIRM_BACK_LABEL: &str = "Wróć";
pub const CONFIRM_DEFAULT_OK_LABEL: &str = "Potwierdź";

/// RGB color triplet matching `System.Windows.Media.Color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Palette constants ported from `FerrisPowerMenu.cs`.
pub const RUST_ACCENT: Rgb = Rgb::new(0xE0, 0x5A, 0x2B);
pub const SURFACE_BG: Rgb = Rgb::new(0x1E, 0x21, 0x24);
pub const HAIRLINE_COLOR: Rgb = Rgb::new(0x33, 0x38, 0x3E);
pub const TILE_BASE_BG: Rgb = Rgb::new(0x25, 0x29, 0x2E);
pub const TILE_HOVER_BG: Rgb = Rgb::new(0x2E, 0x33, 0x39);
pub const RESTART_HOVER_BG: Rgb = Rgb::new(0x33, 0x24, 0x22);
pub const SHUTDOWN_HOVER_BG: Rgb = Rgb::new(0x38, 0x21, 0x23);
pub const WARN_HOVER_BG: Rgb = Rgb::new(0x30, 0x2A, 0x22);
pub const TEXT_PRIMARY: Rgb = Rgb::new(0xF2, 0xF4, 0xF7);
pub const TEXT_MUTED: Rgb = Rgb::new(0x9A, 0xA4, 0xB2);
pub const DANGER: Rgb = Rgb::new(0xE5, 0x53, 0x53);
pub const RESTART_TONE: Rgb = Rgb::new(0xE8, 0x70, 0x4A);
pub const WARN: Rgb = Rgb::new(0xE5, 0xA4, 0x4C);

/// Visual tone for a power tile and its optional confirmation bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTone {
    Accent,
    Warn,
    Restart,
    Danger,
}

impl ActionTone {
    /// Resolves the foreground color using `accent` (or [`RUST_ACCENT`] if caller passes default).
    pub const fn color(self, accent: Rgb) -> Rgb {
        match self {
            Self::Accent => accent,
            Self::Warn => WARN,
            Self::Restart => RESTART_TONE,
            Self::Danger => DANGER,
        }
    }

    /// Hover background color for tiles using this tone.
    pub const fn hover_bg(self) -> Rgb {
        match self {
            Self::Accent => TILE_HOVER_BG,
            Self::Warn => WARN_HOVER_BG,
            Self::Restart => RESTART_HOVER_BG,
            Self::Danger => SHUTDOWN_HOVER_BG,
        }
    }
}

/// Actions exposed by the power menu's 3x2 grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    Lock,
    Sleep,
    SignOut,
    Restart,
    Shutdown,
    RestoreExplorer,
}

impl PowerAction {
    /// All actions in grid display order (row-major, 3 columns x 2 rows).
    pub const ALL: [PowerAction; 6] = [
        Self::Lock,
        Self::Sleep,
        Self::SignOut,
        Self::Restart,
        Self::Shutdown,
        Self::RestoreExplorer,
    ];

    /// Stable identifier string for logging or serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lock => "lock",
            Self::Sleep => "sleep",
            Self::SignOut => "sign_out",
            Self::Restart => "restart",
            Self::Shutdown => "shutdown",
            Self::RestoreExplorer => "restore_explorer",
        }
    }

    /// Whether the action requires an inline two-step confirmation.
    pub const fn requires_confirmation(self) -> bool {
        matches!(self, Self::SignOut | Self::Restart | Self::Shutdown)
    }

    /// Full UI descriptor for this action.
    pub const fn descriptor(self) -> PowerActionDescriptor {
        match self {
            Self::Lock => PowerActionDescriptor {
                action: self,
                row: 0,
                col: 0,
                label: "Zablokuj",
                subtitle: "Ekran blokady",
                glyph: GLYPH_LOCK,
                tone: ActionTone::Accent,
                confirmation: None,
            },
            Self::Sleep => PowerActionDescriptor {
                action: self,
                row: 0,
                col: 1,
                label: "Uśpij",
                subtitle: "Stan wstrzymania",
                glyph: GLYPH_SLEEP,
                tone: ActionTone::Accent,
                confirmation: None,
            },
            Self::SignOut => PowerActionDescriptor {
                action: self,
                row: 0,
                col: 2,
                label: "Wyloguj",
                subtitle: "Zakończ sesję",
                glyph: GLYPH_SIGN_OUT,
                tone: ActionTone::Warn,
                confirmation: Some(ConfirmationPrompt {
                    title: "Wylogować bieżącego użytkownika?",
                    description: "Wszystkie otwarte aplikacje zostaną zamknięte.",
                    ok_label: "Wyloguj",
                    tone: ActionTone::Warn,
                }),
            },
            Self::Restart => PowerActionDescriptor {
                action: self,
                row: 1,
                col: 0,
                label: "Uruchom ponownie",
                subtitle: "Restart systemu",
                glyph: GLYPH_RESTART,
                tone: ActionTone::Restart,
                confirmation: Some(ConfirmationPrompt {
                    title: "Uruchomić komputer ponownie?",
                    description: "System Windows zostanie zrestartowany natychmiast.",
                    ok_label: "Restartuj",
                    tone: ActionTone::Restart,
                }),
            },
            Self::Shutdown => PowerActionDescriptor {
                action: self,
                row: 1,
                col: 1,
                label: "Wyłącz",
                subtitle: "Zamknij komputer",
                glyph: GLYPH_SHUTDOWN,
                tone: ActionTone::Danger,
                confirmation: Some(ConfirmationPrompt {
                    title: "Wyłączyć komputer?",
                    description: "Upewnij się, że wszystkie pliki zostały zapisane.",
                    ok_label: "Wyłącz",
                    tone: ActionTone::Danger,
                }),
            },
            Self::RestoreExplorer => PowerActionDescriptor {
                action: self,
                row: 1,
                col: 2,
                label: "Restart Eksploratora",
                subtitle: "Odśwież explorer.exe",
                glyph: GLYPH_REFRESH,
                tone: ActionTone::Accent,
                confirmation: None,
            },
        }
    }

    /// Safe, non-executing command specification for this action.
    pub const fn command_spec(self) -> CommandSpec {
        match self {
            Self::Lock => CommandSpec::NativeApi {
                library: "user32.dll",
                symbol: "LockWorkStation",
                fallback: None,
            },
            Self::Sleep => CommandSpec::NativeApi {
                library: "powrprof.dll",
                symbol: "SetSuspendState",
                fallback: None,
            },
            Self::SignOut => CommandSpec::NativeApi {
                library: "user32.dll",
                symbol: "ExitWindowsEx",
                fallback: Some(CommandStep {
                    program: "shutdown.exe",
                    args: &["/l"],
                    create_no_window: true,
                    use_shell_execute: false,
                }),
            },
            Self::Restart => CommandSpec::HiddenProcess(CommandStep {
                program: "shutdown.exe",
                args: &["/r", "/t", "0"],
                create_no_window: true,
                use_shell_execute: false,
            }),
            Self::Shutdown => CommandSpec::HiddenProcess(CommandStep {
                program: "shutdown.exe",
                args: &["/s", "/t", "0"],
                create_no_window: true,
                use_shell_execute: false,
            }),
            Self::RestoreExplorer => CommandSpec::RestartProcess {
                process_name: "explorer",
                wait_timeout_ms: 1500,
                start: CommandStep {
                    program: "explorer.exe",
                    args: &[],
                    create_no_window: false,
                    use_shell_execute: true,
                },
            },
        }
    }
}

/// Prompt displayed in the inline confirmation bar before destructive actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmationPrompt {
    pub title: &'static str,
    pub description: &'static str,
    pub ok_label: &'static str,
    pub tone: ActionTone,
}

/// Static descriptor for one tile in the power menu grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerActionDescriptor {
    pub action: PowerAction,
    pub row: u8,
    pub col: u8,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub glyph: &'static str,
    pub tone: ActionTone,
    pub confirmation: Option<ConfirmationPrompt>,
}

/// A single safe process launch specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandStep {
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub create_no_window: bool,
    pub use_shell_execute: bool,
}

impl CommandStep {
    /// Builds a `std::process::Command` without spawning it.
    pub fn to_command(self) -> Command {
        let mut cmd = Command::new(self.program);
        cmd.args(self.args);
        cmd
    }

    /// Formats the program and arguments as a single display string.
    pub fn format_command_line(self) -> String {
        if self.args.is_empty() {
            self.program.to_string()
        } else {
            format!("{} {}", self.program, self.args.join(" "))
        }
    }
}

/// Declarative execution spec for a [`PowerAction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSpec {
    /// Calls a Win32 API directly, optionally falling back to a process launch.
    NativeApi {
        library: &'static str,
        symbol: &'static str,
        fallback: Option<CommandStep>,
    },
    /// Launches a hidden process (`UseShellExecute = false, CreateNoWindow = true`).
    HiddenProcess(CommandStep),
    /// Stops existing instances of `process_name`, waits up to `wait_timeout_ms`,
    /// then launches `start`.
    RestartProcess {
        process_name: &'static str,
        wait_timeout_ms: u32,
        start: CommandStep,
    },
}

impl CommandSpec {
    /// Returns the process step associated with this spec (fallback, direct, or restart start).
    pub const fn process_step(self) -> Option<CommandStep> {
        match self {
            Self::NativeApi { fallback, .. } => fallback,
            Self::HiddenProcess(step) => Some(step),
            Self::RestartProcess { start, .. } => Some(start),
        }
    }
}

/// Result of clicking/selecting an action tile in [`PowerMenuState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionOutcome {
    /// Menu was closed; selection was ignored.
    Ignored,
    /// Action requires confirmation before execution.
    NeedsConfirmation {
        action: PowerAction,
        prompt: ConfirmationPrompt,
    },
    /// Menu closed and caller should execute the returned spec.
    Execute {
        action: PowerAction,
        spec: CommandSpec,
    },
}

/// Result of pressing Escape while interacting with [`PowerMenuState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeOutcome {
    /// Confirmation bar was visible and has been dismissed; menu stays open.
    DismissedConfirmation,
    /// Menu was open (no confirmation active) and has been closed.
    ClosedMenu,
    /// Menu was already closed.
    Ignored,
}

/// Pure state machine for the power menu open/close and two-step confirmation flow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PowerMenuState {
    open: bool,
    pending: Option<PowerAction>,
}

impl PowerMenuState {
    pub const fn new() -> Self {
        Self {
            open: false,
            pending: None,
        }
    }

    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub const fn is_confirming(&self) -> bool {
        self.pending.is_some()
    }

    pub const fn pending_action(&self) -> Option<PowerAction> {
        self.pending
    }

    pub fn pending_prompt(&self) -> Option<ConfirmationPrompt> {
        self.pending.and_then(|action| action.descriptor().confirmation)
    }

    /// Opens the power menu if not already open.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the menu and clears any pending confirmation.
    pub fn hide(&mut self) {
        self.open = false;
        self.pending = None;
    }

    /// Handles selecting one of the 6 power actions.
    pub fn select(&mut self, action: PowerAction) -> SelectionOutcome {
        if !self.open {
            return SelectionOutcome::Ignored;
        }
        let desc = action.descriptor();
        if let Some(prompt) = desc.confirmation {
            self.pending = Some(action);
            SelectionOutcome::NeedsConfirmation { action, prompt }
        } else {
            self.hide();
            SelectionOutcome::Execute {
                action,
                spec: action.command_spec(),
            }
        }
    }

    /// Confirms the pending action, closes the menu, and returns its command spec.
    pub fn confirm(&mut self) -> Option<(PowerAction, CommandSpec)> {
        let action = self.pending?;
        self.hide();
        Some((action, action.command_spec()))
    }

    /// Dismisses the confirmation bar without closing the menu.
    pub fn cancel_confirmation(&mut self) -> bool {
        self.pending.take().is_some()
    }

    /// Handles the Escape key matching `FerrisPowerMenu.cs`.
    pub fn on_escape(&mut self) -> EscapeOutcome {
        if !self.open {
            return EscapeOutcome::Ignored;
        }
        if self.pending.take().is_some() {
            EscapeOutcome::DismissedConfirmation
        } else {
            self.open = false;
            EscapeOutcome::ClosedMenu
        }
    }

    /// Handles the footer "Przywróć pasek Windowsa" button.
    /// Closes the menu and returns `true` if the menu was open.
    pub fn trigger_restore_taskbar(&mut self) -> bool {
        if !self.open {
            return false;
        }
        self.hide();
        true
    }
}

/// Returns all 6 action descriptors in grid display order.
pub fn all_descriptors() -> [PowerActionDescriptor; 6] {
    [
        PowerAction::Lock.descriptor(),
        PowerAction::Sleep.descriptor(),
        PowerAction::SignOut.descriptor(),
        PowerAction::Restart.descriptor(),
        PowerAction::Shutdown.descriptor(),
        PowerAction::RestoreExplorer.descriptor(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_descriptors_cover_unique_3x2_grid() {
        let descriptors = all_descriptors();
        assert_eq!(descriptors.len(), 6);
        let mut seen = [[false; 3]; 2];
        for desc in descriptors {
            assert!(desc.row < 2, "row out of bounds: {}", desc.row);
            assert!(desc.col < 3, "col out of bounds: {}", desc.col);
            assert!(!seen[desc.row as usize][desc.col as usize], "duplicate cell");
            seen[desc.row as usize][desc.col as usize] = true;
            assert!(!desc.label.is_empty());
            assert!(!desc.subtitle.is_empty());
            assert!(!desc.glyph.is_empty());
        }
    }

    #[test]
    fn confirmation_requirements_match_csharp() {
        assert!(!PowerAction::Lock.requires_confirmation());
        assert!(!PowerAction::Sleep.requires_confirmation());
        assert!(PowerAction::SignOut.requires_confirmation());
        assert!(PowerAction::Restart.requires_confirmation());
        assert!(PowerAction::Shutdown.requires_confirmation());
        assert!(!PowerAction::RestoreExplorer.requires_confirmation());

        for action in PowerAction::ALL {
            assert_eq!(
                action.requires_confirmation(),
                action.descriptor().confirmation.is_some()
            );
        }
    }

    #[test]
    fn command_specs_match_csharp() {
        assert_eq!(
            PowerAction::Lock.command_spec(),
            CommandSpec::NativeApi {
                library: "user32.dll",
                symbol: "LockWorkStation",
                fallback: None,
            }
        );
        assert_eq!(
            PowerAction::Sleep.command_spec(),
            CommandSpec::NativeApi {
                library: "powrprof.dll",
                symbol: "SetSuspendState",
                fallback: None,
            }
        );

        let sign_out_step = PowerAction::SignOut.command_spec().process_step().unwrap();
        assert_eq!(sign_out_step.format_command_line(), "shutdown.exe /l");
        assert!(sign_out_step.create_no_window);
        assert!(!sign_out_step.use_shell_execute);

        let restart_step = PowerAction::Restart.command_spec().process_step().unwrap();
        assert_eq!(restart_step.format_command_line(), "shutdown.exe /r /t 0");
        assert!(restart_step.create_no_window);

        let shutdown_step = PowerAction::Shutdown.command_spec().process_step().unwrap();
        assert_eq!(shutdown_step.format_command_line(), "shutdown.exe /s /t 0");
        assert!(shutdown_step.create_no_window);

        match PowerAction::RestoreExplorer.command_spec() {
            CommandSpec::RestartProcess {
                process_name,
                wait_timeout_ms,
                start,
            } => {
                assert_eq!(process_name, "explorer");
                assert_eq!(wait_timeout_ms, 1500);
                assert_eq!(start.format_command_line(), "explorer.exe");
                assert!(start.use_shell_execute);
                assert!(!start.create_no_window);
            }
            other => panic!("unexpected spec: {other:?}"),
        }
    }

    #[test]
    fn command_step_builds_std_command() {
        let step = PowerAction::Shutdown.command_spec().process_step().unwrap();
        let cmd = step.to_command();
        assert_eq!(cmd.get_program(), "shutdown.exe");
        let args: Vec<&str> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, vec!["/s", "/t", "0"]);
    }

    #[test]
    fn immediate_action_executes_and_closes_menu() {
        let mut state = PowerMenuState::new();
        assert_eq!(state.select(PowerAction::Lock), SelectionOutcome::Ignored);

        state.open();
        assert!(state.is_open());
        let outcome = state.select(PowerAction::Lock);
        assert_eq!(
            outcome,
            SelectionOutcome::Execute {
                action: PowerAction::Lock,
                spec: PowerAction::Lock.command_spec(),
            }
        );
        assert!(!state.is_open());
        assert!(!state.is_confirming());
    }

    #[test]
    fn destructive_action_two_step_confirmation_and_confirm() {
        let mut state = PowerMenuState::new();
        state.open();

        match state.select(PowerAction::Shutdown) {
            SelectionOutcome::NeedsConfirmation { action, prompt } => {
                assert_eq!(action, PowerAction::Shutdown);
                assert_eq!(prompt.title, "Wyłączyć komputer?");
                assert_eq!(prompt.ok_label, "Wyłącz");
                assert_eq!(prompt.tone, ActionTone::Danger);
            }
            other => panic!("expected confirmation, got {other:?}"),
        }

        assert!(state.is_open());
        assert!(state.is_confirming());
        assert_eq!(state.pending_action(), Some(PowerAction::Shutdown));
        assert!(state.pending_prompt().is_some());

        let confirmed = state.confirm().expect("pending action should confirm");
        assert_eq!(confirmed.0, PowerAction::Shutdown);
        assert_eq!(confirmed.1, PowerAction::Shutdown.command_spec());
        assert!(!state.is_open());
        assert!(!state.is_confirming());
        assert_eq!(state.confirm(), None);
    }

    #[test]
    fn escape_dismisses_confirmation_then_closes_menu() {
        let mut state = PowerMenuState::new();
        assert_eq!(state.on_escape(), EscapeOutcome::Ignored);

        state.open();
        assert!(matches!(
            state.select(PowerAction::Restart),
            SelectionOutcome::NeedsConfirmation { .. }
        ));
        assert_eq!(state.on_escape(), EscapeOutcome::DismissedConfirmation);
        assert!(state.is_open());
        assert!(!state.is_confirming());

        assert_eq!(state.on_escape(), EscapeOutcome::ClosedMenu);
        assert!(!state.is_open());
    }

    #[test]
    fn cancel_confirmation_and_restore_taskbar() {
        let mut state = PowerMenuState::new();
        assert!(!state.trigger_restore_taskbar());
        assert!(!state.cancel_confirmation());

        state.open();
        state.select(PowerAction::SignOut);
        assert!(state.cancel_confirmation());
        assert!(state.is_open());
        assert!(!state.is_confirming());
        assert!(!state.cancel_confirmation());

        assert!(state.trigger_restore_taskbar());
        assert!(!state.is_open());
    }

    #[test]
    fn action_tone_colors_and_hover_backgrounds() {
        let custom_accent = Rgb::new(0x11, 0x22, 0x33);
        assert_eq!(ActionTone::Accent.color(custom_accent), custom_accent);
        assert_eq!(ActionTone::Warn.color(custom_accent), WARN);
        assert_eq!(ActionTone::Restart.color(custom_accent), RESTART_TONE);
        assert_eq!(ActionTone::Danger.color(custom_accent), DANGER);

        assert_eq!(ActionTone::Accent.hover_bg(), TILE_HOVER_BG);
        assert_eq!(ActionTone::Warn.hover_bg(), WARN_HOVER_BG);
        assert_eq!(ActionTone::Restart.hover_bg(), RESTART_HOVER_BG);
        assert_eq!(ActionTone::Danger.hover_bg(), SHUTDOWN_HOVER_BG);
    }
}
