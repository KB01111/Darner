//! Always-on, lock-free monotonic telemetry counters for the F3 overlay and CSV
//! play-log (`bench.rs`, `host/frame_log.rs`, `host/panel.rs`).
//!
//! Every counter here uses `AtomicU64` with `Ordering::Relaxed`, never resets to
//! zero on periodic log lines, allocates nothing, and takes no locks on per-draw,
//! per-command, or VEH fault paths. Consumers compute per-frame deltas by
//! subtracting consecutive snapshots.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[cfg(windows)]
use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, OwnedHandle};
#[cfg(windows)]
use std::sync::OnceLock;

#[cfg(windows)]
static TITLE_MAIN: OnceLock<OwnedHandle> = OnceLock::new();

/// Keeps a handle to the title's entry thread for frame CPU accounting.
/// Its handle stays valid even after the caller joins the thread.
#[cfg(windows)]
pub fn record_title_main(thread: BorrowedHandle<'_>) {
    match thread.try_clone_to_owned() {
        Ok(handle) => { let _ = TITLE_MAIN.set(handle); }
        Err(error) => tracing::debug!(%error, "could not sample title main thread CPU time"),
    }
}

/// CPU time charged to the title's main thread since it started, in µs.
#[cfg(windows)]
pub(crate) fn title_cpu_us() -> Option<u64> {
    thread_cpu_us(TITLE_MAIN.get()?.as_handle())
}

#[cfg(windows)]
fn thread_cpu_us(thread: BorrowedHandle<'_>) -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetThreadTimes;

    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: The borrow keeps the thread handle open and all four outputs are writable.
    let ok = unsafe { GetThreadTimes(thread.as_raw_handle(), &mut created, &mut exited, &mut kernel, &mut user) };
    let ticks = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (ok != 0).then(|| (ticks(kernel) + ticks(user)) / 10)
}

/// Monotonic total of CPU->GPU PCIe upload bytes not already tracked by
/// `host::PREPARING[1]` or `draw::HEAP_TEXTURE_BYTES` (card buffer uploads from
/// `shadow::CARD_STATS[0]` and `heap_twin` 4 KiB page syncs).
static PCIE_UPLOAD_BYTES: AtomicU64 = AtomicU64::new(0);

/// Monotonic total of GPU->CPU PCIe DMA readback bytes across `host::card_back` /
/// relay fetches, `gpu_owned::read_back`, and `texback::land`.
static PCIE_READBACK_BYTES: AtomicU64 = AtomicU64::new(0);

/// Monotonic total of VEH lazy GPU->CPU readback faults handled by `gpu_owned`.
static VEH_READBACK_FAULTS: AtomicU64 = AtomicU64::new(0);

/// Monotonic total of host D3D12 barriers emitted (`ResourceBarrier` and
/// enhanced `Barrier` calls).
static BARRIERS_EMITTED: AtomicU64 = AtomicU64::new(0);

/// Monotonic total of guest barriers coalesced, narrowed, or elided before
/// reaching the host command list.
static BARRIERS_COALESCED: AtomicU64 = AtomicU64::new(0);

/// Monotonic total of extra GPU sync wait microseconds outside `host::SUBMISSION_US[1]`
/// (for example, VEH readback fence waits in `gpu_owned::wait_host`).
static GPU_SYNC_WAIT_US: AtomicU64 = AtomicU64::new(0);

#[inline]
pub(crate) fn add_pcie_upload_bytes(bytes: u64) {
    PCIE_UPLOAD_BYTES.fetch_add(bytes, Relaxed);
}

#[inline]
pub(crate) fn pcie_upload_bytes() -> u64 {
    PCIE_UPLOAD_BYTES.load(Relaxed)
}

#[inline]
pub(crate) fn add_pcie_readback_bytes(bytes: u64) {
    PCIE_READBACK_BYTES.fetch_add(bytes, Relaxed);
}

#[inline]
pub(crate) fn pcie_readback_bytes() -> u64 {
    PCIE_READBACK_BYTES.load(Relaxed)
}

