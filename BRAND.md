# Brand, trademarks, and the licensing perimeter

This document draws the line that Chromium draws: **the code is permissive,
the name is not.** It is the legal shape of the project, not a marketing page.

## The two layers

| Layer | License | What it covers |
|---|---|---|
| Core and host demo (`src/`, `include/`, `examples/`) | BSD-3-Clause | All source, headers, the demo binary, the graft ABI and the dispatch ABI |
| Project identity (`Amalgam`, `SharkRift`, the mascot, the alloy-material naming) | Reserved | Names, logos, mascots, and the "fused kernel" product identity |

BSD-3-Clause grants rights to the **code only**. Clause 3 explicitly withholds
the right to use the copyright holder's or contributors' names to endorse or
promote derivatives. Trademark rights are never granted by a software license
at all — GPL and BSD are alike on this point.

In practice: fork the code, change it, ship it commercially, keep it closed —
all fine. But a derivative cannot call itself "Amalgam", use the SharkRift
mark, or imply endorsement, without separate written permission.

## Why BSD and not GPL

Chromium is BSD-3-Clause at its core; Google's browser is a proprietary
distribution layered on top. That arrangement is possible **only** because a
permissive core allows closed derivatives. A GPL core would force the entire
distribution to inherit GPL, making a proprietary top layer a copyleft
violation rather than a business model.

Amalgam follows the same shape so that a future distribution — a bootable
fused image, a Management Engine, a commercial appliance — can stay closed
while the shared logic stays open and auditable.

## Relicensing note (read this before trusting the license header)

This repository was originally released as `GPL-3.0-only` (tag `v0.1.0`,
commit `e3e15c5`). This change relicenses the code to `BSD-3-Clause`.

- A copyright holder may relicense their own work; GPL does not strip that
  right. The original GPL-3.0 recipients keep their GPL-licensed copies —
  that grant is irrevocable — but new copies carry the BSD terms.
- `src/fusion_core.rs` and `src/smp_core.rs` were derived from Malus, which
  was GPL-3.0. This relicense assumes the rights holder of that derived code
  (the Malus owner, who also controls this repository's organization) has
  authorized it. **If that assumption is ever disputed, stop and resolve it
  before distributing a BSD-labelled build.**
- The seven graft descriptors and the Darwin profile are *capability claims*,
  not imported source. No XNU, Linux, FreeBSD, seL4, Zephyr or Redox source
  code is present in this repository, so their licenses do not attach here.

## Trademark status (honest version)

`Amalgam` and `SharkRift` are used as project and organization names. As of
this revision no trademark application has been filed. A name used in commerce
can acquire common-law rights in some jurisdictions, but registration is what
gives clean, enforceable ground. Treat this file as a statement of intent and
a perimeter definition — **not** as a claim that a registered mark exists.

Registering the marks, and signing any commercial license or distribution
agreement, are legal acts. The project owner is a minor, so those acts must be
done by or with a legal guardian. That is a constraint on the people, not on
the code.

## What is deliberately NOT here

- No contributor license agreement (CLA) yet. Once outside contributions
  arrive, a CLA or a DCO is what keeps the copyright concentrated enough to
  relicense again in the future.
- No dual-license commercial offer. That only becomes meaningful once there
  is a proprietary layer someone would actually pay for.
- No trademark license. None is granted by this document or by `LICENSE`.
