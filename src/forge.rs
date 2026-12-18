// SPDX-License-Identifier: GPL-3.0-only
//! # Forge — bind the fused manifest to an SMP machine
//!
//! `fusion_core` answers "what is in the kernel"; `smp_core` answers "how many
//! CPUs run it".  `forge` is the Amalgam-specific pipeline that binds both
//! into one verifiable result, so a caller cannot ask for an impossible image
//! (a fused kernel with no scheduler, or SMP on a manifest carrying a
//! single-CPU-only subsystem) and get a silent half-configuration back.
//!
//! The pipeline is deliberately pure: given a personality mask and a requested
//! CPU count it returns a `ForgeReport` whose verdict explains exactly why an
//! image was accepted or refused.  The host binary prints this report; the
//! kernel-side glue will one day feed it real LAPIC ids.

use crate::fusion_core::{
    FusionManifest, FusionTable, Personality, CLASS_INTERACTIVE, CLASS_UTILITY,
};
use crate::smp_core::{BringupResult, CpuState, SmpTopology, MAX_CPUS, STACK_BYTES};

/// Why a forge attempt was accepted or refused.  Every refusal is a concrete
/// reason, never a boolean with hidden causes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The fused image is bootable and fully satisfies the SMP request.
    Ready,
    /// No scheduler or no memory core survived fusion.
    NotBootable,
    /// SMP was requested but a BSP-only subsystem survived fusion.
    NotSmpClean,
    /// More CPUs were requested than the topology can hold.
    TooManyCpus,
    /// A CPU count of zero was requested.
    NoCpus,
}

impl Verdict {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NotBootable => "not-bootable",
            Self::NotSmpClean => "not-smp-clean",
            Self::TooManyCpus => "too-many-cpus",
            Self::NoCpus => "no-cpus",
        }
    }
}

/// The result of one forge pipeline run.
pub struct ForgeReport {
    pub manifest: FusionManifest,
    pub topology: SmpTopology,
    pub verdict: Verdict,
    /// CPUs actually brought to RUNNING (BSP counts as up).
    pub cpus_up: usize,
    /// Tasks bound to per-CPU runqueues during theforge.
    pub tasks_bound: usize,
}

/// A task the forge binds as a smoke test that per-CPU queues work: one
/// high-class task on the BSP and one utility task on each AP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedTask {
    pub id: u32,
    pub class: u8,
    pub cpu: usize,
}

/// Forge a fused, SMP-laid-out image.
///
/// `mask` selects personalities (bit index = `Personality as u8`); `cpus` is
/// the requested machine size (1 = BSP only, no SIPI needed).  The pipeline:
///   1. fuse the manifest;
///   2. reject if it cannot boot or is not SMP-clean when SMP is requested;
///   3. install the BSP and discover/bring up each AP;
///   4. bind one smoke-test task to each running CPU.
pub fn forge(mask: u16, cpus: usize, seeds: &[SeedTask]) -> ForgeReport {
    let manifest = FusionTable::fuse(mask);
    let mut topology = SmpTopology::new();
    let verdict = if cpus == 0 {
        Verdict::NoCpus
    } else if cpus > MAX_CPUS {
        Verdict::TooManyCpus
    } else if !manifest.is_bootable() {
        Verdict::NotBootable
    } else if cpus > 1 && !manifest.smp_clean() {
        Verdict::NotSmpClean
    } else {
        Verdict::Ready
    };

    let mut cpus_up = 0;
    let mut tasks_bound = 0;
    if verdict == Verdict::Ready {
        // Stack tops are evenly spaced and 16-byte aligned (STACK_BYTES is).
        topology.install_bsp(0, STACK_BYTES);
        cpus_up = 1;
        for ap in 1..cpus {
            if topology.discover_ap(ap as u8, STACK_BYTES * (ap as u64 + 1))
                == BringupResult::Advanced(CpuState::Init)
            {
                topology.bring_up(ap);
                cpus_up += 1;
            }
        }
        for seed in seeds {
            if seed.cpu < cpus_up && topology.bind_task(seed.id, seed.class, seed.cpu) {
                tasks_bound += 1;
            }
        }
    }

    ForgeReport {
        manifest,
        topology,
        verdict,
        cpus_up,
        tasks_bound,
    }
}

/// The canonical four-personality mask Amalgam is designed around.
pub const fn all_personalities() -> u16 {
    (1u16 << (Personality::Malus as u16))
        | (1u16 << (Personality::Sel4 as u16))
        | (1u16 << (Personality::Zephyr as u16))
        | (1u16 << (Personality::Redox as u16))
}

/// The SMP-safe mask: seL4 + Zephyr + Redox, dropping Malus's BSP-only
/// storage/device implementations from the fusion.  Chosen by the fusion
/// rules themselves: Redox storage is SMP-safe and wins on class, and without
/// Malus in the mask no BSP-only device implementation can win a tie.
pub const fn smp_safe_personalities() -> u16 {
    (1u16 << (Personality::Sel4 as u16))
        | (1u16 << (Personality::Zephyr as u16))
        | (1u16 << (Personality::Redox as u16))
}

