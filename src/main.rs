// SPDX-License-Identifier: GPL-3.0-only
//! `amalgam-demo`: host-side, one-command proof of the fusion pipeline.
//!
//! Three forge runs plus three graft views, printing who won each subsystem
//! slot, the dedup/prune counters ("shared removed, distinct kept, surplus
//! pruned"), the SMP topology, and the verdict:
//!   1. all four personalities on one CPU — the canonical fused kernel;
//!   2. all four on four CPUs — the safety gate refuses Malus's BSP-only device;
//!   3. the SMP-safe recipe (seL4+Zephyr+Redox) on four CPUs — boots clean;
//!   4. a Darwin-sized target covered by descriptor-only C/Rust grafts;
//!   5. the same grafts mounted one by one;
//!   6. a SuperKernel whose fused winners actually execute a workload.
//!
//! No QEMU, no kernel, no allocator — `cargo run` is enough.

use amalgam::dispatch_core::{
    SuperKernel, ALL_SERVICES, OP_ADVANCE, OP_ALLOC, OP_CHECK, OP_COUNT, OP_DEVICES, OP_GET,
    OP_LOAD, OP_LOG, OP_NOW, OP_PROBE, OP_READ, OP_READ_PORT, OP_RECV, OP_RECV_PKT, OP_SEND,
    OP_SEND_PKT, OP_SET, OP_SPAWN, OP_SUBMIT, OP_TICK, OP_WRITE,
};
use amalgam::forge::{
    all_personalities, default_seeds, forge, smp_safe_personalities, ForgeReport,
};
use amalgam::fusion_core::{FusionTable, Personality};
use amalgam::graft_core::{
    cap_name, capability_struct_bytes, catalog_grafts, descriptor_catalog, fit_darwin,
    fixed_core_bytes, graft_struct_bytes, registry_struct_bytes, DarwinFit, GraftRegistry,
    CAP_DEBUG, CAP_DEVICE, CAP_DYLD, CAP_IOKIT, CAP_IPC, CAP_MEMORY, CAP_NETWORK, CAP_POWER,
    CAP_SCHEDULER, CAP_SECURITY, CAP_TIME, CAP_USERSPACE, CAP_VFS, DARWIN_OPTIONAL,
    DARWIN_REQUIRED,
};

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

fn print_darwin_report(title: &str, registry: &GraftRegistry, rejected: usize, fit: &DarwinFit) {
    println!();
    println!("=== {} ===", title);
    println!(
        "grafts={} rejected={} required={} covered={} missing={} optional={}/{} smp_clean={}",
        registry.len,
        rejected,
        fit.required,
        fit.covered,
        fit.missing_len,
        fit.optional_covered,
        DARWIN_OPTIONAL.len(),
        fit.smp_clean
    );
    println!("--- darwin capability winners ---");
    for (i, &cap) in DARWIN_REQUIRED.iter().enumerate() {
        match fit.winners[i] {
            None => println!("  {:<12} <- MISSING", cap_name(cap)),
            Some(slot) => {
                let g = registry.get(slot as usize).unwrap();
                let (_, claim) = registry.best_for(cap).unwrap();
                println!(
                    "  {:<12} <- {:<8} class={} smp={}",
                    cap_name(cap),
                    g.name_str(),
                    claim.class,
                    claim.smp_safe()
                );
            }
        }
    }
    println!("--- tiny carrier footprint ---");
    println!(
        "fixed_core_bytes={} registry_bytes={} graft_bytes={} cap_bytes={}",
        fixed_core_bytes(),
        registry_struct_bytes(),
        graft_struct_bytes(),
        capability_struct_bytes()
    );
}

fn print_mount_sequence() {
    println!();
    println!("=== 5) mounting every graft, one by one ===");
    let mut registry = GraftRegistry::new();
    for graft in catalog_grafts() {
        let name = graft.name_str().to_string();
        let before = fit_darwin(&registry).covered;
        match registry.install(graft) {
            Ok(slot) => {
                let fit = fit_darwin(&registry);
                println!(
                    "  + {:<8} slot={} covered={}/{} (+{}) missing={} smp_clean={}",
                    name,
                    slot,
                    fit.covered,
                    fit.required,
                    fit.covered - before,
                    fit.missing_len,
                    fit.smp_clean
                );
            }
            Err(e) => println!("  + {:<8} rejected={:?}", name, e),
        }
    }
    let fit = fit_darwin(&registry);
    println!(
        "  final: grafts={} covered={}/{} missing={} rejected={}",
        registry.len, fit.covered, fit.required, fit.missing_len, registry.rejected
    );
}

