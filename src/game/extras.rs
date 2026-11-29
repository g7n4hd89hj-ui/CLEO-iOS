//! Provides CLEO's extra features (60 FPS, FPS counter, etc.).

use libc::c_char;

use crate::{
    call_original, hook,
    meta::settings::{FpsVisibility, Options},
    targets,
};
use std::ffi::CStr;

// The frame limiter (DoGameState, 0x10043ab58) stores the game's own cap in RsGlobal.frameLimit
// (0x10043ae9c or 0x10043b17c), then calls CTimer::GetCurrentTimeInCycles (0x10043aea0) and
// CTimer::GetCyclesPerMillisecond, then reads the cap (0x10043aee8). This hook is on
// GetCurrentTimeInCycles in 2.2.21 (GetCyclesPerMillisecond is too small to hook), so the value
// written here is the one enforced. The original's return value is passed through unchanged.
fn cycles_per_millisecond() -> u32 {
    let fps_cap = Options::get().fps_lock.fps();

    unsafe {
        *hook::slide::<*mut u32>(crate::addr::FPS_CAP) = fps_cap;
    }

    call_original!(targets::cycles_per_millisecond)
}

fn idle(p1: u64, p2: u64) {
    let show_fps = matches!(Options::get().fps_visibility, FpsVisibility::Visible);

    unsafe {
        *hook::slide::<*mut bool>(crate::addr::SHOW_FPS) = show_fps;
    }

    call_original!(targets::idle, p1, p2);
}

#[repr(C)]
struct Rgba {
    red: u8,
    green: u8,
    blue: u8,
    alpha: u8,
}

fn display_fps() {
    let delta_time = crate::hook::slide::<fn() -> u32>(crate::addr::OS_TIME_MS)();

    // 2.2.21 stores the ring index as a u32 (2.2 used a 64-bit value); writing 8 bytes here
    // would overwrite the 4 bytes after it.
    let current_delta = crate::hook::slide::<*mut u32>(crate::addr::FPS_RING_INDEX);
    let new_delta_index = unsafe { current_delta.read() } % 40;

    unsafe {
        current_delta.write(current_delta.read().wrapping_add(1));
    }

    let delta_times: *mut u32 = crate::hook::slide(crate::addr::FPS_RING_BUFFER);

    unsafe {
        delta_times.add(new_delta_index as usize).write(delta_time);
    }

    // eq: CFont::SetBackground(...)
    crate::hook::slide::<fn(u8, u8)>(crate::addr::FONT_SET_BACKGROUND)(1, 0);

    // eq: CFont::SetBackgroundColor(...)
    crate::hook::slide::<fn(*const Rgba)>(crate::addr::FONT_SET_BACKGROUND_COLOUR)(&Rgba {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 180,
    });

    // eq: CFont::SetScale(...)
    crate::hook::slide::<fn(f32)>(crate::addr::FONT_SET_SCALE)(1.12);

    // eq: CFont::SetOrientation(...)
    crate::hook::slide::<fn(u32)>(crate::addr::FONT_SET_ORIENTATION)(0);

    // eq: CFont::SetJustify(...)
    crate::hook::slide::<fn(u8)>(crate::addr::FONT_SET_JUSTIFY)(0);

    // eq: CFont::SetCentreSize(...)
    crate::hook::slide::<fn(f32)>(crate::addr::FONT_SET_CENTRE_SIZE)(200.0);

    // eq: CFont::SetProportional(...)
    crate::hook::slide::<fn(u8)>(crate::addr::FONT_SET_PROPORTIONAL)(0);

    // eq: CFont::SetFontStyle(...)
    crate::hook::slide::<fn(u8)>(crate::addr::FONT_SET_FONT_STYLE)(1);

    // eq: CFont::SetEdge(...)
    crate::hook::slide::<fn(u8)>(crate::addr::FONT_SET_EDGE)(0);

    // eq: CFont::SetColor(...)
    crate::hook::slide::<fn(*const Rgba)>(crate::addr::FONT_SET_COLOUR)(&Rgba {
        red: 9,
        green: 243,
        blue: 11,
        alpha: 255,
    });

    let fps = unsafe {
        let index = current_delta.read();
        let delta_last_frame = *delta_times.add((index.wrapping_sub(1) % 40) as usize);
        let delta_this_frame = *delta_times.add((index % 40) as usize);
        let delta = delta_last_frame.wrapping_sub(delta_this_frame);

        39000.0 / delta as f32
    };

    // CFont::PrintString expects UTF16, so encode our FPS string as such.
    let mut bytes: Vec<u16> = format!("FPS: {fps:.2}").encode_utf16().collect();
    bytes.push(0);

    let (x, y) = unsafe {
        let screen_wide = *crate::hook::slide::<*const i32>(crate::addr::SCREEN_WIDTH);
        let screen_high = *crate::hook::slide::<*const i32>(crate::addr::SCREEN_HEIGHT);

        (screen_wide as f32 * 0.5, screen_high as f32 * 0.05)
    };

    // eq: CFont::PrintString(...)
    crate::hook::slide::<fn(f32, f32, *const u16)>(crate::addr::FONT_PRINT_STRING)(
        x,
        y,
        bytes.as_ptr(),
    );
}

/// Soft hook for `LoadingScreen(msg1, msg2, msg3)`.
///
/// In 2.2.21, 9 of the 33 callers pass a NULL `msg1`, 10 pass a NULL `msg2`, and all pass a NULL
/// `msg3`, so every pointer is checked. The original must run: it always continues into the
/// loading-screen update (tail call to 0x100219020). 2.6.1 replaced it (hard hook) and read both
/// strings unconditionally.
fn set_loading_messages(msg_1: *const c_char, msg_2: *const c_char, msg_3: *const c_char) {
    fn text(p: *const c_char) -> &'static str {
        if p.is_null() {
            ""
        } else {
            unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("???")
        }
    }

    log::info!("{}: {}", text(msg_1), text(msg_2));

    call_original!(targets::loading_messages, msg_1, msg_2, msg_3);
}

// fn height_above_ceiling(veh: usize, f: f32, flight_model: usize) -> f32 {
//     if Settings::shared().no_ceiling.load(Ordering::SeqCst) {
//         -1.0
//     } else {
//         call_original!(targets::height_above_ceiling, veh, f, flight_model)
//     }
// }

pub fn init() {
    log::info!("installing extra hooks...");

    targets::idle::install(idle);
    targets::cycles_per_millisecond::install(cycles_per_millisecond);

    // The 2.6.1 debug shader hooks are not ported: their addresses belong to 2.2 only and must
    // never be hooked on 2.2.21, with or without the `debug` feature.

    targets::display_fps::install(display_fps);
    targets::loading_messages::install(set_loading_messages);
}
