use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static BYTES: AtomicU64 = AtomicU64::new(0);
struct Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p=System.alloc(l);
        if !p.is_null() { BYTES.fetch_add(l.size() as u64,Relaxed); }
        p
    }
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8 {
        let p=System.alloc_zeroed(l);
        if !p.is_null() { BYTES.fetch_add(l.size() as u64,Relaxed); }
        p
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) {System.dealloc(p,l)}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8 {
        let p=System.realloc(p,l,n);
        if !p.is_null() {BYTES.fetch_add(n as u64,Relaxed);}
        p
    }
}
#[global_allocator] static ALLOCATOR:Count=Count;