#[inline]
pub(crate) fn add_veh_readback_faults(count: u64) {
    VEH_READBACK_FAULTS.fetch_add(count, Relaxed);
}

#[inline]
pub(crate) fn veh_readback_faults() -> u64 {
    VEH_READBACK_FAULTS.load(Relaxed)
}

#[inline]
pub(crate) fn add_barriers_emitted(count: u64) {
    BARRIERS_EMITTED.fetch_add(count, Relaxed);
}

#[inline]
pub(crate) fn barriers_emitted() -> u64 {
    BARRIERS_EMITTED.load(Relaxed)
}

#[inline]
pub(crate) fn add_barriers_coalesced(count: u64) {
    BARRIERS_COALESCED.fetch_add(count, Relaxed);
}

#[inline]
pub(crate) fn barriers_coalesced() -> u64 {
    BARRIERS_COALESCED.load(Relaxed)
}

#[inline]
pub(crate) fn add_gpu_sync_wait_us(us: u64) {
    GPU_SYNC_WAIT_US.fetch_add(us, Relaxed);
}

#[inline]
pub(crate) fn gpu_sync_wait_us() -> u64 {
    GPU_SYNC_WAIT_US.load(Relaxed)
}

/// Snapshot of the always-on monotonic counters in this module, for tests and
/// diagnostics.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub(crate) pcie_upload_bytes: u64,
    pub(crate) pcie_readback_bytes: u64,
    pub(crate) veh_readback_faults: u64,
    pub(crate) barriers_emitted: u64,
    pub(crate) barriers_coalesced: u64,
    pub(crate) gpu_sync_wait_us: u64,
}

#[cfg(test)]
impl Snapshot {
    pub(crate) fn now() -> Self {
        Self {
            pcie_upload_bytes: pcie_upload_bytes(),
            pcie_readback_bytes: pcie_readback_bytes(),
            veh_readback_faults: veh_readback_faults(),
            barriers_emitted: barriers_emitted(),
            barriers_coalesced: barriers_coalesced(),
            gpu_sync_wait_us: gpu_sync_wait_us(),
        }
    }

    pub(crate) fn delta_since(self, before: Self) -> Self {
        Self {
            pcie_upload_bytes: self.pcie_upload_bytes.wrapping_sub(before.pcie_upload_bytes),
            pcie_readback_bytes: self.pcie_readback_bytes.wrapping_sub(before.pcie_readback_bytes),
            veh_readback_faults: self.veh_readback_faults.wrapping_sub(before.veh_readback_faults),
            barriers_emitted: self.barriers_emitted.wrapping_sub(before.barriers_emitted),
            barriers_coalesced: self.barriers_coalesced.wrapping_sub(before.barriers_coalesced),
            gpu_sync_wait_us: self.gpu_sync_wait_us.wrapping_sub(before.gpu_sync_wait_us),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_snapshot_deltas_accumulate_monotonically() {
        let before = Snapshot::now();
        add_pcie_upload_bytes(4096);
        add_pcie_readback_bytes(65_536);
        add_veh_readback_faults(2);
        add_barriers_emitted(5);
        add_barriers_coalesced(3);
        add_gpu_sync_wait_us(250);
        let after = Snapshot::now();
        let delta = after.delta_since(before);
        assert!(delta.pcie_upload_bytes >= 4096);
        assert!(delta.pcie_readback_bytes >= 65_536);
        assert!(delta.veh_readback_faults >= 2);
        assert!(delta.barriers_emitted >= 5);
        assert!(delta.barriers_coalesced >= 3);
        assert!(delta.gpu_sync_wait_us >= 250);
    }

    #[cfg(windows)]
    #[test]
    fn samples_a_thread_with_an_owned_handle_after_join() {
        let thread = std::thread::spawn(|| {});
        let handle = thread.as_handle().try_clone_to_owned().unwrap();
        thread.join().unwrap();
        assert!(thread_cpu_us(handle.as_handle()).is_some());
    }
}