/// A default seed set: Interactive work on the BSP, Utility work on each AP.
/// Returns a fixed-capacity array plus its used length — no allocator needed.
/// Pass `&seeds[..len]` to [`forge`].
pub fn default_seeds(cpus: usize) -> ([SeedTask; MAX_CPUS], usize) {
    let mut seeds = [SeedTask {
        id: 0,
        class: 0,
        cpu: 0,
    }; MAX_CPUS];
    let mut n = 0;
    seeds[n] = SeedTask {
        id: 100,
        class: CLASS_INTERACTIVE,
        cpu: 0,
    };
    n += 1;
    for cpu in 1..cpus.min(MAX_CPUS) {
        seeds[n] = SeedTask {
            id: 100 + cpu as u32,
            class: CLASS_UTILITY,
            cpu,
        };
        n += 1;
    }
    (seeds, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion_core::Slot;

    fn mask(p: Personality) -> u16 {
        FusionTable::mask_of(p)
    }

    #[test]
    fn malus_only_single_cpu_is_ready() {
        let r = forge(mask(Personality::Malus), 1, &[]);
        assert_eq!(r.verdict, Verdict::Ready);
        assert_eq!(r.cpus_up, 1);
        assert!(r.topology.bringup_complete());
    }

    #[test]
    fn malus_only_multi_cpu_is_refused_bsp_only_subsystems() {
        let r = forge(mask(Personality::Malus), 4, &[]);
        assert_eq!(
            r.verdict,
            Verdict::NotSmpClean,
            "Malus storage/device are BSP-only"
        );
        assert_eq!(r.cpus_up, 0, "a refused image must not half-configure CPUs");
    }

    #[test]
    fn four_personality_fusion_refuses_unsafe_smp() {
        // The gate must catch it: Malus's BSP-only device wins the Standard
        // tie, so a 4-CPU image built from all four is not smp-clean.
        let r = forge(all_personalities(), 4, &[]);
        assert_eq!(r.verdict, Verdict::NotSmpClean);
        assert_eq!(r.cpus_up, 0, "a refused image must not half-configure CPUs");
        // Same fused manifest on one CPU is perfectly fine.
        assert_eq!(forge(all_personalities(), 1, &[]).verdict, Verdict::Ready);
    }

    #[test]
    fn smp_safe_fusion_boots_four_cpus() {
        // Dropping Malus lets SMP-safe contributions win every slot: Redox
        // storage on class, Zephyr device (no Malus tie to lose to).
        let r = forge(smp_safe_personalities(), 4, &[]);
        assert_eq!(r.verdict, Verdict::Ready, "smp-safe mask should be clean");
        assert!(r.manifest.smp_clean());
        assert_eq!(r.cpus_up, 4);
        assert!(r.topology.bringup_complete());
        assert_eq!(r.topology.illegal_transitions, 0);
    }

    #[test]
    fn seeds_bind_to_per_cpu_runqueues() {
        let (seeds, n) = default_seeds(4);
        let r = forge(smp_safe_personalities(), 4, &seeds[..n]);
        assert_eq!(r.tasks_bound, 4);
        assert_eq!(r.topology.tasks_on(0), 1);
        assert_eq!(r.topology.tasks_on(1), 1);
        assert_eq!(r.topology.peak_class_on(0), CLASS_INTERACTIVE);
        assert_eq!(r.topology.peak_class_on(1), CLASS_UTILITY);
    }

    #[test]
    fn empty_mask_is_not_bootable_even_on_one_cpu() {
        let r = forge(0, 1, &[]);
        assert_eq!(r.verdict, Verdict::NotBootable);
        assert_eq!(r.cpus_up, 0);
    }

    #[test]
    fn zero_and_oversized_cpu_counts_are_refused() {
        assert_eq!(forge(all_personalities(), 0, &[]).verdict, Verdict::NoCpus);
        assert_eq!(
            forge(all_personalities(), MAX_CPUS + 1, &[]).verdict,
            Verdict::TooManyCpus
        );
    }

    #[test]
    fn a_single_bootable_personality_with_bsp_only_slot_still_boots_on_one_cpu() {
        // Malus alone is bootable; its BSP-only subsystems only matter for SMP.
        let r = forge(mask(Personality::Malus), 1, &[]);
        assert!(r.manifest.is_bootable());
        assert!(!r.manifest.smp_clean());
        assert_eq!(r.verdict, Verdict::Ready);
    }

    #[test]
    fn verdict_names_are_stable_for_serial_output() {
        assert_eq!(Verdict::Ready.name(), "ready");
        assert_eq!(Verdict::NotSmpClean.name(), "not-smp-clean");
        assert_eq!(Verdict::TooManyCpus.name(), "too-many-cpus");
    }

    #[test]
    fn forged_manifest_keeps_the_expected_winners() {
        let r = forge(all_personalities(), 4, &[]);
        assert_eq!(r.manifest.get(Slot::Ipc).unwrap().owner, Personality::Sel4);
        assert_eq!(
            r.manifest.get(Slot::Power).unwrap().owner,
            Personality::Zephyr
        );
        assert_eq!(
            r.manifest.get(Slot::Storage).unwrap().owner,
            Personality::Redox
        );
        assert_eq!(
            r.manifest.get(Slot::Scheduler).unwrap().owner,
            Personality::Malus
        );
        assert_eq!(r.manifest.deduped, 15);
    }
}