fn print_superkernel_report(title: &str, registry: &GraftRegistry) {
    println!();
    println!("=== {} ===", title);
    let mut sk = SuperKernel::from_registry(registry);
    println!("--- fused dispatch table ---");
    for &cap in ALL_SERVICES.iter() {
        println!(
            "  {:<12} owner={:<8} backend={}",
            cap_name(cap),
            sk.owner(cap),
            sk.backend_name(cap)
        );
    }

    println!("--- workload: fused services doing real work ---");
    println!(
        "sched submit/tick   -> {}/{}",
        sk.invoke(CAP_SCHEDULER, OP_SUBMIT, 11u32 << 2 | 3),
        sk.invoke(CAP_SCHEDULER, OP_TICK, 0)
    );
    println!(
        "ipc send/recv       -> {}/{:#x}",
        sk.invoke(CAP_IPC, OP_SEND, 0xbeef),
        sk.invoke(CAP_IPC, OP_RECV, 0)
    );
    println!(
        "memory alloc        -> {:#x}",
        sk.invoke(CAP_MEMORY, OP_ALLOC, 0)
    );
    println!(
        "vfs write/read      -> {}/{}",
        sk.invoke(CAP_VFS, OP_WRITE, b'A' as u32),
        sk.invoke(CAP_VFS, OP_READ, 0)
    );
    println!(
        "device port[3]      -> {:#x}",
        sk.invoke(CAP_DEVICE, OP_READ_PORT, 3)
    );
    println!(
        "security bad/good   -> {}/{}",
        sk.invoke(CAP_SECURITY, OP_CHECK, 0),
        sk.invoke(CAP_SECURITY, OP_CHECK, 1)
    );
    println!(
        "power set/get       -> {}/{}",
        sk.invoke(CAP_POWER, OP_SET, 2),
        sk.invoke(CAP_POWER, OP_GET, 0)
    );
    println!(
        "time advance/now    -> {}/{}",
        sk.invoke(CAP_TIME, OP_ADVANCE, 7),
        sk.invoke(CAP_TIME, OP_NOW, 0)
    );
    println!(
        "net send/recv       -> {}/{:#x}",
        sk.invoke(CAP_NETWORK, OP_SEND_PKT, 0x1234),
        sk.invoke(CAP_NETWORK, OP_RECV_PKT, 0)
    );
    println!(
        "userspace spawn/cnt -> {}/{}",
        sk.invoke(CAP_USERSPACE, OP_SPAWN, 42),
        sk.invoke(CAP_USERSPACE, OP_COUNT, 0)
    );
    println!(
        "iokit probe/count   -> {}/{}",
        sk.invoke(CAP_IOKIT, OP_PROBE, 3),
        sk.invoke(CAP_IOKIT, OP_DEVICES, 0)
    );
    println!(
        "dyld load/count     -> {}/{}",
        sk.invoke(CAP_DYLD, OP_LOAD, 1),
        sk.invoke(CAP_DYLD, OP_COUNT, 0)
    );
    println!("debug logs          -> {}", sk.invoke(CAP_DEBUG, OP_LOG, 0));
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

    let (registry, graft_rejects) = descriptor_catalog();
    let darwin = fit_darwin(&registry);
    print_darwin_report(
        "4) Darwin target via descriptor-only grafts",
        &registry,
        graft_rejects,
        &darwin,
    );
    print_mount_sequence();
    print_superkernel_report("6) SuperKernel: fused winners actually run", &registry);

    println!();
    println!("=== summary ===");
    println!("one-cpu canonical image : {}", single.verdict.name());
    println!(
        "unsafe four-cpu image   : {} (gate held)",
        refused.verdict.name()
    );
    println!("smp-safe four-cpu image : {}", smp.verdict.name());
    println!(
        "darwin parity via grafts : {} (missing={})",
        if darwin.complete() {
            "complete"
        } else {
            "incomplete"
        },
        darwin.missing_len
    );
}
