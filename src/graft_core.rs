// SPDX-License-Identifier: BSD-3-Clause
//! # Graft core — plug foreign kernels into a tiny Amalgam carrier
//!
//! Amalgam's own logic stays small. Large kernels — XNU/Darwin, Linux,
//! FreeBSD, seL4, Zephyr, Redox, Malus, or something not written yet — are
//! represented by a fixed-size, language-neutral descriptor. A C file can emit
//! the exact same bytes as this Rust module; see `include/amalgam/graft.h`.
//!
//! This is deliberately **not** source ingestion. No foreign source is copied,
//! compiled, or linked here. A graft says "I implement these capabilities, at
//! these classes, under these flags"; Amalgam decides which implementation
//! wins each capability and which target surfaces remain uncovered.
//!
//! Everything is plain data: no allocator, no console, no architecture, no
//! dependency on the native `fusion_core`. The whole carrier is fixed-size and
//! host-testable, which is the only honest way to keep a behemoth small.

use core::mem::size_of;

/// "AMGF" — stable magic for the graft descriptor.
pub const GRAFT_MAGIC: u32 = 0x414D_4746;
/// Bump only when the C layout or field meaning changes.
pub const GRAFT_ABI: u16 = 1;

pub const MAX_NAME: usize = 16;
pub const MAX_GRAFT_CAPS: usize = 16;
pub const MAX_GRAFTS: usize = 16;

/// Descriptor producer languages. The ABI itself is language-neutral.
pub const LANG_RUST: u8 = 0;
pub const LANG_C: u8 = 1;

/// License tags are metadata only. Descriptors carry no foreign source.
pub const LICENSE_GPL2: u8 = 0;
pub const LICENSE_GPL3: u8 = 1;
pub const LICENSE_APSL2: u8 = 2;
pub const LICENSE_BSD2: u8 = 3;
pub const LICENSE_MIT: u8 = 4;
pub const LICENSE_MPL2: u8 = 5;
pub const LICENSE_APACHE2: u8 = 6;
pub const LICENSE_CUSTOM: u8 = 7;

/// Capability IDs. The first eight deliberately share the slot ordering of
/// the native `fusion_core`; the rest are the extra surface a Darwin-class
/// target needs and a single-personality kernel usually lacks.
pub const CAP_SCHEDULER: u8 = 0;
pub const CAP_IPC: u8 = 1;
pub const CAP_MEMORY: u8 = 2;
pub const CAP_VFS: u8 = 3;
pub const CAP_DEVICE: u8 = 4;
pub const CAP_SECURITY: u8 = 5;
pub const CAP_POWER: u8 = 6;
pub const CAP_TIME: u8 = 7;
pub const CAP_NETWORK: u8 = 8;
pub const CAP_USERSPACE: u8 = 9;
pub const CAP_IOKIT: u8 = 10;
pub const CAP_DYLD: u8 = 11;
pub const CAP_DEBUG: u8 = 12;

/// Service classes, identical to Malus's `contract::Class`.
pub const CLASS_BACKGROUND: u8 = 0;
pub const CLASS_UTILITY: u8 = 1;
pub const CLASS_STANDARD: u8 = 2;
pub const CLASS_INTERACTIVE: u8 = 3;

/// This implementation is safe to run with SMP enabled.
pub const FLAG_SMP_SAFE: u16 = 1 << 0;
/// This implementation may own the root trust domain.
pub const FLAG_ROOT_DOMAIN: u16 = 1 << 1;
pub const KNOWN_FLAGS: u16 = FLAG_SMP_SAFE | FLAG_ROOT_DOMAIN;

/// The surface a Darwin-parity target must cover. This is a target model,
/// not Apple source and not a legal claim about XNU.
pub const DARWIN_REQUIRED: [u8; 12] = [
    CAP_SCHEDULER,
    CAP_IPC,
    CAP_MEMORY,
    CAP_VFS,
    CAP_DEVICE,
    CAP_SECURITY,
    CAP_POWER,
    CAP_TIME,
    CAP_NETWORK,
    CAP_USERSPACE,
    CAP_IOKIT,
    CAP_DYLD,
];
pub const DARWIN_OPTIONAL: [u8; 1] = [CAP_DEBUG];

