# AMALGAM.md — design and boundaries

Amalgam is a standalone experiment in **kernel-personality fusion**. The
question it asks: given several kernel designs — seL4's capability discipline,
Zephyr's deterministic threads, Redox's userspace schemes, Malus's
contract/QoS — can one independent kernel keep every distinct capability while
deleting the shared ones, without smuggling in a second kernel's rules?

This document records what is proven, how, and what is deliberately not
claimed yet.

## I. The three operations

The design brief names three moves. Each is a first-class, observable counter
in `FusionManifest`, not a comment:

1. **shared parts removed** → contributions targeting the same `Slot` collapse
   to one winner (`deduped` counts the merged-away contributions);
2. **distinct parts kept** → the fused manifest is the union of every enabled
   personality's slots;
3. **surplus code pruned** → a slot with no contribution from any enabled
   personality is not emitted (`pruned` counts them; visible on narrow masks).

A four-personality fusion demonstrates all three at once: 24 contributions,
9 winners, 15 deduplicated.

## II. Malus's rules are the fusion contract

Amalgam is an independent kernel, but it obeys Malus's rules:

- every capability carries a service class with the same discriminants as
  Malus's `contract::Class` (Background 0 … Interactive 3);
- fusion only ever *keeps* a contributed class — it never synthesizes a higher
  one to make a subsystem look better;
- an out-of-range class is **rejected and counted** (`contract_rejects`), never
  silently clamped;
- equal-class ties resolve toward Malus (rank order Malus < seL4 < Zephyr <
  Redox), so a fused image converges toward Malus instead of a compromise.

`is_bootable()` requires a scheduler and a memory core to survive — those two
slots are what make the result a kernel at all, rather than a bag of parts.

## III. Forge: manifest × machine

`forge(mask, cpus, seeds)` binds the abstract manifest to a concrete SMP layout
and returns a `ForgeReport` with a concrete `Verdict`:

| Verdict | Cause |
|---|---|
| `ready` | bootable, SMP-clean when needed, CPUs brought up, seeds bound |
| `not-bootable` | no scheduler or no memory core survived |
| `not-smp-clean` | SMP asked for, but a BSP-only subsystem won its slot |
| `no-cpus` / `too-many-cpus` | invalid machine size |

The critical property is **no half-configuration**: on any refusal, `cpus_up`
is 0 and no task is bound. A rejected image does not leave a partially
initialised machine behind.

### The SMP-safety discovery

With all four personalities on 4 CPUs, the gate fires: Malus declares its
device implementation at Standard class with `smp_safe = false`, Zephyr also
declares device at Standard and is SMP-safe — but the tie-break toward Malus
hands the slot to the BSP-only implementation. The fused image is therefore
correctly refused on SMP.

Drop Malus from the mask (seL4 + Zephyr + Redox) and the same fusion rules
produce an SMP-clean image: Redox's SMP-safe storage wins on a higher class,
and Zephyr's SMP-safe device has no Malus tie to lose. **The rules prune the
BSP-only code on their own** — that is the experiment's central result so far.

## IV. SMP core

`smp_core` is the pure logic of bringing application processors up:

- topology maps LAPIC ids to slots with exactly one BSP;
- the bring-up state machine is `Absent → Init → Sipi → Running → Halted`,
  with illegal transitions (double SIPI, resurrected CPU, advancing the BSP)
  rejected and counted;
- each CPU owns a private, aligned stack top and a per-CPU runqueue, so a
  scheduler decision on one CPU cannot steal another's task;
- IPI delivery (directed or broadcast) records an exact target bitmask.

## V. Boundaries — what is NOT claimed

- Amalgam is currently a **host-testable logic core**, not a bootable image.
- No real AP trampoline: PVH-style handoff puts one processor in long mode;
  SIPI execution on a second core is modelled, not executed.
- No real LAPIC MMIO in this crate; the topology is fed synthetic ids.
- The contributed personalities are represented by their **declared capability
  sets**, not their source code. Porting seL4/Zephyr/Redox implementations is
  future work.
- Foreign kernels in `graft_core` are **descriptors only**. A Darwin-shaped
  target profile is a coverage model, not imported XNU source and not a
  licensing judgement about any upstream kernel.
