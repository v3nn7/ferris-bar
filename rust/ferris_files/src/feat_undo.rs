//! In-memory undo/redo stack for file operations with Polish UI descriptions.
//!
//! Zero external dependencies; pure Rust `std` (edition 2021) suitable for
//! standalone verification with
//! `rustc --edition 2021 --crate-type lib --test src\feat_undo.rs -D warnings`.

use std::path::{Path, PathBuf};

/// Default maximum number of operations retained in the undo stack.
pub const DEFAULT_MAX_DEPTH: usize = 50;

/// Reversible (or tracked) filesystem operation recorded for undo/redo.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FileOp {
    Rename { from: PathBuf, to: PathBuf },
    Move { from: PathBuf, to: PathBuf },
    Copy { src: PathBuf, dst: PathBuf },
    Mkdir { path: PathBuf },
    Trash { original: PathBuf, trashed: PathBuf },
}

fn display_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) if !name.is_empty() => name.to_string_lossy().into_owned(),
        _ => path.to_string_lossy().into_owned(),
    }
}

impl FileOp {
    /// Returns the short Polish label for this operation kind.
    pub fn label_pl(&self) -> &'static str {
        match self {
            Self::Rename { .. } => "Zmiana nazwy",
            Self::Move { .. } => "Przeniesienie",
            Self::Copy { .. } => "Kopiowanie",
            Self::Mkdir { .. } => "Utworzenie folderu",
            Self::Trash { .. } => "Przeniesienie do kosza",
        }
    }

    /// Returns a human-readable Polish description of this operation.
    pub fn description_pl(&self) -> String {
        match self {
            Self::Rename { from, to } => {
                format!(
                    "Zmiana nazwy „{}” na „{}”",
                    display_name(from),
                    display_name(to)
                )
            }
            Self::Move { from, to } => {
                format!(
                    "Przeniesienie „{}” do „{}”",
                    display_name(from),
                    display_name(to)
                )
            }
            Self::Copy { src, dst } => {
                format!(
                    "Kopiowanie „{}” do „{}”",
                    display_name(src),
                    display_name(dst)
                )
            }
            Self::Mkdir { path } => {
                format!("Utworzenie folderu „{}”", display_name(path))
            }
            Self::Trash { original, .. } => {
                format!("Przeniesienie do kosza: „{}”", display_name(original))
            }
        }
    }

    /// Returns the inverse `FileOp` when the undo can be expressed directly as
    /// another `FileOp` variant (`Rename`, `Move`, `Trash`).
    ///
    /// Returns `None` for `Copy` and `Mkdir`, whose undo deletes the created
    /// destination path rather than performing a move or rename.
    pub fn inverse(&self) -> Option<FileOp> {
        match self {
            Self::Rename { from, to } => Some(Self::Rename {
                from: to.clone(),
                to: from.clone(),
            }),
            Self::Move { from, to } => Some(Self::Move {
                from: to.clone(),
                to: from.clone(),
            }),
            Self::Trash { original, trashed } => Some(Self::Move {
                from: trashed.clone(),
                to: original.clone(),
            }),
            Self::Copy { .. } | Self::Mkdir { .. } => None,
        }
    }

    /// Returns the primary path affected by this operation.
    pub fn primary_path(&self) -> &Path {
        match self {
            Self::Rename { to, .. } | Self::Move { to, .. } => to.as_path(),
            Self::Copy { dst, .. } => dst.as_path(),
            Self::Mkdir { path } => path.as_path(),
            Self::Trash { original, .. } => original.as_path(),
        }
    }
}

/// Bounded undo/redo stack for [`FileOp`] entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoStack {
    undo_stack: Vec<FileOp>,
    redo_stack: Vec<FileOp>,
    max_depth: usize,
}

impl Default for UndoStack {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoStack {
    /// Creates an empty stack using [`DEFAULT_MAX_DEPTH`].
    pub fn new() -> Self {
        Self::with_max_depth(DEFAULT_MAX_DEPTH)
    }

