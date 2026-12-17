//! Windows demo diagnostics. Only the instrumented binary installs this meter.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary};

static LIVE: AtomicUsize = AtomicUsize::new(0);

/// Count requested Rust bytes, excluding allocator metadata and native allocations.
pub struct Meter;

// SAFETY: All pointers, layouts and results pass directly through to System.
// The counters never allocate, panic or call the logger.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            LIVE.fetch_add(layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            LIVE.fetch_add(layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            LIVE.fetch_add(size.wrapping_sub(layout.size()), Relaxed);
        }
        next
    }
}

pub(super) fn sample() -> String {
    let live = LIVE.load(Relaxed);
    let mut heap = HEAP_SUMMARY {
        cb: size_of::<HEAP_SUMMARY>() as u32,
        ..Default::default()
    };
    // SAFETY: the default heap lives for the process lifetime. The output
    // points to an initialized, correctly sized structure for the entire call.
    let ok = unsafe { HeapSummary(GetProcessHeap(), 0, &mut heap) };
    if ok == 0 {
        return format!(" rust={live}");
    }
    format!(
        " rust={live} allocated={} committed={}",
        heap.cbAllocated, heap.cbCommitted
    )
}
