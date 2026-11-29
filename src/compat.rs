//! Game executable identification and the gate that decides whether CLEO may install anything.
//!
//! CLEO's addresses (`crate::addr`) belong to exactly one game executable. Before any hook is
//! installed or any game memory is touched, `check()`:
//!
//!   1. finds the loaded image whose Mach-O file type is MH_EXECUTE and whose file name is `gtasa`
//!      (instead of guessing an image index, which is wrong under some injectors),
//!   2. reads its LC_UUID from the header in memory and requires it to equal `addr::SUPPORTED_UUID`,
//!   3. reads every section of the image and requires each address in `addr::ALL`, together with
//!      the bytes CLEO uses from it, to lie inside a section of the kind it is declared as
//!      (code in `__text`, import stubs in `__stubs`, strings in `__cstring`, data in the data
//!      sections).
//!
//! If any step fails, CLEO installs no hooks at all and does not touch game memory. There is no
//! fallback that matches by version string.
//!
//! Nothing here reads or modifies the game's files on disk; the header is read from the game's
//! own memory inside the game's own process.

use once_cell::sync::OnceCell;
use std::ffi::CStr;
use std::os::raw::c_char;

use crate::addr;
use crate::sections::{validate_addresses, Section};

const MH_MAGIC_64: u32 = 0xfeed_facf;
const MH_EXECUTE: u32 = 0x2;
const LC_SEGMENT_64: u32 = 0x19;
const LC_UUID: u32 = 0x1b;

extern "C" {
    fn _dyld_image_count() -> u32;
    fn _dyld_get_image_header(image_index: u32) -> *const MachHeader64;
    fn _dyld_get_image_vmaddr_slide(image_index: u32) -> isize;
    fn _dyld_get_image_name(image_index: u32) -> *const c_char;
}

#[repr(C)]
struct MachHeader64 {
    magic: u32,
    cputype: i32,
    cpusubtype: i32,
    filetype: u32,
    ncmds: u32,
    sizeofcmds: u32,
    flags: u32,
    reserved: u32,
}

#[repr(C)]
struct LoadCommand {
    cmd: u32,
    cmdsize: u32,
}

#[repr(C)]
struct SegmentCommand64 {
    cmd: u32,
    cmdsize: u32,
    segname: [u8; 16],
    vmaddr: u64,
    vmsize: u64,
    fileoff: u64,
    filesize: u64,
    maxprot: i32,
    initprot: i32,
    nsects: u32,
    flags: u32,
}

#[repr(C)]
struct Section64 {
    sectname: [u8; 16],
    segname: [u8; 16],
    addr: u64,
    size: u64,
    offset: u32,
    align: u32,
    reloff: u32,
    nreloc: u32,
    flags: u32,
    reserved1: u32,
    reserved2: u32,
    reserved3: u32,
}

#[repr(C)]
struct UuidCommand {
    cmd: u32,
    cmdsize: u32,
    uuid: [u8; 16],
}

/// The running game executable.
#[derive(Debug, Clone)]
pub struct GameImage {
    pub index: u32,
    pub path: String,
    pub slide: usize,
    pub uuid: Option<[u8; 16]>,
    pub sections: Vec<Section>,
}

fn fixed_name(raw: &[u8; 16]) -> String {
    let len = raw.iter().position(|&b| b == 0).unwrap_or(16);
    String::from_utf8_lossy(&raw[..len]).into_owned()
}

pub fn uuid_hex(uuid: &[u8; 16]) -> String {
    uuid.iter().map(|b| format!("{b:02X}")).collect()
}