- No kernel-level IPC endpoint, network stack, or relibc/POSIX layer. Host-side
  reference backends in `dispatch_core` have state, but they are not upstream
  implementations and cannot serve real processes.

## VI. Verification

- 59 library tests green; standalone suites are `fusion_core` 13, `smp_core`
  19, `graft_core` 12, plus the full library run including `dispatch_core`.
- `mise run check` passes (format audit, full build, all suites).
- The C descriptor example compiles with `clang -std=c11 -Wall -Wextra
  -fsyntax-only`; C static asserts pin the ABI layout to the Rust `#[repr(C)]`
  struct.
- `cargo run --bin amalgam-demo` prints all six paths: three forge verdicts
  with 0 illegal transitions, a Darwin fit of 12/12 with 0 missing, a
  step-by-step mount trace, and a SuperKernel workload with real state changes.
- Dual management: `mise` is the single source of truth; `just` is a pure
  front door that delegates every recipe to mise.

## VII. Grafts: a big target, a tiny carrier

The behemoth problem is solved by refusing to make the carrier a behemoth.
`graft_core` defines a fixed-size, language-neutral `am_graft_t`: magic, ABI,
language, license tag, capability claims, service classes, SMP flags and stable
implementation IDs. C emits the same bytes as Rust; the header carries static
asserts so the two sides cannot silently drift.

A registry installs descriptors, rejects malformed or duplicate ones without
half-writing a slot, and resolves each capability by an explicit rule: higher
class wins, then SMP-safety, then install order. That keeps the carrier small
and the policy auditable. The demo footprint is 160 bytes per graft descriptor
and 8 bytes per capability record; the fixed carrier metadata is printed by
the demo rather than guessed in prose.

Darwin parity is modelled as 12 required capabilities — scheduler, IPC,
memory, VFS, device, security, power, time, network, userspace, IOKit and dyld —
plus optional debug. The current descriptor catalog covers all 12 using seven
kernels: xnu, linux, freebsd, malus, sel4, zephyr and redox. This proves the
*composition surface*, not the existence of those implementations inside
Amalgam. That gate is now open: `dispatch_core` binds each winner to a live
backend.

## VIII. Dispatch: from verdict to work

`dispatch_core` defines a uniform, C-shaped service call:
`invoke(cap, op, arg) -> u32`. The service ids and op codes are mirrored in
`include/amalgam/dispatch.h`, so a C graft knows what its backend must answer.
`SuperKernel::from_registry` walks the graft winners and binds each one to a
stateful reference backend:

- Linux-shaped CFS scheduler: weighted vruntime, interactive tasks win ties;
- Mach-shaped IPC port queue and seL4-style synchronous endpoint;
- bump allocator, byte-array VFS (xnu append / redox ring), loopback network;
- power states, clock, security checks, process table, IOKit mask, dyld table,
  debug counter and a device port reader.

These are deliberately small reference implementations of the *interface
shape*. They are real state machines — the demo submits tasks, sends `0xbeef`
through IPC, allocates `0x1000`, writes/reads `'A'`, moves power to state 2,
advances time to 7 and loops back a `0x1234` packet — but no upstream kernel
source is linked. The point is to make fusion testable as behaviour, not only
as a manifest.

## IX. Direction

Next: move this dispatch table from the host into the kernel boot path with
actual LAPIC ids and AP trampoline execution, then replace reference backends
with real implementations one slot at a time. Once the fused image boots, write
further small kernels
(micro- and monolithic) and fuse them into Amalgam, then fold the result back
into Malus as a new Malus. Amalgam stays an independent kernel throughout — it
is a fusion *source* and *proving ground*, never a Malus branch.

## X. Licensing perimeter

The code is BSD-3-Clause; the identity is not. This is the Chromium shape:
a permissive core that closed distributions may build on, with the name held
back. `LICENSE` carries the code terms; [BRAND.md](BRAND.md) records the
trademark boundary, the v0.1.0 GPL→BSD relicense and its one legal assumption,
and what is deliberately absent (CLA, commercial dual-license, trademark
registration). The graft descriptors are capability claims, not imported source,
so no upstream kernel's copyleft attaches here.