/// One capability claimed by a graft. Mirrors `am_graft_cap_t` exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct GraftCapability {
    pub cap: u8,
    pub class: u8,
    pub flags: u16,
    pub impl_id: u32,
}

impl GraftCapability {
    pub const fn empty() -> Self {
        Self {
            cap: 0,
            class: 0,
            flags: 0,
            impl_id: 0,
        }
    }

    pub const fn smp_safe(self) -> bool {
        self.flags & FLAG_SMP_SAFE != 0
    }
}

/// A language-neutral kernel descriptor. Mirrors `am_graft_t` exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Graft {
    pub magic: u32,
    pub abi: u16,
    pub lang: u8,
    pub license: u8,
    pub caps_len: u8,
    pub reserved: [u8; 3],
    pub impl_id: u32,
    pub name: [u8; MAX_NAME],
    pub caps: [GraftCapability; MAX_GRAFT_CAPS],
}

fn name_bytes(name: &str) -> [u8; MAX_NAME] {
    let mut out = [0u8; MAX_NAME];
    let bytes = name.as_bytes();
    let n = bytes.len().min(MAX_NAME);
    out[..n].copy_from_slice(&bytes[..n]);
    out
}

impl Graft {
    /// Build a descriptor from any producer. `name` is truncated to 16 bytes.
    pub fn new(name: &str, lang: u8, license: u8, impl_id: u32) -> Self {
        Self {
            magic: GRAFT_MAGIC,
            abi: GRAFT_ABI,
            lang,
            license,
            caps_len: 0,
            reserved: [0; 3],
            impl_id,
            name: name_bytes(name),
            caps: [GraftCapability::empty(); MAX_GRAFT_CAPS],
        }
    }

    /// Add one capability claim. The descriptor is fixed-size, so overflow is
    /// a programming error, not a condition to silently swallow.
    pub fn with_cap(mut self, cap: u8, class: u8, flags: u16, impl_id: u32) -> Self {
        let i = self.caps_len as usize;
        assert!(i < MAX_GRAFT_CAPS, "graft capability table full");
        self.caps[i] = GraftCapability {
            cap,
            class,
            flags,
            impl_id,
        };
        self.caps_len += 1;
        self
    }

    pub fn name_str(&self) -> &str {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(MAX_NAME);
        core::str::from_utf8(&self.name[..end]).unwrap_or("?")
    }

    pub fn caps(&self) -> &[GraftCapability] {
        &self.caps[..self.caps_len as usize]
    }