    /// Creates an empty stack that retains at most `max_depth` undo entries.
    ///
    /// When `max_depth` is `0`, pushed operations are ignored.
    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
        }
    }

    /// Returns the configured maximum undo depth.
    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// Returns `true` if there is at least one operation available to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Returns `true` if there is at least one operation available to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Returns the number of entries currently in the undo stack.
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    /// Returns the number of entries currently in the redo stack.
    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    /// Clears both the undo and redo stacks.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Records a new operation, clearing any redo history and enforcing `max_depth`.
    pub fn push(&mut self, op: FileOp) {
        self.redo_stack.clear();
        if self.max_depth == 0 {
            return;
        }
        self.undo_stack.push(op);
        if self.undo_stack.len() > self.max_depth {
            let overflow = self.undo_stack.len() - self.max_depth;
            self.undo_stack.drain(0..overflow);
        }
    }

    /// Pops the most recent operation from the undo stack and moves it to redo.
    pub fn undo(&mut self) -> Option<FileOp> {
        let op = self.undo_stack.pop()?;
        self.redo_stack.push(op.clone());
        Some(op)
    }

    /// Pops the most recently undone operation from the redo stack and moves it back to undo.
    pub fn redo(&mut self) -> Option<FileOp> {
        let op = self.redo_stack.pop()?;
        self.undo_stack.push(op.clone());
        Some(op)
    }

    /// Peeks at the next operation that [`Self::undo`] would return.
    pub fn peek_undo(&self) -> Option<&FileOp> {
        self.undo_stack.last()
    }

    /// Peeks at the next operation that [`Self::redo`] would return.
    pub fn peek_redo(&self) -> Option<&FileOp> {
        self.redo_stack.last()
    }

    /// Returns a Polish description for the Undo menu/toast action, if available.
    pub fn undo_description_pl(&self) -> Option<String> {
        self.peek_undo()
            .map(|op| format!("Cofnij: {}", op.description_pl()))
    }

    /// Returns a Polish description for the Redo menu/toast action, if available.
    pub fn redo_description_pl(&self) -> Option<String> {
        self.peek_redo()
            .map(|op| format!("Ponów: {}", op.description_pl()))
    }

    /// Returns Polish descriptions of all undoable operations, newest first.
    pub fn history_pl(&self) -> Vec<String> {
        self.undo_stack
            .iter()
            .rev()
            .map(FileOp::description_pl)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn new_stack_is_empty() {
        let mut stack = UndoStack::new();
        assert_eq!(stack.max_depth(), DEFAULT_MAX_DEPTH);
        assert!(!stack.can_undo());
        assert!(!stack.can_redo());
        assert_eq!(stack.undo_len(), 0);
        assert_eq!(stack.redo_len(), 0);
        assert_eq!(stack.undo(), None);
        assert_eq!(stack.redo(), None);
        assert_eq!(stack.undo_description_pl(), None);
        assert_eq!(stack.redo_description_pl(), None);
        assert!(stack.history_pl().is_empty());
    }

    #[test]
    fn push_undo_redo_roundtrip() {
        let mut stack = UndoStack::default();
        let rename = FileOp::Rename {
            from: p(r"C:\docs\a.txt"),
            to: p(r"C:\docs\b.txt"),
        };
        let mkdir = FileOp::Mkdir {
            path: p(r"C:\docs\nowy"),
        };

        stack.push(rename.clone());
        stack.push(mkdir.clone());
        assert_eq!(stack.undo_len(), 2);
        assert_eq!(stack.redo_len(), 0);
        assert_eq!(stack.peek_undo(), Some(&mkdir));

        assert_eq!(stack.undo(), Some(mkdir.clone()));
        assert_eq!(stack.undo_len(), 1);
        assert_eq!(stack.redo_len(), 1);
        assert_eq!(stack.peek_redo(), Some(&mkdir));

        assert_eq!(stack.undo(), Some(rename.clone()));
        assert_eq!(stack.undo(), None);
        assert_eq!(stack.redo_len(), 2);

        assert_eq!(stack.redo(), Some(rename));
        assert_eq!(stack.redo(), Some(mkdir));
        assert_eq!(stack.redo(), None);
        assert_eq!(stack.undo_len(), 2);
        assert_eq!(stack.redo_len(), 0);
    }

    #[test]
    fn push_clears_redo_stack() {
        let mut stack = UndoStack::new();
        let op1 = FileOp::Mkdir {
            path: p(r"C:\a"),
        };
        let op2 = FileOp::Mkdir {
            path: p(r"C:\b"),
        };
        let op3 = FileOp::Copy {
            src: p(r"C:\src.bin"),
            dst: p(r"C:\dst.bin"),
        };

        stack.push(op1);
        stack.push(op2);
        assert!(stack.undo().is_some());
        assert!(stack.can_redo());

        stack.push(op3.clone());
        assert!(!stack.can_redo());
        assert_eq!(stack.redo_len(), 0);
        assert_eq!(stack.peek_undo(), Some(&op3));
    }

    #[test]
    fn max_depth_evicts_oldest() {
        let mut stack = UndoStack::with_max_depth(3);
        for i in 1..=5 {
            stack.push(FileOp::Mkdir {
                path: p(&format!(r"C:\dir_{i}")),
            });
        }

        assert_eq!(stack.undo_len(), 3);
        assert_eq!(
            stack.undo(),
            Some(FileOp::Mkdir {
                path: p(r"C:\dir_5")
            })
        );
        assert_eq!(
            stack.undo(),
            Some(FileOp::Mkdir {
                path: p(r"C:\dir_4")
            })
        );
        assert_eq!(
            stack.undo(),
            Some(FileOp::Mkdir {
                path: p(r"C:\dir_3")
            })
        );
        assert_eq!(stack.undo(), None);
    }

    #[test]
    fn zero_max_depth_ignores_pushes() {
        let mut stack = UndoStack::with_max_depth(0);
        stack.push(FileOp::Mkdir {
            path: p(r"C:\ignored"),
        });
        assert!(!stack.can_undo());
        assert_eq!(stack.undo_len(), 0);
    }

    #[test]
    fn clear_empties_both_stacks() {
        let mut stack = UndoStack::new();
        stack.push(FileOp::Mkdir { path: p(r"C:\a") });
        stack.push(FileOp::Mkdir { path: p(r"C:\b") });
        let _ = stack.undo();
        assert!(stack.can_undo());
        assert!(stack.can_redo());

        stack.clear();
        assert!(!stack.can_undo());
        assert!(!stack.can_redo());
    }

    #[test]
    fn polish_descriptions_cover_all_variants() {
        let rename = FileOp::Rename {
            from: p(r"C:\tmp\stary.txt"),
            to: p(r"C:\tmp\nowy.txt"),
        };
        let mv = FileOp::Move {
            from: p(r"C:\a\plik.pdf"),
            to: p(r"C:\b\plik.pdf"),
        };
        let copy = FileOp::Copy {
            src: p(r"C:\a\foto.png"),
            dst: p(r"C:\b\foto.png"),
        };
        let mkdir = FileOp::Mkdir {
            path: p(r"C:\a\Projekt"),
        };
        let trash = FileOp::Trash {
            original: p(r"C:\a\smiec.log"),
            trashed: p(r"C:\$Recycle.Bin\smiec.log"),
        };

        assert_eq!(rename.label_pl(), "Zmiana nazwy");
        assert_eq!(mv.label_pl(), "Przeniesienie");
        assert_eq!(copy.label_pl(), "Kopiowanie");
        assert_eq!(mkdir.label_pl(), "Utworzenie folderu");
        assert_eq!(trash.label_pl(), "Przeniesienie do kosza");

        assert_eq!(
            rename.description_pl(),
            "Zmiana nazwy „stary.txt” na „nowy.txt”"
        );
        assert_eq!(mv.description_pl(), "Przeniesienie „plik.pdf” do „plik.pdf”");
        assert_eq!(copy.description_pl(), "Kopiowanie „foto.png” do „foto.png”");
        assert_eq!(mkdir.description_pl(), "Utworzenie folderu „Projekt”");
        assert_eq!(
            trash.description_pl(),
            "Przeniesienie do kosza: „smiec.log”"
        );

        let mut stack = UndoStack::new();
        stack.push(rename);
        stack.push(trash);
        assert_eq!(
            stack.undo_description_pl().as_deref(),
            Some("Cofnij: Przeniesienie do kosza: „smiec.log”")
        );
        assert_eq!(stack.history_pl().len(), 2);
        let _ = stack.undo();
        assert_eq!(
            stack.redo_description_pl().as_deref(),
            Some("Ponów: Przeniesienie do kosza: „smiec.log”")
        );
        assert_eq!(
            stack.undo_description_pl().as_deref(),
            Some("Cofnij: Zmiana nazwy „stary.txt” na „nowy.txt”")
        );
    }

    #[test]
    fn inverse_and_primary_path() {
        let rename = FileOp::Rename {
            from: p(r"C:\a"),
            to: p(r"C:\b"),
        };
        assert_eq!(
            rename.inverse(),
            Some(FileOp::Rename {
                from: p(r"C:\b"),
                to: p(r"C:\a"),
            })
        );
        assert_eq!(rename.primary_path(), Path::new(r"C:\b"));

        let mv = FileOp::Move {
            from: p(r"C:\src\x"),
            to: p(r"C:\dst\x"),
        };
        assert_eq!(
            mv.inverse(),
            Some(FileOp::Move {
                from: p(r"C:\dst\x"),
                to: p(r"C:\src\x"),
            })
        );
        assert_eq!(mv.primary_path(), Path::new(r"C:\dst\x"));

        let trash = FileOp::Trash {
            original: p(r"C:\orig\x"),
            trashed: p(r"C:\bin\x"),
        };
        assert_eq!(
            trash.inverse(),
            Some(FileOp::Move {
                from: p(r"C:\bin\x"),
                to: p(r"C:\orig\x"),
            })
        );
        assert_eq!(trash.primary_path(), Path::new(r"C:\orig\x"));

        let copy = FileOp::Copy {
            src: p(r"C:\a"),
            dst: p(r"C:\b"),
        };
        assert_eq!(copy.inverse(), None);
        assert_eq!(copy.primary_path(), Path::new(r"C:\b"));

        let mkdir = FileOp::Mkdir { path: p(r"C:\dir") };
        assert_eq!(mkdir.inverse(), None);
        assert_eq!(mkdir.primary_path(), Path::new(r"C:\dir"));
    }
}
