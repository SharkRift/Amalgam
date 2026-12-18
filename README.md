# Amalgam

**An independent hybrid kernel.** Fuse several kernel personalities — seL4,
Zephyr, Redox, Malus — into one kernel: shared subsystems are deduplicated,
distinct ones are kept, and subsystems nobody requested are pruned.

- License: BSD-3-Clause for all code. See [LICENSE](LICENSE).
- Name and marks: reserved, not covered by the code license. See [BRAND.md](BRAND.md).
- Owner: [Nutmeg](https://github.com/nutmeg916), under [SharkRift](https://github.com/SharkRift).
- Full design: [AMALGAM.md](AMALGAM.md).
- Funding and wallet plan: [FUNDING.md](FUNDING.md).

> Named after the alloy: several metals, one solid. Cinnabar, Rime and Quench
> are siblings in the same SharkRift materials family.

```sh
mise run build    # Build the library + host-demo binary
mise run demo     # One-command proof: fusion -> SMP -> grafts -> SuperKernel
mise run test     # Host logic suites (standalone 13/19/12, full lib 59)
mise run check    # Format audit + build + all tests
# every task also works as `just <task>`; mise stays the single source of truth
```

## What it does

Three operations, straight from the design brief, all observable in the demo
output:

- **shared parts removed** — personalities claiming the same subsystem slot
  are merged to one winner (the `deduped` counter);
- **distinct parts kept** — the union of every enabled personality's slots
  survives (the fused manifest);
- **surplus code pruned** — a slot nobody requested is not emitted (the
  `pruned` counter; becomes visible when a mask is narrowed).

Fusion follows **Malus's rules**: every capability carries a service class
using the same discriminants as Malus's `contract::Class`; fusion only *keeps*
a class that was actually contributed (never invents a higher one), rejects
out-of-range classes instead of clamping, and resolves equal-class ties toward
Malus so the image converges on Malus rather than a committee compromise.

`forge` then binds the fused manifest to an SMP machine. It refuses to
half-configure: an image that is not bootable, or that carries a single-CPU-only
subsystem while SMP was requested, is rejected with a concrete `Verdict` and
zero CPUs brought up.

## Foreign grafts: a behemoth carried by a tiny core

`graft_core` is the language-neutral door. A kernel written in C, Rust, or
anything that can emit the fixed `am_graft_t` descriptor can join without its
source being copied into Amalgam. A descriptor carries name, language, license
tag, capability IDs, service class, SMP flag and implementation IDs. The C
layout is asserted in `include/amalgam/graft.h`; `examples/c_personality.c`
is a real C producer, and Rust uses the identical `#[repr(C)]` struct.

Darwin parity is modelled as a target surface, not as Apple source: 12 required
capabilities including Mach-like IPC, BSD-like userspace, VFS, IOKit and dyld.
`fit_darwin` reports coverage, named gaps and SMP cleanliness. The current
descriptor catalog covers all 12 with 7 grafts — xnu, linux, freebsd, malus,
sel4, zephyr, redox — while the fixed carrier metadata stays measured in bytes.

`dispatch_core` then turns winners into something callable. Every service uses
one C-shaped call, `invoke(cap, op, arg) -> u32`, and each winner is bound to a
real stateful backend: a CFS-shaped scheduler, a Mach-style port queue, a bump
allocator, a byte-array VFS, a loopback network, power/clock/security tables,
IOKit probing and dyld image loading. These are small reference
implementations of the **interface shape**, not imported upstream source.

## Demo output (six paths)

| # | Personalities | CPUs | Verdict |
|---|---|---|---|
| 1 | malus + sel4 + zephyr + redox | 1 | `ready` — canonical fusion, 24 contributions → 15 deduped |
| 2 | malus + sel4 + zephyr + redox | 4 | `not-smp-clean` — gate holds: Malus's device impl is BSP-only |
| 3 | sel4 + zephyr + redox | 4 | `ready` — 4 CPUs running, per-CPU queues isolated, 0 illegal transitions |
| 4 | 7 C/Rust descriptor grafts | n/a | `complete` — Darwin target 12/12, 0 missing, SMP-clean |
| 5 | same 7 grafts, mounted one by one | n/a | xnu 6/12 → linux 11/12 → freebsd 12/12; rest +0 |
| 6 | fused dispatch table + workload | n/a | 13 live backends; tasks, IPC, VFS, net, power all execute |

Path 3 is the interesting one: dropping Malus lets SMP-safe contributions win
every slot — Redox storage wins on class, Zephyr device has no Malus tie to
lose to — so the fusion rules *themselves* prune the BSP-only code. No special
case, no hand-editing.

Path 4 is the new direction: xnu wins IPC/IOKit/dyld, linux wins scheduler and
memory, freebsd wins network/userspace, and zephyr wins power. The core never
links those kernels; it only reads their descriptors. In the demo the fixed
carrier metadata is `fixed_core_bytes=5296`, with a `Graft` descriptor of 160
bytes and a capability record of 8 bytes.

Path 5 is the mount trace: xnu alone covers 6/12, linux raises it to 11/12,
freebsd closes the last gap; malus, sel4, zephyr and redox then add +0 because
their slots are already owned by higher-class winners. `smp_clean` only flips
true once nothing is missing — an uncovered target is treated as unsafe rather
than silently assumed clean.

Path 6 is the point where the behemoth stops posing and works: the fused table
says `scheduler <- linux`, `ipc <- xnu`, `network <- freebsd`, and the workload
actually submits a task (interactive task 11 wins the first tick), sends and
receives `0xbeef` over IPC, allocates `0x1000`, writes/read `'A'`, moves power
to state 2, advances time to 7, and loops a `0x1234` packet. No verdicts here —
just state transitions produced by the fused image.

## Layout

| File | Contents |
| :--- | :--- |
| `src/fusion_core.rs` | Personalities, subsystem slots, contribution tables, fusion rules + 13 host tests |
| `src/smp_core.rs` | LAPIC topology, BSP/AP bring-up state machine, IPI, per-CPU runqueues + 19 host tests |
| `src/forge.rs` | Binds manifest to a machine, safety verdicts, default seeds + 10 host tests |
| `src/graft_core.rs` | C ABI graft descriptor, registry, Darwin target fit + 12 host tests |
| `src/dispatch_core.rs` | Uniform op-code dispatch, 13 stateful backends, `SuperKernel` + 5 host tests |
| `include/amalgam/graft.h` | C-side mirror of the descriptor with static layout asserts |
| `include/amalgam/dispatch.h` | C-side service IDs and op codes for real graft implementers |
| `examples/c_personality.c` | A real C descriptor producer, no Rust required |
| `src/main.rs` | `amalgam-demo`: the one-command proof, no QEMU needed |
| `justfile` / `mise.toml` | Ergonomic front door over a single-task-source mise |

## Boundary

This is the **logic core**, not yet a bootable image. It decides what the fused
kernel contains and how its CPUs are laid out, and proves both on the host.
Foreign kernels are represented by descriptors, not imported source; the Darwin
profile is a coverage target, not XNU source or a licensing claim. `dispatch_core`
proves the fused winners on the host with stateful reference backends, but no
upstream implementation is linked and nothing boots yet. The real trampoline
(APs executing SIPI and entering long mode), real LAPIC MMIO, kernel-level
syscall/ABI dispatch and real device drivers are the next steps — see
[AMALGAM.md](AMALGAM.md).

## Licensing and brand

The code is BSD-3-Clause: fork it, modify it, ship it closed, sell it — the
license permits all of that. The names "Amalgam" and "SharkRift" and the
project identity do **not** travel with the code license; see
[BRAND.md](BRAND.md) for the perimeter, the v0.1.0 GPL→BSD relicensing note,
and the honest state of the trademarks.
