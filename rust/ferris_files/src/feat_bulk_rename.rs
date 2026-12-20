//! Bulk file rename rule engine and preview generator (std only).

use std::collections::HashMap;

/// Optional case transformation applied to the renamed filename (or stem when `keep_ext` is true).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaseTransform {
    #[default]
    None,
    Lower,
    Upper,
}

/// Declarative rule describing how to transform a batch of filenames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameRule {
    /// Substring to search for (skipped when empty).
    pub find: String,
    /// Replacement text for `find`. Supports `{n}` and `{n:0W}` placeholders.
    pub replace: String,
    /// Prefix prepended to the name. Supports `{n}` and `{n:0W}` placeholders.
    pub prefix: String,
    /// Suffix appended to the stem (or full name if `keep_ext` is false). Supports `{n}` and `{n:0W}`.
    pub suffix: String,
    /// Case transformation to apply.
    pub case_transform: CaseTransform,
    /// Starting number for `{n}` placeholders.
    pub start_index: usize,
    /// Increment between consecutive items for `{n}` placeholders.
    pub step: usize,
    /// When true, the file extension is preserved untouched.
    pub keep_ext: bool,
}

impl Default for RenameRule {
    fn default() -> Self {
        Self {
            find: String::new(),
            replace: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            case_transform: CaseTransform::None,
            start_index: 1,
            step: 1,
            keep_ext: true,
        }
    }
}

impl RenameRule {
    /// Creates a default no-op rename rule with `keep_ext = true`, `start_index = 1`, `step = 1`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies this rule to a single filename at zero-based batch position `seq_index`.
    pub fn apply_to(&self, name: &str, seq_index: usize) -> String {
        let number = self.start_index.saturating_add(seq_index.saturating_mul(self.step));
        let (stem, ext) = split_stem_ext(name, self.keep_ext);

        let replaced_stem = if self.find.is_empty() {
            stem.to_string()
        } else {
            let expanded_replace = expand_numbering(&self.replace, number);
            stem.replace(&self.find, &expanded_replace)
        };

        let expanded_prefix = expand_numbering(&self.prefix, number);
        let expanded_suffix = expand_numbering(&self.suffix, number);

        let combined = format!("{expanded_prefix}{replaced_stem}{expanded_suffix}");
        let transformed = match self.case_transform {
            CaseTransform::None => combined,
            CaseTransform::Lower => combined.to_lowercase(),
            CaseTransform::Upper => combined.to_uppercase(),
        };

        if ext.is_empty() {
            transformed
        } else {
            format!("{transformed}{ext}")
        }
    }
}

/// Splits a filename into `(stem, ext)` where `ext` includes the leading `.`.
/// Leading-dot filenames without a second dot (e.g. `.gitignore`) keep the whole name as `stem`.
fn split_stem_ext(name: &str, keep_ext: bool) -> (&str, &str) {
    if !keep_ext {
        return (name, "");
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 => (&name[..idx], &name[idx..]),
        _ => (name, ""),
    }
}

/// Expands `{n}` and zero-padded `{n:0W}` (e.g. `{n:03}` -> `001`) placeholders in `template`.
/// Unrecognized `{...}` tokens are preserved verbatim.
pub fn expand_numbering(template: &str, number: usize) -> String {
    if !template.contains('{') {
        return template.to_string();
    }

    let mut out = String::with_capacity(template.len() + 8);
    let mut rest = template;

    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];

        if let Some(close) = after_open.find('}') {
            let token = &after_open[..close];
            if token == "n" {
                out.push_str(&number.to_string());
                rest = &after_open[close + 1..];
                continue;
            }
            if let Some(spec) = token.strip_prefix("n:") {
                if let Some(width_str) = spec.strip_prefix('0') {
                    if let Ok(width) = width_str.parse::<usize>() {
                        out.push_str(&format!("{number:0width$}"));
                        rest = &after_open[close + 1..];
                        continue;
                    }
                }
            }
            out.push('{');
            out.push_str(token);
            out.push('}');
            rest = &after_open[close + 1..];
        } else {
            out.push('{');
            out.push_str(after_open);
            return out;
        }
    }

    out.push_str(rest);
    out
}

