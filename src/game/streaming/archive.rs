//! Identifies IMG archives by their path, not just their file name.
//!
//! CLEO 2.6.1 keyed archive replacements by file name only. That cannot tell apart two archives
//! with the same file name in different directories. GTA SA 2.2.21 does not open two such
//! archives itself: its `CFileLoader::LoadLevel` skips `MODELS\GTA_INT.IMG` (0x100147c24, it is
//! already open as `TEXDB\GTA_INT.IMG`) and rewrites every other `MODELS\<x>` to `TEXDB\<x>`
//! (0x100147db8). But archives come from data files, so CLEO still refuses to guess when two
//! opened archives do share a name.
//!
//! Every archive is now identified by its *archive key*: the path the game uses for it,
//! lower-cased, with `/` separators (`models/gta_int.img`). Replacement folders in `CLEO` can
//! name an archive two ways:
//!
//! * qualified: `CLEO/texdb/gta_int.img/` → key `texdb/gta_int.img`. Always unambiguous.
//!   Because the game opens `MODELS\<x>` as `TEXDB\<x>`, a `CLEO/models/<x>/` folder is used for
//!   the archive `texdb/<x>` (if there is no `CLEO/texdb/<x>/` folder).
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

    // The game opens `MODELS\<x>` as `TEXDB\<x>` (CFileLoader::LoadLevel, 0x100147db8), so a
    // folder named after the MODELS path belongs to the TEXDB archive.
    if let Some(rest) = archive.strip_prefix("texdb/") {
        let alias = format!("models/{rest}");
        if has_folder(&alias) {
            return Resolution::Qualified(alias);
        }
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

    /// Archives the 2.2.21 game opens (`addr::KNOWN_ARCHIVES`).
    fn game_archives() -> Vec<String> {
        crate::addr::KNOWN_ARCHIVES
            .iter()
            .map(|p| archive_key(p))
            .collect()
    }

    #[test]
    fn known_archives_have_unique_file_names() {
        let all = game_archives();
        let mut names: Vec<&str> = all.iter().map(|a| basename(a)).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n);
        assert!(
            !all.iter().any(|a| a.starts_with("models/")),
            "the game never opens MODELS\\ paths"
        );
    }

    #[test]
    fn qualified_wins() {
        let folders = ["texdb/gta_int.img", "gta_int.img"];
        let r = resolve(
            "texdb/gta_int.img",
            |k| folders.contains(&k),
            &game_archives(),
        );
        assert_eq!(r, Resolution::Qualified("texdb/gta_int.img".into()));
    }

    #[test]
    fn unqualified_gta_int_is_accepted_in_2_2_21() {
        // Only TEXDB\GTA_INT.IMG is opened, so the file name is unique.
        let r = resolve(
            "texdb/gta_int.img",
            |k| k == "gta_int.img",
            &game_archives(),
        );
        assert_eq!(r, Resolution::Unqualified("gta_int.img".into()));
    }

    #[test]
    fn models_folder_is_used_for_the_texdb_archive() {
        let r = resolve(
            "texdb/gta3.img",
            |k| k == "models/gta3.img",
            &game_archives(),
        );
        assert_eq!(r, Resolution::Qualified("models/gta3.img".into()));

        // An exact texdb folder takes precedence over the models alias.
        let folders = ["texdb/gta3.img", "models/gta3.img"];
        let r = resolve("texdb/gta3.img", |k| folders.contains(&k), &game_archives());
        assert_eq!(r, Resolution::Qualified("texdb/gta3.img".into()));

        // The alias only maps onto texdb, never onto another directory.
        let r = resolve(
            "data/script/scriptv1.img",
            |k| k == "models/scriptv1.img",
            &game_archives(),
        );
        assert_eq!(r, Resolution::None);
    }

    #[test]
    fn unqualified_is_refused_when_two_opened_archives_share_a_name() {
        let mut all = game_archives();
        all.push(archive_key("CUSTOM\\GTA3.IMG")); // e.g. added by a modded data file
        match resolve("texdb/gta3.img", |k| k == "gta3.img", &all) {
            Resolution::Ambiguous { folder, archives } => {
                assert_eq!(folder, "gta3.img");
                assert_eq!(archives, vec!["custom/gta3.img", "texdb/gta3.img"]);
            }
            other => panic!("expected ambiguity, got {other:?}"),
        }
    }

    #[test]
    fn ambiguity_detected_even_if_archive_not_yet_listed() {
        let all = keys(&["CUSTOM\\GTA_INT.IMG"]);
        let r = resolve("texdb/gta_int.img", |k| k == "gta_int.img", &all);
        assert!(matches!(r, Resolution::Ambiguous { .. }));
    }

    #[test]
    fn unqualified_accepted_when_unique() {
        let r = resolve("texdb/player.img", |k| k == "player.img", &game_archives());
        assert_eq!(r, Resolution::Unqualified("player.img".into()));
    }

    #[test]
    fn nothing_applies() {
        assert_eq!(
            resolve("texdb/gta3.img", |_| false, &game_archives()),
            Resolution::None
        );
    }
}
