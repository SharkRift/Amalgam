// SPDX-License-Identifier: GPL-3.0-only
//! # Dispatch core — fused winners become callable services
//!
//! `graft_core` decides who won each capability. This module makes that
//! decision useful: every winner is bound to a real backend with state, and
//! callers invoke services through one uniform, C-shaped op-code interface:
//!
//! ```text
//! invoke(capability, op, arg) -> u32
//! ```
//!
//! The backends are deliberately small, dependency-free reference
//! implementations of the *interface shape* that each source kernel is known
//! for. No XNU/Linux/FreeBSD source is copied or linked. What is real here is
//! the state transition: tasks are queued and scheduled, messages are sent and
//! received, bytes are written and read, packets loop back, power states move.
//!
//! This is the first step from "fusion verdict" to "superkernel that does
//! work". The native boot path still has to consume the same table.

use crate::graft_core::{
    GraftRegistry, CAP_DEBUG, CAP_DEVICE, CAP_DYLD, CAP_IOKIT, CAP_IPC, CAP_MEMORY, CAP_NETWORK,
    CAP_POWER, CAP_SCHEDULER, CAP_SECURITY, CAP_TIME, CAP_USERSPACE, CAP_VFS, MAX_NAME,
};

/// All service slots. Index = capability id.
pub const ALL_SERVICES: [u8; 13] = [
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
    CAP_DEBUG,
];
pub const SERVICE_COUNT: usize = ALL_SERVICES.len();

pub const MAX_TASKS: usize = 16;
pub const MAX_QUEUE: usize = 16;
pub const MAX_FILE: usize = 32;
pub const MAX_PROCS: usize = 16;
pub const MAX_IMAGES: usize = 16;

/// Scheduler ops. `arg` for SUBMIT packs `id << 2 | class`.
pub const OP_SUBMIT: u8 = 0;
pub const OP_TICK: u8 = 1;
pub const OP_PENDING: u8 = 2;

/// IPC ops.
pub const OP_SEND: u8 = 0;
pub const OP_RECV: u8 = 1;

/// Memory ops.
pub const OP_ALLOC: u8 = 0;
pub const OP_FREE: u8 = 1;

/// VFS ops.
pub const OP_WRITE: u8 = 0;
pub const OP_READ: u8 = 1;
pub const OP_LEN: u8 = 2;

/// Power ops.
pub const OP_SET: u8 = 0;
pub const OP_GET: u8 = 1;

/// Time ops.
pub const OP_ADVANCE: u8 = 0;
pub const OP_NOW: u8 = 1;

/// Security / userspace / dyld / debug ops.
pub const OP_CHECK: u8 = 0;
pub const OP_SPAWN: u8 = 0;
pub const OP_COUNT: u8 = 1;
pub const OP_LOAD: u8 = 0;
pub const OP_LOG: u8 = 0;

/// IOKit / device / network ops.
pub const OP_PROBE: u8 = 0;
pub const OP_DEVICES: u8 = 1;
pub const OP_READ_PORT: u8 = 0;
pub const OP_SEND_PKT: u8 = 0;
pub const OP_RECV_PKT: u8 = 1;

#[derive(Clone, Copy)]
struct Task {
    id: u32,
    class: u8,
    vr: u64,
}

fn submit_task(tasks: &mut [Task], len: &mut usize, arg: u32) -> u32 {
    let id = arg >> 2;
    let class = (arg & 3) as u8;
    if *len >= tasks.len() || class > 3 {
        return 0;
    }
    tasks[*len] = Task { id, class, vr: 0 };
    *len += 1;
    1
}

fn tick_vruntime(tasks: &mut [Task], len: usize, now: &mut u64, scale: u64) -> u32 {
    if len == 0 {
        return 0;
    }
    let mut best = 0;
    for i in 1..len {
        if tasks[i].vr < tasks[best].vr
            || (tasks[i].vr == tasks[best].vr && tasks[i].class > tasks[best].class)
        {
            best = i;
        }
    }
    let id = tasks[best].id;
    let weight = match tasks[best].class {
        0 => 1,
        1 => 4,
        2 => 8,
        3 => 16,
        _ => 1,
    };
    tasks[best].vr += (scale / weight).max(1);
    *now += 1;
    id
}

