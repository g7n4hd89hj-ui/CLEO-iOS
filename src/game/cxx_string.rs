//! A minimal, ABI-exact view of the game's `std::string` (libc++, arm64 iOS).
//!
//! GTA SA 2.2.21's `find_absolute_path` returns a `std::string` by value and takes one by
//! reference, so CLEO has to read and build these objects itself.
//!
//! Layout, as used by the game's own code (checked in the 2.2.21 executable at 0x1000341cc,
//! 0x1000341f8, 0x10003462c and 0x100034664). This is libc++'s "alternate" layout, used by Apple
//! on arm64. The object is 24 bytes, 8-byte aligned:
//!
//! ```text
//! long form  (bit 7 of byte 23 set):
//!   +0x00  char*  data        heap buffer from operator new
//!   +0x08  usize  size        number of characters, not counting the terminating NUL
//!   +0x10  usize  cap | 1<<63 allocation size in bytes (capacity + 1), long flag in bit 63;
//!                             the game allocates (len | 0xf) + 1 bytes
//!
//! short form (bit 7 of byte 23 clear):
//!   +0x00  char[23]           characters followed by NUL (at most 22 characters)
//!   +0x17  u8     size        number of characters (0..=22)
//! ```
//!
//! Ownership rules followed here:
//! * A long string's buffer belongs to the string object. The game frees it with
//!   `operator delete(void*)` (`__ZdlPv`) when the object is destroyed, so any buffer CLEO puts in
//!   a string that the game will destroy must come from the game's `operator new` (`__Znwm`).
//! * A string returned by value belongs to the caller. CLEO receives the original function's
//!   result, and if it replaces it, it must free the old buffer with `operator delete` and return
//!   a new object; it must never free a buffer twice or return a buffer it does not own.
//! * Moving a string is a bitwise copy of the 24 bytes (no self-pointers in this layout), after
//!   which the source must not be destroyed.

/// The game's `std::string`. Returned in memory through x8 under the AArch64 C ABI (it is larger
/// than 16 bytes), which is why every function using it must be `extern "C"`.
#[repr(C, align(8))]
#[derive(Debug)]
pub struct CxxString {
    words: [usize; 3],
}

const _: () = assert!(std::mem::size_of::<CxxString>() == 24);
const _: () = assert!(std::mem::align_of::<CxxString>() == 8);

/// Longest string that fits in the short form.
pub const SHORT_CAPACITY: usize = 22;

const LONG_FLAG: usize = 1 << (usize::BITS - 1);

impl CxxString {
    fn byte(&self, i: usize) -> u8 {
        debug_assert!(i < 24);
        unsafe { *(self.words.as_ptr() as *const u8).add(i) }
    }

    /// `true` if the string uses a heap buffer.
    pub fn is_long(&self) -> bool {
        self.byte(23) & 0x80 != 0
    }

    pub fn len(&self) -> usize {
        if self.is_long() {
            self.words[1]
        } else {
            (self.byte(23) & 0x7f) as usize
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn data_ptr(&self) -> *const u8 {
        if self.is_long() {
            self.words[0] as *const u8
        } else {
            self.words.as_ptr() as *const u8
        }
    }

    /// The characters, without the terminating NUL.
    ///
    /// Safety: the object must be a valid `std::string` (a long string's buffer must be live).
    pub unsafe fn as_bytes(&self) -> &[u8] {
        std::slice::from_raw_parts(self.data_ptr(), self.len())
    }

    /// Builds a string with the contents of `bytes`, allocating a long buffer with `alloc` if it
    /// does not fit the short form.
    ///
    /// `alloc` must be the game's `operator new` for any string the game will destroy.
    /// Returns `None` if `bytes` contains a NUL or the allocation fails.
    pub fn from_bytes(bytes: &[u8], alloc: impl FnOnce(usize) -> *mut u8) -> Option<CxxString> {
        if bytes.contains(&0) {
            return None;
        }

        let mut s = CxxString { words: [0; 3] };

        if bytes.len() <= SHORT_CAPACITY {
            unsafe {
                let p = s.words.as_mut_ptr() as *mut u8;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                // The NUL terminator is already there (zeroed), and so is bit 7 of byte 23.
                *p.add(23) = bytes.len() as u8;
            }
            return Some(s);
        }

        // Same size the game's own libc++ code allocates (0x100034618..0x10003462c):
        // `(len | 0xf) + 1`, i.e. rounded up to a multiple of 16 and always > len.
        let alloc_size = (bytes.len() | 0xf).checked_add(1)?;
        if alloc_size & LONG_FLAG != 0 {
            return None;
        }

        let buf = alloc(alloc_size);
        if buf.is_null() {
            return None;
        }

        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len());
            *buf.add(bytes.len()) = 0;
        }

        s.words[0] = buf as usize;
        s.words[1] = bytes.len();
        s.words[2] = alloc_size | LONG_FLAG;
        Some(s)
    }

