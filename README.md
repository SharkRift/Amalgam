# Amalgam

**An independent hybrid kernel.** Fuse several kernel personalities — seL4,
Zephyr, Redox, Malus — into one kernel: shared subsystems are deduplicated,
distinct ones are kept, and subsystems nobody requested are pruned.

- License: GPL-3.0-only. See [LICENSE](LICENSE).
- Owner: [Nutmeg](https://github.com/nutmeg916), under [SharkRift](https://github.com/SharkRift).
- Full design: [AMALGAM.md](AMALGAM.md).

> Named after the alloy: several metals, one solid. Cinnabar, Rime and Quench
> are siblings in the same SharkRift materials family.

```sh
mise run build    # Build the library + host-demo binary
mise run demo     # One-command proof: fusion -> manifest -> SMP topology -> verdict
mise run test     # Host logic suites (fusion 13 + smp 19 + forge 10 = 42)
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

## Demo output (three paths)

| # | Personalities | CPUs | Verdict |
|---|---|---|---|
| 1 | malus + sel4 + zephyr + redox | 1 | `ready` — canonical fusion, 24 contributions → 15 deduped |
| 2 | malus + sel4 + zephyr + redox | 4 | `not-smp-clean` — gate holds: Malus's device impl is BSP-only |
| 3 | sel4 + zephyr + redox | 4 | `ready` — 4 CPUs running, per-CPU queues isolated, 0 illegal transitions |

Path 3 is the interesting one: dropping Malus lets SMP-safe contributions win
every slot — Redox storage wins on class, Zephyr device has no Malus tie to
lose to — so the fusion rules *themselves* prune the BSP-only code. No special
case, no hand-editing.

## Layout

| File | Contents |
| :--- | :--- |
| `src/fusion_core.rs` | Personalities, subsystem slots, contribution tables, fusion rules + 13 host tests |
| `src/smp_core.rs` | LAPIC topology, BSP/AP bring-up state machine, IPI, per-CPU runqueues + 19 host tests |
| `src/forge.rs` | Binds manifest to a machine, safety verdicts, default seeds + 10 host tests |
| `src/main.rs` | `amalgam-demo`: the one-command proof, no QEMU needed |
| `justfile` / `mise.toml` | Ergonomic front door over a single-task-source mise |

## Boundary

This is the **logic core**, not yet a bootable image. It decides what the fused
kernel contains and how its CPUs are laid out, and proves both on the host. The
real trampoline (APs executing SIPI and entering long mode), real LAPIC MMIO,
IPC endpoints, and porting the contributed personalities' actual source are the
next steps — see [AMALGAM.md](AMALGAM.md).