fn tick_priority(tasks: &mut [Task], len: usize) -> u32 {
    if len == 0 {
        return 0;
    }
    let mut best = 0;
    for i in 1..len {
        if tasks[i].class > tasks[best].class {
            best = i;
        }
    }
    tasks[best].id
}

/// CFS-shaped scheduler: weighted vruntime, interactive tasks run cheaper.
#[derive(Clone, Copy)]
struct LinuxSched {
    tasks: [Task; MAX_TASKS],
    len: usize,
    now: u64,
}

impl LinuxSched {
    const fn new() -> Self {
        Self {
            tasks: [Task {
                id: 0,
                class: 0,
                vr: 0,
            }; MAX_TASKS],
            len: 0,
            now: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SUBMIT => submit_task(&mut self.tasks, &mut self.len, arg),
            OP_TICK => tick_vruntime(&mut self.tasks, self.len, &mut self.now, 16),
            OP_PENDING => self.len as u32,
            _ => 0,
        }
    }
}

/// Deterministic priority scheduler: highest class first, FIFO inside class.
#[derive(Clone, Copy)]
struct ZephyrSched {
    tasks: [Task; MAX_TASKS],
    len: usize,
}

impl ZephyrSched {
    const fn new() -> Self {
        Self {
            tasks: [Task {
                id: 0,
                class: 0,
                vr: 0,
            }; MAX_TASKS],
            len: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SUBMIT => submit_task(&mut self.tasks, &mut self.len, arg),
            OP_TICK => tick_priority(&mut self.tasks, self.len),
            OP_PENDING => self.len as u32,
            _ => 0,
        }
    }
}

/// Malus-style weighted scheduler with a larger QoS scale.
#[derive(Clone, Copy)]
struct MalusSched {
    tasks: [Task; MAX_TASKS],
    len: usize,
    now: u64,
}

impl MalusSched {
    const fn new() -> Self {
        Self {
            tasks: [Task {
                id: 0,
                class: 0,
                vr: 0,
            }; MAX_TASKS],
            len: 0,
            now: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SUBMIT => submit_task(&mut self.tasks, &mut self.len, arg),
            OP_TICK => tick_vruntime(&mut self.tasks, self.len, &mut self.now, 256),
            OP_PENDING => self.len as u32,
            _ => 0,
        }
    }
}

/// Mach-shaped port queue: buffered, FIFO.
#[derive(Clone, Copy)]
struct Port {
    msgs: [u32; MAX_QUEUE],
    head: usize,
    len: usize,
}

impl Port {
    const fn new() -> Self {
        Self {
            msgs: [0; MAX_QUEUE],
            head: 0,
            len: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SEND => {
                if self.len >= self.msgs.len() {
                    return 0;
                }
                let tail = (self.head + self.len) % self.msgs.len();
                self.msgs[tail] = arg;
                self.len += 1;
                1
            }
            OP_RECV => {
                if self.len == 0 {
                    return 0;
                }
                let v = self.msgs[self.head];
                self.head = (self.head + 1) % self.msgs.len();
                self.len -= 1;
                v
            }
            OP_PENDING => self.len as u32,
            _ => 0,
        }
    }
}

/// seL4-shaped synchronous endpoint: one message, alternating send/recv.
#[derive(Clone, Copy)]
struct Rendezvous {
    msg: u32,
    ready: bool,
}

impl Rendezvous {
    const fn new() -> Self {
        Self {
            msg: 0,
            ready: false,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SEND if !self.ready => {
                self.msg = arg;
                self.ready = true;
                1
            }
            OP_RECV if self.ready => {
                self.ready = false;
                self.msg
            }
            OP_PENDING => self.ready as u32,
            _ => 0,
        }
    }
}