/// Reads the UUID and all sections from an in-memory Mach-O header.
///
/// Safety: `header` must point to a loaded 64-bit Mach-O image, as handed out by dyld.
unsafe fn read_load_commands(header: *const MachHeader64) -> (Option<[u8; 16]>, Vec<Section>) {
    let mut uuid = None;
    let mut sections = Vec::new();

    let ncmds = (*header).ncmds;
    let sizeofcmds = (*header).sizeofcmds as usize;
    let first = (header as *const u8).add(std::mem::size_of::<MachHeader64>());
    let mut offset = 0usize;

    for _ in 0..ncmds {
        if offset + std::mem::size_of::<LoadCommand>() > sizeofcmds {
            log::error!("load commands run past sizeofcmds; stopping");
            break;
        }

        let lc = first.add(offset) as *const LoadCommand;
        let cmdsize = (*lc).cmdsize as usize;

        if cmdsize < std::mem::size_of::<LoadCommand>() || offset + cmdsize > sizeofcmds {
            log::error!("malformed load command at offset {offset}; stopping");
            break;
        }

        match (*lc).cmd {
            LC_SEGMENT_64 if cmdsize >= std::mem::size_of::<SegmentCommand64>() => {
                let seg = lc as *const SegmentCommand64;
                let nsects = (*seg).nsects as usize;
                let needed = std::mem::size_of::<SegmentCommand64>()
                    + nsects * std::mem::size_of::<Section64>();

                if needed > cmdsize {
                    log::error!("segment command at offset {offset} is too small for its sections");
                } else {
                    let sects = (seg as *const u8).add(std::mem::size_of::<SegmentCommand64>())
                        as *const Section64;

                    for i in 0..nsects {
                        let s = &*sects.add(i);
                        let start = s.addr as usize;
                        sections.push(Section {
                            segment: fixed_name(&s.segname),
                            name: fixed_name(&s.sectname),
                            start,
                            end: start.saturating_add(s.size as usize),
                        });
                    }
                }
            }
            LC_UUID if cmdsize >= std::mem::size_of::<UuidCommand>() => {
                uuid = Some((*(lc as *const UuidCommand)).uuid);
            }
            _ => {}
        }

        offset += cmdsize;
    }

    (uuid, sections)
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn find_game_image() -> Result<GameImage, String> {
    let count = unsafe { _dyld_image_count() };
    let mut found: Option<GameImage> = None;

    for index in 0..count {
        let header = unsafe { _dyld_get_image_header(index) };
        if header.is_null() {
            continue;
        }

        let (magic, filetype) = unsafe { ((*header).magic, (*header).filetype) };
        if magic != MH_MAGIC_64 || filetype != MH_EXECUTE {
            continue;
        }

        let name_ptr = unsafe { _dyld_get_image_name(index) };
        let path = if name_ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(name_ptr).to_string_lossy().into_owned() }
        };

        if file_name(&path) != addr::GAME_EXECUTABLE {
            log::warn!("ignoring executable image {index} ({path}): not the game executable");
            continue;
        }

        if found.is_some() {
            return Err("more than one game executable image is loaded; refusing".into());
        }

        let slide = unsafe { _dyld_get_image_vmaddr_slide(index) };
        if slide < 0 {
            return Err(format!(
                "game image has a negative slide ({slide:#x}); refusing"
            ));
        }

        let (uuid, sections) = unsafe { read_load_commands(header) };

        found = Some(GameImage {
            index,
            path,
            slide: slide as usize,
            uuid,
            sections,
        });
    }

    found.ok_or_else(|| {
        format!(
            "no loaded MH_EXECUTE image named '{}'",
            addr::GAME_EXECUTABLE
        )
    })
}

static GAME_IMAGE: OnceCell<GameImage> = OnceCell::new();

/// The validated game image. `None` until `check()` has succeeded.
pub fn game_image() -> Option<&'static GameImage> {
    GAME_IMAGE.get()
}

/// Identifies the game and validates every address. Must succeed before CLEO installs any hook
/// or touches any game memory.
pub fn check() -> Result<&'static GameImage, String> {
    if let Some(image) = GAME_IMAGE.get() {
        return Ok(image);
    }

    let image = find_game_image()?;

    log::info!("game executable: {} (image {})", image.path, image.index);
    log::info!("game ASLR slide: {:#x}", image.slide);

    let uuid = image
        .uuid
        .as_ref()
        .ok_or("game executable has no LC_UUID; refusing")?;
    let uuid = uuid_hex(uuid);
    log::info!("game executable UUID: {uuid}");

    if uuid != addr::SUPPORTED_UUID {
        return Err(format!(
            "game executable UUID {uuid} is not the supported build ({}). CLEO's addresses belong \
             only to that build, so CLEO will stay disabled",
            addr::SUPPORTED_UUID
        ));
    }

    for s in &image.sections {
        log::debug!("  {},{} {:#x}..{:#x}", s.segment, s.name, s.start, s.end);
    }

    let failures = validate_addresses(&image.sections, addr::ALL);
    if !failures.is_empty() {
        return Err(format!(
            "{} address(es) failed section validation: {}",
            failures.len(),
            failures.join("; ")
        ));
    }

    log::info!(
        "all {} addresses validated against their sections",
        addr::ALL.len()
    );

    Ok(GAME_IMAGE.get_or_init(|| image))
}
