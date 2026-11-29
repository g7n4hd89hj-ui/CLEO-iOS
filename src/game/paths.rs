//! Pure path helpers for file swapping (the `CLEO/Replace` folder). No game or OS access, so they
//! are unit-tested on the host (tools/port-tests).
//!
//! 2.2.21's `find_absolute_path` (0x1000341a0) returns `[NSBundle mainBundle].resourcePath + "/" +
//! normalise(relative path)`, where `normalise` (0x1000276dc) turns `\` into `/`, strips `./` and
//! applies a locale ctype case conversion. CLEO 2.6.1 compared the game's absolute path with a key
//! built from `current_exe()`, which can differ in prefix (`/private/var/...` vs `/var/...`) and
//! case. Both sides are now reduced to the same key: the path *inside the app bundle*, lower-case,
//! with `/` separators. The prefix and case no longer matter.

/// Normalises a relative game path: `/` separators, no empty or `.` components, lower-case.
/// Returns `None` for an empty path or one containing `..`.
pub fn normalise_relative(path: &str) -> Option<String> {
    let replaced = path.replace('\\', "/");
    let mut parts = vec![];

    for part in replaced.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            p => parts.push(p.to_lowercase()),
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// The swap key for an absolute path inside the app bundle: everything after the last
/// `<name>.app/` component, normalised. `None` if the path is not inside an `.app` bundle.
pub fn bundle_relative_key(absolute: &str) -> Option<String> {
    let unified = absolute.replace('\\', "/");
    let lower = unified.to_lowercase();

    // Find the last path component that ends in ".app".
    let mut search_end = lower.len();
    while let Some(pos) = lower[..search_end].rfind(".app/") {
        let component_start = lower[..pos].rfind('/').map(|i| i + 1).unwrap_or(0);
        if pos > component_start {
            return normalise_relative(&unified[pos + ".app/".len()..]);
        }
        search_end = pos;
    }

    None
}

/// For a file under the `CLEO/Replace` folder, the path of the game file it replaces, relative to
/// the bundle and normalised. `components` are the file's path components; the first `Replace`
/// component (case-insensitive) directly after a `CLEO` component marks the start. `None` if there
/// is no such pair or nothing after it.
pub fn replace_relative_key<'a>(components: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let parts: Vec<&str> = components.into_iter().collect();

    let start = parts
        .windows(2)
        .position(|w| w[0].eq_ignore_ascii_case("cleo") && w[1].eq_ignore_ascii_case("replace"))?;

    normalise_relative(&parts[start + 2..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_prefix_case_and_separators() {
        let a = "/private/var/containers/Bundle/Application/ABC/gtasa.app/DATA/gta.dat";
        let b = "/var/containers/Bundle/Application/ABC/gtasa.app/data\\GTA.DAT";
        assert_eq!(bundle_relative_key(a).as_deref(), Some("data/gta.dat"));
        assert_eq!(bundle_relative_key(a), bundle_relative_key(b));
    }

    #[test]
    fn bundle_root_files() {
        let p = "/var/containers/Bundle/Application/ABC/gtasa.app/handling.cfg";
        assert_eq!(bundle_relative_key(p).as_deref(), Some("handling.cfg"));
    }

    #[test]
    fn not_in_a_bundle() {
        assert_eq!(bundle_relative_key("/var/mobile/Documents/x.dat"), None);
        assert_eq!(
            bundle_relative_key("/var/x/.app/y"),
            None,
            "'.app' alone is not a bundle"
        );
    }

    #[test]
    fn last_bundle_component_wins() {
        let p = "/a/outer.app/Frameworks/inner.app/file.txt";
        assert_eq!(bundle_relative_key(p).as_deref(), Some("file.txt"));
    }

    #[test]
    fn replace_folder_paths() {
        let c = [
            "var",
            "mobile",
            "Documents",
            "CLEO",
            "Replace",
            "Data",
            "gta.dat",
        ];
        assert_eq!(replace_relative_key(c).as_deref(), Some("data/gta.dat"));
        let c = ["CLEO", "replace", "handling.cfg"];
        assert_eq!(replace_relative_key(c).as_deref(), Some("handling.cfg"));
        assert_eq!(replace_relative_key(["CLEO", "x.csa"]), None);
        assert_eq!(replace_relative_key(["CLEO", "Replace"]), None);
        assert_eq!(
            replace_relative_key(["replace", "x.dat"]),
            None,
            "needs CLEO/Replace"
        );
    }

    #[test]
    fn rejects_parent_components() {
        assert_eq!(normalise_relative("../etc/passwd"), None);
        assert_eq!(normalise_relative("a/../b"), None);
        assert_eq!(normalise_relative("./A//B"), Some("a/b".into()));
    }
}
