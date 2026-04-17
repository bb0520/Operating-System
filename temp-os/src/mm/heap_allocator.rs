//! The global allocator
use crate::config::KERNEL_HEAP_SIZE;
use crate::timer::get_time;
use alloc::{boxed::Box, vec::Vec};
use buddy_system_allocator::LockedHeap;

#[global_allocator]
/// heap allocator instance
static HEAP_ALLOCATOR: LockedHeap = LockedHeap::empty();

#[alloc_error_handler]
/// panic when heap allocation error occurs
pub fn handle_alloc_error(layout: core::alloc::Layout) -> ! {
    panic!("Heap allocation error, layout = {:?}", layout);
}
/// heap space ([u8; KERNEL_HEAP_SIZE])
static mut HEAP_SPACE: [u8; KERNEL_HEAP_SIZE] = [0; KERNEL_HEAP_SIZE];
/// initiate heap allocator
pub fn init_heap() {
    unsafe {
        HEAP_ALLOCATOR
            .lock()
            .init(HEAP_SPACE.as_ptr() as usize, KERNEL_HEAP_SIZE);
    }
}

#[allow(unused)]
/// verify basic heap allocation correctness
pub fn heap_test() {
    extern "C" {
        fn sbss();
        fn ebss();
    }
    let bss_range = sbss as usize..ebss as usize;
    let a = Box::new(5);
    assert_eq!(*a, 5);
    assert!(bss_range.contains(&(a.as_ref() as *const _ as usize)));
    drop(a);
    let mut v: Vec<usize> = Vec::new();
    for i in 0..500 {
        v.push(i);
    }
    for (i, val) in v.iter().take(500).enumerate() {
        assert_eq!(*val, i);
    }
    assert!(bss_range.contains(&(v.as_ptr() as usize)));
    drop(v);
    println!("heap_test passed!");
}

#[allow(unused)]
/// benchmark heap allocation under mixed workloads
pub fn heap_benchmark() {
    let start = get_time();

    let first = Box::new([0u8; 512]);
    let first_sum: usize = first.iter().map(|&b| b as usize).sum();
    assert_eq!(first_sum, 0);
    drop(first);

    let mut v: Vec<usize> = Vec::with_capacity(256);
    for i in 0..256 {
        v.push(i * i);
    }
    for (i, value) in v.iter().enumerate() {
        assert_eq!(*value, i * i);
    }
    drop(v);

    let second = Box::new([0x5au8; 1024]);
    assert!(second.iter().all(|&b| b == 0x5a));
    drop(second);

    let elapsed = get_time() - start;
    println!("heap_test benchmark_ticks={}", elapsed);
    println!("heap_test passed!");
}
