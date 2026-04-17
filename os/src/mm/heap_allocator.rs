//! The global allocator
use crate::config::KERNEL_HEAP_SIZE;
use crate::timer::get_time;
use alloc::{boxed::Box, vec, vec::Vec};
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
    const SIZES: [usize; 6] = [32, 64, 128, 256, 512, 1024];
    const ROUNDS: usize = 32;
    const BLOCKS_PER_SIZE: usize = 64;

    fn fill_bytes(buf: &mut [u8], seed: u8) {
        for (idx, byte) in buf.iter_mut().enumerate() {
            *byte = seed.wrapping_add(idx as u8);
        }
    }

    fn check_bytes(buf: &[u8], seed: u8) {
        for (idx, byte) in buf.iter().enumerate() {
            assert_eq!(*byte, seed.wrapping_add(idx as u8));
        }
    }

    let start = get_time();
    let mut total_bytes = 0usize;

    for round in 0..ROUNDS {
        let mut blocks: Vec<(usize, Vec<u8>, u8)> = Vec::new();

        for &size in SIZES.iter() {
            for index in 0..BLOCKS_PER_SIZE {
                let seed = (round * 17 + index + size) as u8;
                let mut block = vec![0u8; size];
                fill_bytes(block.as_mut_slice(), seed);
                total_bytes += size;
                blocks.push((size, block, seed));
            }
        }

        for (_, block, seed) in blocks.iter() {
            check_bytes(block.as_slice(), *seed);
        }

        for i in (0..blocks.len()).step_by(2) {
            let (_, block, seed) = &blocks[i];
            check_bytes(block.as_slice(), *seed);
        }

        blocks.drain(0..blocks.len() / 2);

        for &size in SIZES.iter().rev() {
            for index in 0..(BLOCKS_PER_SIZE / 2) {
                let seed = (round * 29 + index + size) as u8;
                let mut block = vec![0u8; size];
                fill_bytes(block.as_mut_slice(), seed);
                total_bytes += size;
                blocks.push((size, block, seed));
            }
        }

        for (_, block, seed) in blocks.iter() {
            check_bytes(block.as_slice(), *seed);
        }
    }

    let elapsed = get_time() - start;
    println!("heap_benchmark rounds={} block_sizes={:?}", ROUNDS, SIZES);
    println!("heap_benchmark total_bytes={} ticks={}", total_bytes, elapsed);
    println!("heap_benchmark passed!");
}
