//! Implementation for CLEO's file swapping functionality.

use lazy_static::lazy_static;
use std::collections::HashMap;
use std::sync::Mutex;

pub use super::cxx_string::CxxString;

lazy_static! {
    static ref PATH_SWAPS: Mutex<HashMap<String, String>> = Mutex::new(HashMap::new());
}

fn swap_path(game_path: &str) -> String {
    if let Some(swapped) = PATH_SWAPS.lock().unwrap().get(game_path) {
        swapped.clone()
    } else {
        game_path.to_string()
    }
}

pub fn get_game_path() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

fn path_in_game_dir(path: &impl AsRef<std::path::Path>) -> Option<std::path::PathBuf> {
    let name = path.as_ref().file_name()?.to_str()?.to_string();

    let mut path = get_game_path()?;
    path.push(name);

    Some(path)
}

/// Resolves a game-relative path (e.g. `TEXDB\GTA_INT.IMG`) inside the game's bundle, keeping
/// its directories and matching each component case-insensitively.
///
/// 2.6.1 kept only the file name, which cannot tell `MODELS\GTA_INT.IMG` from
/// `TEXDB\GTA_INT.IMG` and cannot find archives in subfolders.
fn resolve_in_game_dir(game_path: &str) -> Option<std::path::PathBuf> {
    let mut current = get_game_path()?;

    let normalised = game_path.replace('\\', "/");
    let components: Vec<&str> = normalised
        .split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .collect();

    if components.is_empty() || components.iter().any(|c| *c == "..") {
        return None;
    }

    for component in components {
        let exact = current.join(component);

        if exact.exists() {
            current = exact;
            continue;
        }

        let found = std::fs::read_dir(&current)
            .ok()?
            .filter_map(|e| e.ok())
            .find(|e| {
                e.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(component)
            })?;

        current = found.path();
    }

    Some(current)
}

// Used when we need to open a game file that could potentially have been swapped.
pub fn find_absolute_path(path: &impl AsRef<str>) -> Option<String> {
    let resolved = resolve_in_game_dir(path.as_ref())?;
    Some(swap_path(resolved.display().to_string().as_str()))
}

type OperatorNew = extern "C" fn(usize) -> *mut u8;
type OperatorDelete = extern "C" fn(*mut u8);

/// Hook for the game's `find_absolute_path`.
///
/// 2.2.21 signature (batch 2, entry #7; verified at the call site 0x100034650..0x100034660):
///
/// ```text
/// std::string find_absolute_path(int location /*w0*/, std::string& path /*x1*/, int flag /*w2*/)
///                                   // result written to the std::string at x8
/// ```
///
/// The function also rewrites `path` in place; the caller still owns and destroys it. CLEO only
/// passes `path` through and never touches it.
///
/// Ownership of the result: the original's result belongs to us. If CLEO keeps it, it is moved
/// (returned) unchanged. If CLEO swaps the path, the original result's heap buffer (if any) is
/// freed with the game's `operator delete` and a new string is built whose buffer (if any) comes
/// from the game's `operator new`, because the game will destroy the string we return.
pub extern "C" fn find_absolute_path_c(
    location: i32,
    path: *mut CxxString,
    flag: i32,
) -> CxxString {
    let original = crate::call_original!(crate::targets::find_absolute_path, location, path, flag);

    let resolved = match std::str::from_utf8(unsafe { original.as_bytes() }) {
        Ok(s) => s,
        Err(_) => return original,
    };

    let final_path = swap_path(resolved);

    if final_path == resolved {
        return original;
    }

    let operator_new: OperatorNew = crate::hook::slide(crate::addr::CXX_OPERATOR_NEW);
    let operator_delete: OperatorDelete = crate::hook::slide(crate::addr::CXX_OPERATOR_DELETE);

    match CxxString::from_bytes(final_path.as_bytes(), |n| operator_new(n)) {
        Some(replacement) => {
            log::info!("Swapping '{resolved}' for '{final_path}'");
            original.free_with(|p| operator_delete(p));
            replacement
        }
        None => {
            log::error!("Could not build swapped path '{final_path}'; using the original");
            original
        }
    }
}

pub fn load_replacement(path: &impl AsRef<std::path::Path>) -> eyre::Result<()> {
    // fixme: File replacements should not be case-sensitive.
    let game_file_path = path_in_game_dir(path).unwrap();

    if !game_file_path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!(
                "target file '{}' does not exist (you may need to change the capitalisation)",
                game_file_path.display()
            ),
        )
        .into());
    }

    PATH_SWAPS.lock().unwrap().insert(
        game_file_path.display().to_string(),
        path.as_ref().display().to_string(),
    );

    Ok(())
}

pub fn init() {
    log::info!("installing file swap hook...");
    crate::targets::find_absolute_path::install(find_absolute_path_c);
}
