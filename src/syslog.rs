//! Messages to the device's system log (visible in macOS Console when the device is connected).
//!
//! CLEO's own log file lives in the game's Documents folder, and it can only be written once that
//! folder has been found. These messages go to the system log instead, so a failure to start can
//! still be diagnosed: every message starts with "CLEO:" so it can be found with a search.

use std::ffi::c_void;

type CFStringRef = *const c_void;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

extern "C" {
    fn CFStringCreateWithBytes(
        alloc: *const c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external_representation: u8,
    ) -> CFStringRef;
    fn CFRelease(cf: *const c_void);
    fn NSLog(format: CFStringRef, ...);
}

fn cf_string(text: &str) -> CFStringRef {
    // SAFETY: the pointer and length describe `text`, which is valid UTF-8 for this call.
    unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            text.as_ptr(),
            text.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
            0,
        )
    }
}

/// Writes `CLEO: <message>` to the system log. Never panics; if a string can't be created the
/// message is skipped.
pub fn write(message: &str) {
    let format = cf_string("CLEO: %@");
    let text = cf_string(message);

    if !format.is_null() && !text.is_null() {
        // SAFETY: `format` is a valid CFString with exactly one `%@` conversion, and `text` is a
        // valid CFString object for it.
        unsafe { NSLog(format, text) };
    }

    // SAFETY: each pointer is either null or a CFString created above and not yet released.
    unsafe {
        if !text.is_null() {
            CFRelease(text);
        }
        if !format.is_null() {
            CFRelease(format);
        }
    }
}
