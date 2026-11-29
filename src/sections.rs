//! Section-aware address validation. Pure code with no game or OS dependencies, so it can be
//! unit-tested on any host (see tools/port-tests).

use crate::addr;

/// An unslid section address range.
#[derive(Debug, Clone)]
pub struct Section {
    pub segment: String,
    pub name: String,
    pub start: usize,
    pub end: usize,
}

/// Returns the section containing all of `[addr, addr + size)` among those allowed for `kind`.
pub fn find_section<'a>(
    sections: &'a [Section],
    entry: &addr::Entry,
) -> Result<&'a Section, String> {
    let end = entry
        .addr
        .checked_add(entry.size)
        .ok_or_else(|| format!("{} ({:#x}): size overflows", entry.name, entry.addr))?;

    for (seg, sect) in entry.kind.sections() {
        for s in sections
            .iter()
            .filter(|s| s.segment == *seg && s.name == *sect)
        {
            if entry.addr >= s.start && end <= s.end {
                return Ok(s);
            }
        }
    }

    Err(format!(
        "{} ({:#x}..{:#x}) is not inside an allowed {:?} section {:?}",
        entry.name,
        entry.addr,
        end,
        entry.kind,
        entry.kind.sections()
    ))
}

/// Validates every entry in `entries` against `sections`. Returns all failures.
pub fn validate_addresses(sections: &[Section], entries: &[addr::Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| find_section(sections, e).err())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seg: &str, name: &str, start: usize, size: usize) -> Section {
        Section {
            segment: seg.into(),
            name: name.into(),
            start,
            end: start + size,
        }
    }

    /// Section table of the 2.2.21 executable (from its load commands).
    fn sections_2_2_21() -> Vec<Section> {
        vec![
            s("__TEXT", "__text", 0x100008000, 0x43594c),
            s("__TEXT", "__stubs", 0x10043d94c, 0x102c),
            s("__TEXT", "__stub_helper", 0x10043e978, 0x1008),
            s("__TEXT", "__objc_stubs", 0x10043f980, 0x1c80),
            s("__TEXT", "__const", 0x100455860, 0x17a3e),
            s("__TEXT", "__cstring", 0x10046f3a0, 0x17f6d),
            s("__DATA_CONST", "__got", 0x100498000, 0x390),
            s("__DATA_CONST", "__const", 0x1004987b0, 0x1c170),
            s("__DATA", "__la_symbol_ptr", 0x1004b8000, 0xaa0),
            s("__DATA", "__data", 0x1004bb910, 0x2eb34),
            s("__DATA", "__bss", 0x1004ea740, 0x18cb20),
            s("__DATA", "__common", 0x100677280, 0x2b19bc),
        ]
    }

    #[test]
    fn every_address_is_in_its_section() {
        let failures = validate_addresses(&sections_2_2_21(), addr::ALL);
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn stubs_are_accepted_as_stubs_but_not_as_code() {
        let secs = sections_2_2_21();
        let new = addr::ALL
            .iter()
            .find(|e| e.name == "CXX_OPERATOR_NEW")
            .unwrap();
        assert_eq!(find_section(&secs, new).unwrap().name, "__stubs");

        let as_code = addr::Entry {
            kind: addr::Kind::Code,
            ..*new
        };
        assert!(find_section(&secs, &as_code).is_err());
    }

    #[test]
    fn rejects_wrong_kind_and_overrun() {
        let secs = sections_2_2_21();
        // A data address declared as code.
        let bad = addr::Entry {
            name: "x",
            addr: addr::GAME_STATE,
            size: 4,
            kind: addr::Kind::Code,
        };
        assert!(find_section(&secs, &bad).is_err());
        // A range running past the end of __text.
        let over = addr::Entry {
            name: "y",
            addr: 0x10043d94c - 8,
            size: 16,
            kind: addr::Kind::Code,
        };
        assert!(find_section(&secs, &over).is_err());
        // An address in no section at all.
        let none = addr::Entry {
            name: "z",
            addr: 0x100000000,
            size: 4,
            kind: addr::Kind::Code,
        };
        assert!(find_section(&secs, &none).is_err());
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = addr::ALL.iter().map(|e| e.name).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n);
    }
}
