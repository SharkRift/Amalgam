// SPDX-License-Identifier: GPL-3.0-only
//! # Amalgam — an independent hybrid kernel
//!
//! Amalgam fuses several kernel *personalities* (seL4, Zephyr, Redox, Malus)
//! into one independent kernel.  Shared subsystems are deduplicated, distinct
//! ones are kept, and subsystems nobody requested are pruned.  The fused image
//! obeys Malus's rules: every capability carries a service class, fusion never
//! invents a higher one, and ties converge toward Malus.
//!
//! This crate is the host-testable logic core.  `fusion_core` decides *what*
//! the fused kernel contains; `smp_core` decides *how* its CPUs are laid out
//! and brought up; `forge` binds the two into a single, verifiable pipeline.
//! `graft_core` is the language-neutral door: C or Rust kernels emit a small
//! descriptor and join the carrier without being copied into this crate.
//! `dispatch_core` binds the winning grafts to live, stateful backends so the
//! fused image does not merely describe services — it calls them.
//! No allocator, no console, no architecture — every rule is observable and
//! unit-tested on the host.

pub mod dispatch_core;
pub mod forge;
pub mod fusion_core;
pub mod graft_core;
pub mod smp_core;

pub use dispatch_core::SuperKernel;
pub use fusion_core::{FusionManifest, FusionTable, Personality, Slot};
pub use graft_core::{DarwinFit, Graft, GraftCapability, GraftRegistry};
pub use smp_core::{CpuState, SmpTopology};