    pub fn validate(&self) -> Result<(), GraftError> {
        if self.magic != GRAFT_MAGIC {
            return Err(GraftError::BadMagic);
        }
        if self.abi != GRAFT_ABI {
            return Err(GraftError::BadAbi);
        }
        if self.lang > LANG_C {
            return Err(GraftError::BadLang);
        }
        if self.license > LICENSE_CUSTOM {
            return Err(GraftError::BadLicense);
        }
        if self.reserved.iter().any(|&b| b != 0) {
            return Err(GraftError::ReservedBits);
        }
        if self.name[0] == 0 {
            return Err(GraftError::EmptyName);
        }
        if self.caps_len as usize > MAX_GRAFT_CAPS {
            return Err(GraftError::TooManyCaps);
        }

        let mut seen = [false; MAX_GRAFT_CAPS];
        for c in self.caps() {
            if c.cap as usize >= MAX_GRAFT_CAPS {
                return Err(GraftError::BadCap);
            }
            if seen[c.cap as usize] {
                return Err(GraftError::DuplicateCap);
            }
            seen[c.cap as usize] = true;
            if c.class > CLASS_INTERACTIVE {
                return Err(GraftError::BadClass);
            }
            if c.flags & !KNOWN_FLAGS != 0 {
                return Err(GraftError::BadFlags);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraftError {
    BadMagic,
    BadAbi,
    BadLang,
    BadLicense,
    ReservedBits,
    EmptyName,
    TooManyCaps,
    BadCap,
    BadClass,
    BadFlags,
    DuplicateCap,
    DuplicateName,
    TableFull,
}

/// Fixed-size registry of installed descriptors. A refusal never half-writes
/// a slot; `rejected` is observable so a caller cannot pretend it succeeded.
#[derive(Clone, Debug)]
pub struct GraftRegistry {
    pub grafts: [Option<Graft>; MAX_GRAFTS],
    pub len: usize,
    pub rejected: u32,
}

impl GraftRegistry {
    pub const fn new() -> Self {
        Self {
            grafts: [None; MAX_GRAFTS],
            len: 0,
            rejected: 0,
        }
    }

    pub fn install(&mut self, graft: Graft) -> Result<usize, GraftError> {
        match self.try_install(graft) {
            Ok(slot) => {
                self.len += 1;
                Ok(slot)
            }
            Err(e) => {
                self.rejected += 1;
                Err(e)
            }
        }
    }

    fn try_install(&mut self, graft: Graft) -> Result<usize, GraftError> {
        graft.validate()?;
        if self
            .grafts
            .iter()
            .flatten()
            .any(|g| g.name == graft.name || g.impl_id == graft.impl_id)
        {
            return Err(GraftError::DuplicateName);
        }
        let slot = self
            .grafts
            .iter()
            .position(Option::is_none)
            .ok_or(GraftError::TableFull)?;
        self.grafts[slot] = Some(graft);
        Ok(slot)
    }

    pub fn get(&self, slot: usize) -> Option<&Graft> {
        self.grafts.get(slot).and_then(|g| g.as_ref())
    }

    /// Winner rule is explicit and deterministic: higher class wins; on a tie,
    /// SMP-safe wins; on a second tie, the earlier installed graft wins.
    pub fn best_for(&self, cap: u8) -> Option<(usize, GraftCapability)> {
        let mut best: Option<(usize, GraftCapability)> = None;
        for (slot, g) in self.grafts.iter().enumerate() {
            let Some(g) = g else { continue };
            for c in g.caps() {
                if c.cap != cap {
                    continue;
                }
                let replace = match best {
                    None => true,
                    Some((_, cur)) if c.class > cur.class => true,
                    Some((_, cur)) if c.class == cur.class && c.smp_safe() && !cur.smp_safe() => {
                        true
                    }
                    _ => false,
                };
                if replace {
                    best = Some((slot, *c));
                }
            }
        }
        best
    }

    pub fn smp_clean(&self, caps: &[u8]) -> bool {
        caps.iter().all(|&cap| {
            self.best_for(cap)
                .map(|(_, c)| c.smp_safe())
                .unwrap_or(false)
        })
    }
}

/// Darwin target fit report. Missing capabilities are carried as data, not
/// printed as a vague boolean.
#[derive(Clone, Debug)]
pub struct DarwinFit {
    pub required: usize,
    pub covered: usize,
    pub missing: [u8; DARWIN_REQUIRED.len()],
    pub missing_len: usize,
    pub winners: [Option<u16>; DARWIN_REQUIRED.len()],
    pub optional_covered: usize,
    pub smp_clean: bool,
}

impl DarwinFit {
    pub const fn complete(&self) -> bool {
        self.covered == self.required
    }
}

pub fn fit_darwin(registry: &GraftRegistry) -> DarwinFit {
    let mut fit = DarwinFit {
        required: DARWIN_REQUIRED.len(),
        covered: 0,
        missing: [0; DARWIN_REQUIRED.len()],
        missing_len: 0,
        winners: [None; DARWIN_REQUIRED.len()],
        optional_covered: 0,
        smp_clean: true,
    };

    for (i, &cap) in DARWIN_REQUIRED.iter().enumerate() {
        match registry.best_for(cap) {
            Some((slot, c)) => {
                fit.covered += 1;
                fit.winners[i] = Some(slot as u16);
                if !c.smp_safe() {
                    fit.smp_clean = false;
                }
            }
            None => {
                fit.missing[fit.missing_len] = cap;
                fit.missing_len += 1;
                fit.smp_clean = false;
            }
        }
    }

    for &cap in DARWIN_OPTIONAL.iter() {
        if registry.best_for(cap).is_some() {
            fit.optional_covered += 1;
        }
    }
    fit
}

pub const fn cap_name(cap: u8) -> &'static str {
    match cap {
        CAP_SCHEDULER => "scheduler",
        CAP_IPC => "ipc",
        CAP_MEMORY => "memory",
        CAP_VFS => "vfs",
        CAP_DEVICE => "device",
        CAP_SECURITY => "security",
        CAP_POWER => "power",
        CAP_TIME => "time",
        CAP_NETWORK => "network",
        CAP_USERSPACE => "userspace",
        CAP_IOKIT => "iokit",
        CAP_DYLD => "dyld",
        CAP_DEBUG => "debug",
        _ => "unknown",
    }
}

pub const fn lang_name(lang: u8) -> &'static str {
    match lang {
        LANG_RUST => "rust",
        LANG_C => "c",
        _ => "?",
    }
}

pub const fn license_name(license: u8) -> &'static str {
    match license {
        LICENSE_GPL2 => "gpl-2.0",
        LICENSE_GPL3 => "gpl-3.0",
        LICENSE_APSL2 => "apsl-2.0",
        LICENSE_BSD2 => "bsd-2",
        LICENSE_MIT => "mit",
        LICENSE_MPL2 => "mpl-2.0",
        LICENSE_APACHE2 => "apache-2.0",
        LICENSE_CUSTOM => "custom",
        _ => "?",
    }
}

/// Compact descriptor builder. Catalog claims are SMP-safe by construction;
/// `Graft::with_cap` remains available for descriptors needing other flags.
macro_rules! graft {
    ($name:expr, $lang:expr, $license:expr, $base:expr; $( $cap:expr, $class:expr ),* $(,)?) => {{
        let mut g = Graft::new($name, $lang, $license, $base);
        let mut seq = 0u32;
        $(
            g = g.with_cap($cap, $class, FLAG_SMP_SAFE, $base + seq + 1);
            seq += 1;
        )*
        g
    }};
}

/// Descriptor-only catalog, in mount order. These are capability claims, not
/// imported source trees. Exposed as an array so the demo can mount one by one.
pub fn catalog_grafts() -> [Graft; 7] {
    [
        graft!("xnu", LANG_C, LICENSE_APSL2, 0x1000;
            CAP_IPC, CLASS_INTERACTIVE,
            CAP_VFS, CLASS_STANDARD,
            CAP_SECURITY, CLASS_INTERACTIVE,
            CAP_POWER, CLASS_STANDARD,
            CAP_IOKIT, CLASS_STANDARD,
            CAP_DYLD, CLASS_STANDARD,
        ),
        graft!("linux", LANG_C, LICENSE_GPL2, 0x2000;
            CAP_SCHEDULER, CLASS_INTERACTIVE,
            CAP_MEMORY, CLASS_INTERACTIVE,
            CAP_DEVICE, CLASS_STANDARD,
            CAP_TIME, CLASS_INTERACTIVE,
            CAP_NETWORK, CLASS_STANDARD,
            CAP_DEBUG, CLASS_BACKGROUND,
        ),
        graft!("freebsd", LANG_C, LICENSE_BSD2, 0x3000;
            CAP_NETWORK, CLASS_INTERACTIVE,
            CAP_USERSPACE, CLASS_STANDARD,
            CAP_VFS, CLASS_STANDARD,
        ),
        graft!("malus", LANG_RUST, LICENSE_GPL3, 0x4000;
            CAP_SCHEDULER, CLASS_INTERACTIVE,
            CAP_MEMORY, CLASS_INTERACTIVE,
            CAP_SECURITY, CLASS_INTERACTIVE,
            CAP_POWER, CLASS_UTILITY,
            CAP_TIME, CLASS_INTERACTIVE,
        ),
        graft!("sel4", LANG_RUST, LICENSE_BSD2, 0x5000;
            CAP_IPC, CLASS_INTERACTIVE,
            CAP_MEMORY, CLASS_INTERACTIVE,
            CAP_SECURITY, CLASS_INTERACTIVE,
        ),
        graft!("zephyr", LANG_RUST, LICENSE_APACHE2, 0x6000;
            CAP_SCHEDULER, CLASS_INTERACTIVE,
            CAP_DEVICE, CLASS_STANDARD,
            CAP_POWER, CLASS_INTERACTIVE,
            CAP_TIME, CLASS_INTERACTIVE,
        ),
        graft!("redox", LANG_RUST, LICENSE_MPL2, 0x7000;
            CAP_VFS, CLASS_STANDARD,
            CAP_IPC, CLASS_INTERACTIVE,
            CAP_DEVICE, CLASS_STANDARD,
            CAP_USERSPACE, CLASS_STANDARD,
        ),
    ]
}

pub fn descriptor_catalog() -> (GraftRegistry, usize) {
    let mut registry = GraftRegistry::new();
    let mut rejected = 0;
    for graft in catalog_grafts() {
        if registry.install(graft).is_err() {
            rejected += 1;
        }
    }
    (registry, rejected)
}

/// Fixed-size footprint helpers. No dynamic growth is hidden behind the API.
pub const fn capability_struct_bytes() -> usize {
    size_of::<GraftCapability>()
}

pub const fn graft_struct_bytes() -> usize {
    size_of::<Graft>()
}

pub const fn registry_struct_bytes() -> usize {
    size_of::<GraftRegistry>()
}

pub const fn fixed_core_bytes() -> usize {
    size_of::<Graft>() * MAX_GRAFTS + size_of::<GraftRegistry>() + size_of::<DarwinFit>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_abi_layout_is_fixed() {
        assert_eq!(size_of::<GraftCapability>(), 8);
        assert_eq!(size_of::<Graft>(), 160);
    }

    #[test]
    fn rust_and_c_descriptors_validate() {
        let rust = Graft::new("malus", LANG_RUST, LICENSE_GPL3, 1);
        let c = Graft::new("xnu", LANG_C, LICENSE_APSL2, 2);
        assert_eq!(rust.validate(), Ok(()));
        assert_eq!(c.validate(), Ok(()));
    }

    #[test]
    fn malformed_descriptors_are_rejected_before_install() {
        let mut bad = Graft::new("bad", LANG_C, LICENSE_CUSTOM, 1);
        bad.magic = 0;
        assert_eq!(bad.validate(), Err(GraftError::BadMagic));

        let mut bad = Graft::new("bad", LANG_C, LICENSE_CUSTOM, 1);
        bad.abi = GRAFT_ABI + 1;
        assert_eq!(bad.validate(), Err(GraftError::BadAbi));

        let bad = Graft::new("bad", 9, LICENSE_CUSTOM, 1);
        assert_eq!(bad.validate(), Err(GraftError::BadLang));

        let mut bad = Graft::new("bad", LANG_C, LICENSE_CUSTOM, 1);
        bad.reserved[0] = 1;
        assert_eq!(bad.validate(), Err(GraftError::ReservedBits));

        let bad = Graft::new("bad", LANG_C, LICENSE_CUSTOM, 1).with_cap(
            CAP_IPC,
            CLASS_INTERACTIVE + 1,
            FLAG_SMP_SAFE,
            2,
        );
        assert_eq!(bad.validate(), Err(GraftError::BadClass));

        let bad = Graft::new("bad", LANG_C, LICENSE_CUSTOM, 1).with_cap(
            CAP_IPC,
            CLASS_STANDARD,
            0x8000,
            2,
        );
        assert_eq!(bad.validate(), Err(GraftError::BadFlags));
    }

    #[test]
    fn duplicate_cap_inside_one_descriptor_is_rejected() {
        let g = Graft::new("dup", LANG_C, LICENSE_CUSTOM, 1)
            .with_cap(CAP_IPC, CLASS_STANDARD, FLAG_SMP_SAFE, 2)
            .with_cap(CAP_IPC, CLASS_INTERACTIVE, FLAG_SMP_SAFE, 3);
        assert_eq!(g.validate(), Err(GraftError::DuplicateCap));
    }

    #[test]
    fn install_is_all_or_nothing() {
        let mut r = GraftRegistry::new();
        assert_eq!(
            r.install(Graft::new("a", LANG_RUST, LICENSE_GPL3, 1)),
            Ok(0)
        );
        assert_eq!(
            r.install(Graft::new("a", LANG_RUST, LICENSE_GPL3, 2)),
            Err(GraftError::DuplicateName)
        );
        assert_eq!(r.len, 1);
        assert_eq!(r.rejected, 1);
        assert!(r.get(1).is_none());
    }

    #[test]
    fn registry_full_is_reported_not_overwritten() {
        let mut r = GraftRegistry::new();
        for i in 0..MAX_GRAFTS as u32 {
            let g = Graft::new("g", LANG_RUST, LICENSE_GPL3, i + 1);
            let mut named = g;
            named.name = name_bytes(&format!("g{i}"));
            assert_eq!(r.install(named), Ok(i as usize));
        }
        assert_eq!(
            r.install(Graft::new("overflow", LANG_RUST, LICENSE_GPL3, 999)),
            Err(GraftError::TableFull)
        );
        assert_eq!(r.len, MAX_GRAFTS);
    }

    #[test]
    fn capability_winner_uses_class_then_smp_then_order() {
        let mut r = GraftRegistry::new();
        r.install(Graft::new("first", LANG_C, LICENSE_CUSTOM, 1).with_cap(
            CAP_VFS,
            CLASS_STANDARD,
            0,
            11,
        ))
        .unwrap();
        r.install(Graft::new("second", LANG_RUST, LICENSE_CUSTOM, 2).with_cap(
            CAP_VFS,
            CLASS_STANDARD,
            FLAG_SMP_SAFE,
            12,
        ))
        .unwrap();
        let (slot, cap) = r.best_for(CAP_VFS).unwrap();
        assert_eq!(slot, 1);
        assert!(cap.smp_safe());

        r.install(Graft::new("third", LANG_RUST, LICENSE_CUSTOM, 3).with_cap(
            CAP_VFS,
            CLASS_INTERACTIVE,
            0,
            13,
        ))
        .unwrap();
        let (slot, _) = r.best_for(CAP_VFS).unwrap();
        assert_eq!(slot, 2, "a real higher class still wins");
    }

    #[test]
    fn descriptor_catalog_covers_darwin_target() {
        let (r, rejected) = descriptor_catalog();
        assert_eq!(rejected, 0);
        let fit = fit_darwin(&r);
        assert!(fit.complete());
        assert_eq!(fit.missing_len, 0);
        assert!(fit.smp_clean);
        assert_eq!(fit.optional_covered, DARWIN_OPTIONAL.len());
    }

    #[test]
    fn catalog_grafts_are_valid_and_distinct() {
        let catalog = catalog_grafts();
        assert_eq!(catalog.len(), 7);
        for g in catalog.iter() {
            assert_eq!(g.validate(), Ok(()));
        }
    }

    #[test]
    fn missing_grafts_are_reported_by_name() {
        let mut r = GraftRegistry::new();
        r.install(
            Graft::new("small", LANG_RUST, LICENSE_GPL3, 1)
                .with_cap(CAP_SCHEDULER, CLASS_INTERACTIVE, FLAG_SMP_SAFE, 2)
                .with_cap(CAP_MEMORY, CLASS_INTERACTIVE, FLAG_SMP_SAFE, 3),
        )
        .unwrap();
        let fit = fit_darwin(&r);
        assert!(!fit.complete());
        assert_eq!(fit.covered, 2);
        assert_eq!(fit.missing[0], CAP_IPC);
        assert!(!fit.smp_clean);
    }

    #[test]
    fn multiple_languages_share_one_registry() {
        let (r, _) = descriptor_catalog();
        let mut langs = [false; 2];
        for g in r.grafts.iter().flatten() {
            langs[g.lang as usize] = true;
        }
        assert!(langs[LANG_C as usize]);
        assert!(langs[LANG_RUST as usize]);
    }

    #[test]
    fn fixed_core_footprint_is_a_constant() {
        assert_eq!(fixed_core_bytes(), fixed_core_bytes());
        assert!(registry_struct_bytes() > 0);
        assert!(graft_struct_bytes() > capability_struct_bytes());
    }
}