    /// Releases this string's heap buffer (if it has one) with `dealloc` and consumes it.
    ///
    /// `dealloc` must be the game's `operator delete` for a buffer the game allocated.
    pub fn free_with(self, dealloc: impl FnOnce(*mut u8)) {
        if self.is_long() {
            let p = self.words[0] as *mut u8;
            if !p.is_null() {
                dealloc(p);
            }
        }
        // Nothing else to do: the object itself is plain memory.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn alloc_tracked(log: &RefCell<Vec<usize>>) -> impl FnOnce(usize) -> *mut u8 + '_ {
        move |n| {
            log.borrow_mut().push(n);
            unsafe { libc_like_alloc(n) }
        }
    }

    unsafe fn libc_like_alloc(n: usize) -> *mut u8 {
        let layout = std::alloc::Layout::from_size_align(n, 1).unwrap();
        std::alloc::alloc(layout)
    }

    #[test]
    fn short_form_matches_libcxx_layout() {
        let s = CxxString::from_bytes(b"gta3.img", |_| panic!("no alloc for short")).unwrap();
        assert!(!s.is_long());
        assert_eq!(s.len(), 8);
        let raw: [u8; 24] = unsafe { std::mem::transmute_copy(&s) };
        assert_eq!(&raw[..8], b"gta3.img");
        assert_eq!(raw[8], 0, "NUL terminator");
        assert_eq!(raw[23], 8, "size byte, long bit clear");
        assert_eq!(unsafe { s.as_bytes() }, b"gta3.img");
    }

    #[test]
    fn boundary_22_is_short_23_is_long() {
        let b22 = [b'a'; 22];
        let s = CxxString::from_bytes(&b22, |_| panic!()).unwrap();
        assert!(!s.is_long());
        assert_eq!(s.len(), 22);

        let log = RefCell::new(vec![]);
        let b23 = [b'b'; 23];
        let l = CxxString::from_bytes(&b23, alloc_tracked(&log)).unwrap();
        assert!(l.is_long());
        assert_eq!(l.len(), 23);
        assert_eq!(
            *log.borrow(),
            vec![32],
            "(23 | 0xf) + 1, as the game allocates"
        );
        assert_eq!(unsafe { l.as_bytes() }, &b23[..]);
        let raw: [usize; 3] = unsafe { std::mem::transmute_copy(&l) };
        assert_eq!(raw[1], 23);
        assert_eq!(raw[2], 32 | LONG_FLAG);
        unsafe { assert_eq!(*(raw[0] as *const u8).add(23), 0, "NUL terminated") };
        let freed = RefCell::new(0usize);
        l.free_with(|p| {
            *freed.borrow_mut() += 1;
            unsafe { std::alloc::dealloc(p, std::alloc::Layout::from_size_align(32, 1).unwrap()) }
        });
        assert_eq!(*freed.borrow(), 1);
    }

    #[test]
    fn reads_game_built_long_string() {
        // Emulate a string the game built: long, flag in bit 63 of the third word.
        let text = b"/var/containers/Bundle/Application/X/gtasa.app/texdb/gta3.img";
        let mut buf = text.to_vec();
        buf.push(0);
        let s = CxxString {
            words: [buf.as_ptr() as usize, text.len(), (buf.len()) | LONG_FLAG],
        };
        assert!(s.is_long());
        assert_eq!(unsafe { s.as_bytes() }, &text[..]);
        std::mem::forget(s);
    }

    #[test]
    fn short_strings_free_nothing() {
        let s = CxxString::from_bytes(b"x", |_| panic!()).unwrap();
        s.free_with(|_| panic!("short strings own no buffer"));
    }

    #[test]
    fn allocation_sizes_match_the_game() {
        for len in [23usize, 31, 32, 47, 100] {
            let log = RefCell::new(vec![]);
            let bytes = vec![b'x'; len];
            let s = CxxString::from_bytes(&bytes, alloc_tracked(&log)).unwrap();
            let expected = (len | 0xf) + 1;
            assert_eq!(*log.borrow(), vec![expected], "len {len}");
            assert!(expected > len);
            let raw: [usize; 3] = unsafe { std::mem::transmute_copy(&s) };
            assert_eq!(raw[2], expected | LONG_FLAG);
            s.free_with(|p| unsafe {
                std::alloc::dealloc(p, std::alloc::Layout::from_size_align(expected, 1).unwrap())
            });
        }
    }

    #[test]
    fn rejects_interior_nul() {
        assert!(CxxString::from_bytes(b"a\0b", |_| panic!()).is_none());
    }
}
