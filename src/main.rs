// SPDX-License-Identifier: GPL-3.0-only
//! `amalgam-demo`: host-side, one-command proof of the fusion pipeline.
//!
//! Three forge runs, each printing who won each subsystem slot, the
//! dedup/prune counters ("shared removed, distinct kept, surplus pruned"),
//! the SMP topology, and the verdict:
//!   1. all four personalities on one CPU — the canonical fused kernel;
//!   2. all four on four CPUs — the safety gate refuses Malus's BSP-only device;
//!   3. the SMP-safe recipe (seL4+Zephyr+Redox) on four CPUs — boots clean.
//!
//! No QEMU, no kernel, no allocator — `cargo run` is enough.

use amalgam::forge::{
    all_personalities, default_seeds, forge, smp_safe_personalities, ForgeReport,
};
use amalgam::fusion_core::{FusionTable, Personality};

fn print_report(title: &str, mask: u16, report: &ForgeReport) {
    println!();
    println!("=== {} ===", title);
    print!("personalities:");
    for p in Personality::ALL {
        if FusionTable::enabled(mask, p) {
            print!(" {}", p.name());
        }
    }
    println!();
    println!(
        "contributed={} deduped={} pruned={} rejects={}",
        report.manifest.contributed,
        report.manifest.deduped,
        report.manifest.pruned,
        report.manifest.contract_rejects
    );
    println!("--- fused manifest (winner per slot) ---");
    for e in report.manifest.entries.iter().flatten() {
        println!(
            "  {:<10} owner={:<7} class={} smp_safe={}",
            e.slot.name(),
            e.owner.name(),
            e.class,
            e.smp_safe
        );
    }
    println!("--- smp topology ---");
    println!(
        "cpus_up={} illegal={} verdict={}",
        report.cpus_up,
        report.topology.illegal_transitions,
        report.verdict.name()
    );
    for (slot, cpu) in report.topology.cpus.iter().take(report.cpus_up).enumerate() {
        println!(
            "  cpu[{}] lapic={} state={} tasks={}",
            slot,
            cpu.lapic_id,
            cpu.state.name(),
            report.topology.tasks_on(slot)
        );
    }
    println!(
        "tasks_bound={} bootable={} smp_clean={}",
        report.tasks_bound,
        report.manifest.is_bootable(),
        report.manifest.smp_clean()
    );
}

fn main() {
    let all = all_personalities();
    let safe = smp_safe_personalities();
    let (seeds, n) = default_seeds(4);

    let single = forge(all, 1, &seeds[..1]);
    print_report("1) canonical four-personality fusion, 1 CPU", all, &single);

    let refused = forge(all, 4, &seeds[..n]);
    print_report("2) four personalities, 4 CPUs - safety gate", all, &refused);

    let smp = forge(safe, 4, &seeds[..n]);
    print_report("3) SMP-safe fusion, 4 CPUs", safe, &smp);

    println!();
    println!("=== summary ===");
    println!("one-cpu canonical image : {}", single.verdict.name());
    println!(
        "unsafe four-cpu image   : {} (gate held)",
        refused.verdict.name()
    );
    println!("smp-safe four-cpu image : {}", smp.verdict.name());
}