/// Bump allocator with stable regions. Free is accepted but does not compact.
#[derive(Clone, Copy)]
struct Mem {
    next: u32,
}

impl Mem {
    const fn new() -> Self {
        Self { next: 0x1000 }
    }

    fn call(&mut self, op: u8, _arg: u32) -> u32 {
        match op {
            OP_ALLOC => {
                let p = self.next;
                self.next += 64;
                p
            }
            OP_FREE => 1,
            _ => 0,
        }
    }
}

/// Byte-array filesystem. `ring` chooses overwrite-oldest vs reject-on-full.
#[derive(Clone, Copy)]
struct Fs {
    buf: [u8; MAX_FILE],
    head: usize,
    len: usize,
    ring: bool,
}

impl Fs {
    const fn new(ring: bool) -> Self {
        Self {
            buf: [0; MAX_FILE],
            head: 0,
            len: 0,
            ring,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_WRITE => {
                let b = arg as u8;
                if self.len < self.buf.len() {
                    let tail = (self.head + self.len) % self.buf.len();
                    self.buf[tail] = b;
                    self.len += 1;
                } else if self.ring {
                    self.buf[self.head] = b;
                    self.head = (self.head + 1) % self.buf.len();
                } else {
                    return 0;
                }
                1
            }
            OP_READ => {
                if self.len == 0 {
                    return 0;
                }
                let v = self.buf[self.head] as u32;
                self.head = (self.head + 1) % self.buf.len();
                self.len -= 1;
                v
            }
            OP_LEN => self.len as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Device;

impl Device {
    fn call(&self, op: u8, arg: u32) -> u32 {
        match op {
            OP_READ_PORT => (arg.wrapping_mul(7).wrapping_add(0x2a)) & 0xff,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Security;

impl Security {
    fn call(&self, op: u8, arg: u32) -> u32 {
        match op {
            OP_CHECK => (arg == 1) as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Power {
    max: u8,
    state: u8,
}

impl Power {
    const fn new(max: u8) -> Self {
        Self { max, state: 0 }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SET if arg <= self.max as u32 => {
                self.state = arg as u8;
                1
            }
            OP_GET => self.state as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Clock {
    ticks: u64,
}

impl Clock {
    const fn new() -> Self {
        Self { ticks: 0 }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_ADVANCE => {
                self.ticks += arg as u64;
                self.ticks as u32
            }
            OP_NOW => self.ticks as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Net {
    pkts: [u32; MAX_QUEUE],
    head: usize,
    len: usize,
}

impl Net {
    const fn new() -> Self {
        Self {
            pkts: [0; MAX_QUEUE],
            head: 0,
            len: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SEND_PKT => {
                if self.len >= self.pkts.len() {
                    return 0;
                }
                let tail = (self.head + self.len) % self.pkts.len();
                self.pkts[tail] = arg;
                self.len += 1;
                1
            }
            OP_RECV_PKT => {
                if self.len == 0 {
                    return 0;
                }
                let v = self.pkts[self.head];
                self.head = (self.head + 1) % self.pkts.len();
                self.len -= 1;
                v
            }
            OP_PENDING => self.len as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Procs {
    pids: [u32; MAX_PROCS],
    len: usize,
}

impl Procs {
    const fn new() -> Self {
        Self {
            pids: [0; MAX_PROCS],
            len: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_SPAWN => {
                if arg == 0 || self.len >= self.pids.len() {
                    return 0;
                }
                if self.pids[..self.len].contains(&arg) {
                    return 0;
                }
                self.pids[self.len] = arg;
                self.len += 1;
                1
            }
            OP_COUNT => self.len as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Iokit {
    mask: u32,
}

impl Iokit {
    const fn new() -> Self {
        Self { mask: 0 }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_PROBE if arg < 32 => {
                self.mask |= 1 << arg;
                1
            }
            OP_DEVICES => self.mask.count_ones(),
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Dyld {
    images: [u32; MAX_IMAGES],
    len: usize,
}

impl Dyld {
    const fn new() -> Self {
        Self {
            images: [0; MAX_IMAGES],
            len: 0,
        }
    }

    fn call(&mut self, op: u8, arg: u32) -> u32 {
        match op {
            OP_LOAD => {
                if self.len >= self.images.len() {
                    return 0;
                }
                self.images[self.len] = arg;
                self.len += 1;
                1
            }
            OP_COUNT => self.len as u32,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct DebugLog {
    n: u32,
}

impl DebugLog {
    const fn new() -> Self {
        Self { n: 0 }
    }

    fn call(&mut self, op: u8, _arg: u32) -> u32 {
        match op {
            OP_LOG => {
                self.n += 1;
                self.n
            }
            _ => 0,
        }
    }
}

/// One live service implementation. A winner's name selects the variant.
#[derive(Clone, Copy)]
enum Backend {
    None,
    LinuxSched(LinuxSched),
    ZephyrSched(ZephyrSched),
    MalusSched(MalusSched),
    XnuIpc(Port),
    Sel4Ipc(Rendezvous),
    LinuxMem(Mem),
    MalusMem(Mem),
    Sel4Mem(Mem),
    XnuVfs(Fs),
    RedoxVfs(Fs),
    LinuxDevice(Device),
    XnuSecurity(Security),
    ZephyrPower(Power),
    MalusPower(Power),
    LinuxTime(Clock),
    FreebsdNet(Net),
    FreebsdUserspace(Procs),
    XnuIokit(Iokit),
    XnuDyld(Dyld),
    LinuxDebug(DebugLog),
}

impl Backend {
    pub fn call(&mut self, op: u8, arg: u32) -> u32 {
        match self {
            Self::None => 0,
            Self::LinuxSched(s) => s.call(op, arg),
            Self::ZephyrSched(s) => s.call(op, arg),
            Self::MalusSched(s) => s.call(op, arg),
            Self::XnuIpc(p) => p.call(op, arg),
            Self::Sel4Ipc(e) => e.call(op, arg),
            Self::LinuxMem(m) => m.call(op, arg),
            Self::MalusMem(m) => m.call(op, arg),
            Self::Sel4Mem(m) => m.call(op, arg),
            Self::XnuVfs(f) => f.call(op, arg),
            Self::RedoxVfs(f) => f.call(op, arg),
            Self::LinuxDevice(d) => d.call(op, arg),
            Self::XnuSecurity(s) => s.call(op, arg),
            Self::ZephyrPower(p) => p.call(op, arg),
            Self::MalusPower(p) => p.call(op, arg),
            Self::LinuxTime(c) => c.call(op, arg),
            Self::FreebsdNet(n) => n.call(op, arg),
            Self::FreebsdUserspace(p) => p.call(op, arg),
            Self::XnuIokit(i) => i.call(op, arg),
            Self::XnuDyld(d) => d.call(op, arg),
            Self::LinuxDebug(d) => d.call(op, arg),
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::LinuxSched(_) => "linux-sched",
            Self::ZephyrSched(_) => "zephyr-sched",
            Self::MalusSched(_) => "malus-sched",
            Self::XnuIpc(_) => "xnu-ipc",
            Self::Sel4Ipc(_) => "sel4-ipc",
            Self::LinuxMem(_) => "linux-mem",
            Self::MalusMem(_) => "malus-mem",
            Self::Sel4Mem(_) => "sel4-mem",
            Self::XnuVfs(_) => "xnu-vfs",
            Self::RedoxVfs(_) => "redox-vfs",
            Self::LinuxDevice(_) => "linux-device",
            Self::XnuSecurity(_) => "xnu-security",
            Self::ZephyrPower(_) => "zephyr-power",
            Self::MalusPower(_) => "malus-power",
            Self::LinuxTime(_) => "linux-time",
            Self::FreebsdNet(_) => "freebsd-net",
            Self::FreebsdUserspace(_) => "freebsd-userspace",
            Self::XnuIokit(_) => "xnu-iokit",
            Self::XnuDyld(_) => "xnu-dyld",
            Self::LinuxDebug(_) => "linux-debug",
        }
    }
}

fn fallback_backend(cap: u8) -> Backend {
    match cap {
        CAP_SCHEDULER => Backend::LinuxSched(LinuxSched::new()),
        CAP_IPC => Backend::XnuIpc(Port::new()),
        CAP_MEMORY => Backend::LinuxMem(Mem::new()),
        CAP_VFS => Backend::XnuVfs(Fs::new(false)),
        CAP_DEVICE => Backend::LinuxDevice(Device),
        CAP_SECURITY => Backend::XnuSecurity(Security),
        CAP_POWER => Backend::MalusPower(Power::new(1)),
        CAP_TIME => Backend::LinuxTime(Clock::new()),
        CAP_NETWORK => Backend::FreebsdNet(Net::new()),
        CAP_USERSPACE => Backend::FreebsdUserspace(Procs::new()),
        CAP_IOKIT => Backend::XnuIokit(Iokit::new()),
        CAP_DYLD => Backend::XnuDyld(Dyld::new()),
        CAP_DEBUG => Backend::LinuxDebug(DebugLog::new()),
        _ => Backend::None,
    }
}

fn backend_for(cap: u8, owner: &str) -> Backend {
    match (cap, owner) {
        (CAP_SCHEDULER, "zephyr") => Backend::ZephyrSched(ZephyrSched::new()),
        (CAP_SCHEDULER, "malus") => Backend::MalusSched(MalusSched::new()),
        (CAP_IPC, "sel4") | (CAP_IPC, "redox") => Backend::Sel4Ipc(Rendezvous::new()),
        (CAP_MEMORY, "malus") => Backend::MalusMem(Mem::new()),
        (CAP_MEMORY, "sel4") => Backend::Sel4Mem(Mem::new()),
        (CAP_VFS, "redox") => Backend::RedoxVfs(Fs::new(true)),
        (CAP_POWER, "zephyr") => Backend::ZephyrPower(Power::new(2)),
        (CAP_DEBUG, "zephyr") | (CAP_DEBUG, "sel4") => Backend::LinuxDebug(DebugLog::new()),
        _ => fallback_backend(cap),
    }
}

/// A fused kernel that does not just describe services — it runs them.
#[derive(Clone, Copy)]
pub struct SuperKernel {
    services: [Backend; SERVICE_COUNT],
    owners: [[u8; MAX_NAME]; SERVICE_COUNT],
    owner_lens: [u8; SERVICE_COUNT],
}

impl SuperKernel {
    /// Bind every graft winner to a live backend. Missing winners stay `None`.
    pub fn from_registry(registry: &GraftRegistry) -> Self {
        let mut sk = Self {
            services: [Backend::None; SERVICE_COUNT],
            owners: [[0; MAX_NAME]; SERVICE_COUNT],
            owner_lens: [0; SERVICE_COUNT],
        };
        for (i, &cap) in ALL_SERVICES.iter().enumerate() {
            let Some((slot, _)) = registry.best_for(cap) else {
                continue;
            };
            let Some(g) = registry.get(slot) else {
                continue;
            };
            sk.owners[i] = g.name;
            sk.owner_lens[i] = g.name.iter().position(|&b| b == 0).unwrap_or(MAX_NAME) as u8;
            sk.services[i] = backend_for(cap, g.name_str());
        }
        sk
    }

    /// The graft that won this service in the fused image.
    pub fn owner(&self, cap: u8) -> &str {
        let i = cap as usize;
        if i >= SERVICE_COUNT {
            return "?";
        }
        let n = self.owner_lens[i] as usize;
        core::str::from_utf8(&self.owners[i][..n]).unwrap_or("?")
    }

    pub fn backend_name(&self, cap: u8) -> &'static str {
        if cap as usize >= SERVICE_COUNT {
            return "none";
        }
        self.services[cap as usize].name()
    }

    /// Uniform C-shaped call: `invoke(cap, op, arg) -> u32`.
    pub fn invoke(&mut self, cap: u8, op: u8, arg: u32) -> u32 {
        if cap as usize >= SERVICE_COUNT {
            return 0;
        }
        self.services[cap as usize].call(op, arg)
    }

    pub fn is_live(&self, cap: u8) -> bool {
        self.backend_name(cap) != "none"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graft_core::descriptor_catalog;

    #[test]
    fn catalog_builds_a_live_service_for_every_winner() {
        let (registry, _) = descriptor_catalog();
        let sk = SuperKernel::from_registry(&registry);
        for &cap in ALL_SERVICES.iter() {
            assert!(sk.is_live(cap), "service {} has no backend", cap);
        }
        assert_eq!(sk.owner(CAP_SCHEDULER), "linux");
        assert_eq!(sk.backend_name(CAP_SCHEDULER), "linux-sched");
        assert_eq!(sk.owner(CAP_IPC), "xnu");
        assert_eq!(sk.backend_name(CAP_IPC), "xnu-ipc");
        assert_eq!(sk.owner(CAP_NETWORK), "freebsd");
    }

    #[test]
    fn scheduler_really_schedules_tasks() {
        let mut sk = SuperKernel::from_registry(&descriptor_catalog().0);
        assert_eq!(sk.invoke(CAP_SCHEDULER, OP_SUBMIT, 10u32 << 2), 1);
        assert_eq!(sk.invoke(CAP_SCHEDULER, OP_SUBMIT, (11u32 << 2) | 3), 1);
        assert_eq!(sk.invoke(CAP_SCHEDULER, OP_PENDING, 0), 2);
        assert_eq!(sk.invoke(CAP_SCHEDULER, OP_TICK, 0), 11);
    }

    #[test]
    fn ipc_really_moves_messages() {
        let mut sk = SuperKernel::from_registry(&descriptor_catalog().0);
        assert_eq!(sk.invoke(CAP_IPC, OP_SEND, 0xabcd), 1);
        assert_eq!(sk.invoke(CAP_IPC, OP_PENDING, 0), 1);
        assert_eq!(sk.invoke(CAP_IPC, OP_RECV, 0), 0xabcd);
        assert_eq!(sk.invoke(CAP_IPC, OP_RECV, 0), 0);
    }

    #[test]
    fn vfs_network_power_time_are_stateful() {
        let mut sk = SuperKernel::from_registry(&descriptor_catalog().0);
        assert_eq!(sk.invoke(CAP_VFS, OP_WRITE, b'Z' as u32), 1);
        assert_eq!(sk.invoke(CAP_VFS, OP_LEN, 0), 1);
        assert_eq!(sk.invoke(CAP_VFS, OP_READ, 0), b'Z' as u32);

        assert_eq!(sk.invoke(CAP_NETWORK, OP_SEND_PKT, 0x1234), 1);
        assert_eq!(sk.invoke(CAP_NETWORK, OP_RECV_PKT, 0), 0x1234);

        assert_eq!(sk.invoke(CAP_POWER, OP_SET, 2), 1);
        assert_eq!(sk.invoke(CAP_POWER, OP_GET, 0), 2);
        assert_eq!(sk.invoke(CAP_TIME, OP_ADVANCE, 7), 7);
        assert_eq!(sk.invoke(CAP_TIME, OP_NOW, 0), 7);
    }

    #[test]
    fn invalid_calls_and_wrong_credentials_are_refused() {
        let mut sk = SuperKernel::from_registry(&descriptor_catalog().0);
        assert_eq!(sk.invoke(200, OP_TICK, 0), 0);
        assert_eq!(sk.invoke(CAP_SECURITY, OP_CHECK, 0), 0);
        assert_eq!(sk.invoke(CAP_SECURITY, OP_CHECK, 1), 1);
    }
}