/// Computes a bulk rename preview returning `(old_name, new_name, conflict)` tuples.
///
/// An entry is marked as conflicting (`true`) when its `new_name` is empty or collides
/// with another entry's `new_name` in the same batch.
pub fn preview_bulk_rename(names: &[String], rule: &RenameRule) -> Vec<(String, String, bool)> {
    let renamed: Vec<(String, String)> = names
        .iter()
        .enumerate()
        .map(|(idx, old)| (old.clone(), rule.apply_to(old, idx)))
        .collect();

    let mut counts: HashMap<String, usize> = HashMap::with_capacity(renamed.len());
    for (_, new_name) in &renamed {
        *counts.entry(new_name.clone()).or_insert(0) += 1;
    }

    renamed
        .into_iter()
        .map(|(old, new_name)| {
            let conflict = new_name.is_empty() || counts.get(&new_name).copied().unwrap_or(0) > 1;
            (old, new_name, conflict)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn find_and_replace_keeps_extension() {
        let rule = RenameRule {
            find: "draft".into(),
            replace: "final".into(),
            ..RenameRule::new()
        };
        let res = preview_bulk_rename(&s(&["draft_report.draft.txt", "notes.md"]), &rule);
        assert_eq!(
            res,
            vec![
                ("draft_report.draft.txt".into(), "final_report.final.txt".into(), false),
                ("notes.md".into(), "notes.md".into(), false),
            ]
        );
    }

    #[test]
    fn prefix_and_suffix_with_numbering() {
        let rule = RenameRule {
            prefix: "img_{n:03}_".into(),
            suffix: "_v{n}".into(),
            start_index: 5,
            step: 2,
            ..RenameRule::new()
        };
        let res = preview_bulk_rename(&s(&["a.png", "b.jpg"]), &rule);
        assert_eq!(
            res,
            vec![
                ("a.png".into(), "img_005_a_v5.png".into(), false),
                ("b.jpg".into(), "img_007_b_v7.jpg".into(), false),
            ]
        );
    }

    #[test]
    fn case_transform_respects_keep_ext() {
        let lower_keep = RenameRule {
            case_transform: CaseTransform::Lower,
            keep_ext: true,
            ..RenameRule::new()
        };
        assert_eq!(lower_keep.apply_to("HelloWorld.TXT", 0), "helloworld.TXT");

        let upper_all = RenameRule {
            case_transform: CaseTransform::Upper,
            keep_ext: false,
            ..RenameRule::new()
        };
        assert_eq!(upper_all.apply_to("HelloWorld.txt", 0), "HELLOWORLD.TXT");
    }

    #[test]
    fn find_replace_supports_numbering_placeholder() {
        let rule = RenameRule {
            find: "item".into(),
            replace: "file_{n:02}".into(),
            ..RenameRule::new()
        };
        let res = preview_bulk_rename(&s(&["item.rs", "item.toml"]), &rule);
        assert_eq!(
            res,
            vec![
                ("item.rs".into(), "file_01.rs".into(), false),
                ("item.toml".into(), "file_02.toml".into(), false),
            ]
        );
    }

    #[test]
    fn dotfiles_handled_safely() {
        let rule = RenameRule {
            case_transform: CaseTransform::Upper,
            keep_ext: true,
            ..RenameRule::new()
        };
        assert_eq!(rule.apply_to(".gitignore", 0), ".GITIGNORE");
        assert_eq!(rule.apply_to(".env.local", 0), ".ENV.local");
    }

    #[test]
    fn conflict_detection_flags_duplicates_and_empty() {
        let dup_rule = RenameRule {
            case_transform: CaseTransform::Lower,
            ..RenameRule::new()
        };
        let res = preview_bulk_rename(&s(&["Doc.txt", "doc.txt", "other.txt"]), &dup_rule);
        assert_eq!(
            res,
            vec![
                ("Doc.txt".into(), "doc.txt".into(), true),
                ("doc.txt".into(), "doc.txt".into(), true),
                ("other.txt".into(), "other.txt".into(), false),
            ]
        );

        let empty_rule = RenameRule {
            find: "gone".into(),
            replace: "".into(),
            keep_ext: false,
            ..RenameRule::new()
        };
        let empty_res = preview_bulk_rename(&s(&["gone"]), &empty_rule);
        assert_eq!(empty_res, vec![("gone".into(), "".into(), true)]);
    }

    #[test]
    fn expand_numbering_leaves_unknown_tokens() {
        assert_eq!(expand_numbering("{foo}_{n}_{n:03}_{bar", 4), "{foo}_4_004_{bar");
    }
}
