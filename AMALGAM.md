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
- No IPC endpoint implementation, no network stack, no relibc/POSIX layer.

## VI. Verification

- 42 host tests green: `fusion_core` 13, `smp_core` 19, `forge` 10.
- `mise run check` passes (format audit, full build, all suites).
- `cargo run --bin amalgam-demo` prints all three forge paths with 0 illegal
  transitions and the expected verdicts.
- Dual management: `mise` is the single source of truth; `just` is a pure
  front door that delegates every recipe to mise.

## VII. Direction

Once the fused image boots, the plan is to write further small kernels
(micro- and monolithic) and fuse them into Amalgam, then fold the result back
into Malus as a new Malus. Amalgam stays an independent kernel throughout — it
is a fusion *source* and *proving ground*, never a Malus branch.
