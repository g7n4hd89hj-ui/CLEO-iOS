//! Identifies IMG archives by their path, not just their file name.
//!
//! GTA SA 2.2.21 has archives that share a file name, for example `MODELS\GTA_INT.IMG` and
//! `TEXDB\GTA_INT.IMG`. CLEO 2.6.1 keyed archive replacements by file name only, so a replacement
//! folder for one of them would silently be applied to whichever was registered.
//!
//! Every archive is now identified by its *archive key*: the path the game uses for it,
//! lower-cased, with `/` separators (`models/gta_int.img`). Replacement folders in `CLEO` can
//! name an archive two ways:
//!
//! * qualified: `CLEO/models/gta_int.img/` → key `models/gta_int.img`. Always unambiguous.
//! * unqualified: `CLEO/gta_int.img/` → key `gta_int.img`. Accepted only if exactly one archive
//!   with that file name exists. If more than one does, the folder is not used for any of them
//!   and an error tells the user to use a qualified folder instead.

/// Normalises a game archive path (e.g. `TEXDB\GTA3.IMG`) into an archive key
/// (`texdb/gta3.img`).
pub fn archive_key(game_path: &str) -> String {
    let lower = game_path.replace('\\', "/").to_lowercase();
    let trimmed = lower.trim_start_matches("./").trim_start_matches('/');

    trimmed
        .split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// The file name part of an archive key.
pub fn basename(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// The outcome of looking up the replacement folder for one archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// A qualified folder exists for exactly this archive.
    Qualified(String),

    /// An unqualified folder exists and the file name is unique.
    Unqualified(String),

    /// An unqualified folder exists but several archives share its file name.
    Ambiguous {
        folder: String,
        archives: Vec<String>,
    },

    /// No folder applies.
    None,
}

/// Decides which replacement folder (if any) applies to `archive`.
///
/// `has_folder` reports whether a replacement folder with the given key exists.
/// `all_archives` lists the keys of every archive known to exist (from the executable and from
/// archives the game has opened so far); `archive` need not be in it.
pub fn resolve(
    archive: &str,
    has_folder: impl Fn(&str) -> bool,
    all_archives: &[String],
) -> Resolution {
    if has_folder(archive) {
        return Resolution::Qualified(archive.to_string());
    }

    let base = basename(archive);

    if base == archive || !has_folder(base) {
        // An archive with no directory part is already handled by the qualified case.
        return Resolution::None;
    }

    let mut same_name: Vec<String> = all_archives
        .iter()
        .filter(|a| basename(a) == base)
        .cloned()
        .collect();

    if !same_name.iter().any(|a| a == archive) {
        same_name.push(archive.to_string());
    }

    same_name.sort();
    same_name.dedup();

    if same_name.len() > 1 {
        Resolution::Ambiguous {
            folder: base.to_string(),
            archives: same_name,
        }
    } else {
        Resolution::Unqualified(base.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| archive_key(s)).collect()
    }

    #[test]
    fn normalises_paths() {
        assert_eq!(archive_key("TEXDB\\GTA_INT.IMG"), "texdb/gta_int.img");
        assert_eq!(
            archive_key("DATA\\SCRIPT\\SCRIPT.IMG"),
            "data/script/script.img"
        );
        assert_eq!(archive_key("./Models//gta_int.img"), "models/gta_int.img");
        assert_eq!(archive_key("gta3.img"), "gta3.img");
        assert_eq!(basename("texdb/gta3.img"), "gta3.img");
    }

    #[test]
    fn qualified_wins() {
        let all = keys(&["MODELS\\GTA_INT.IMG", "TEXDB\\GTA_INT.IMG"]);
        let folders = ["models/gta_int.img", "gta_int.img"];
        let r = resolve("models/gta_int.img", |k| folders.contains(&k), &all);
        assert_eq!(r, Resolution::Qualified("models/gta_int.img".into()));
    }

    #[test]
    fn unqualified_is_refused_when_ambiguous() {
        let all = keys(&[
            "MODELS\\GTA_INT.IMG",
            "TEXDB\\GTA_INT.IMG",
            "TEXDB\\GTA3.IMG",
        ]);
        let folders = ["gta_int.img"];
        for a in ["models/gta_int.img", "texdb/gta_int.img"] {
            match resolve(a, |k| folders.contains(&k), &all) {
                Resolution::Ambiguous { folder, archives } => {
                    assert_eq!(folder, "gta_int.img");
                    assert_eq!(archives, vec!["models/gta_int.img", "texdb/gta_int.img"]);
                }
                other => panic!("expected ambiguity, got {other:?}"),
            }
        }
    }

    #[test]
    fn ambiguity_detected_even_if_archive_not_yet_listed() {
        let all = keys(&["MODELS\\GTA_INT.IMG"]);
        let r = resolve("texdb/gta_int.img", |k| k == "gta_int.img", &all);
        assert!(matches!(r, Resolution::Ambiguous { .. }));
    }

    #[test]
    fn unqualified_accepted_when_unique() {
        let all = keys(&[
            "MODELS\\GTA_INT.IMG",
            "TEXDB\\GTA_INT.IMG",
            "TEXDB\\GTA3.IMG",
        ]);
        let r = resolve("texdb/gta3.img", |k| k == "gta3.img", &all);
        assert_eq!(r, Resolution::Unqualified("gta3.img".into()));
    }

    #[test]
    fn nothing_applies() {
        let all = keys(&["TEXDB\\GTA3.IMG"]);
        assert_eq!(resolve("texdb/gta3.img", |_| false, &all), Resolution::None);
    }
}
