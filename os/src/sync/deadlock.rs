//! Deadlock detection using the banker's algorithm

use crate::task::{ProcessControlBlock, ProcessControlBlockInner};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefMut;

const DEAD: isize = -0xdead;

/// Return value when a deadlock is detected
pub const DEADLOCK_DETECTED: isize = DEAD;

/// Run the banker's safety algorithm
fn is_safe(available: &[usize], allocation: &[Vec<usize>], need: &[Vec<usize>]) -> bool {
    let n = allocation.len();
    let m = available.len();
    let mut work = available.to_vec();
    let mut finish = vec![false; n];
    loop {
        let mut found = false;
        for i in 0..n {
            if finish[i] {
                continue;
            }
            if (0..m).all(|j| need[i][j] <= work[j]) {
                for j in 0..m {
                    work[j] += allocation[i][j];
                }
                finish[i] = true;
                found = true;
            }
        }
        if !found {
            break;
        }
    }
    finish.iter().all(|&f| f)
}

fn thread_count(inner: &ProcessControlBlockInner) -> usize {
    inner.tasks.len()
}

fn thread_finished(inner: &ProcessControlBlockInner, tid: usize) -> bool {
    inner
        .tasks
        .get(tid)
        .map_or(true, |t| t.is_none())
}

/// Check whether locking `mutex_id` by `tid` would cause deadlock
pub fn check_mutex_deadlock(
    inner: &mut RefMut<'_, ProcessControlBlockInner>,
    tid: usize,
    mutex_id: usize,
) -> bool {
    let n = thread_count(inner);
    let m = inner.mutex_list.len();
    if mutex_id >= m || inner.mutex_list[mutex_id].is_none() {
        return false;
    }
    let mut available = vec![0usize; m];
    let mut allocation = vec![vec![0usize; m]; n];
    let mut need = vec![vec![0usize; m]; n];

    for (j, mutex_opt) in inner.mutex_list.iter().enumerate() {
        if let Some(mutex) = mutex_opt {
            if let Some((avail, owner, waiters)) = mutex.deadlock_info() {
                available[j] = avail;
                if let Some(owner_tid) = owner {
                    if owner_tid < n {
                        allocation[owner_tid][j] = 1;
                    }
                }
                for waiter_tid in waiters {
                    if waiter_tid < n {
                        need[waiter_tid][j] += 1;
                    }
                }
            }
        }
    }

    for i in 0..n {
        if thread_finished(inner, i) {
            allocation[i].fill(0);
            need[i].fill(0);
        }
    }

    // simulate the lock request
    if available[mutex_id] > 0 {
        available[mutex_id] -= 1;
        allocation[tid][mutex_id] += 1;
    } else {
        need[tid][mutex_id] += 1;
    }

    !is_safe(&available, &allocation, &need)
}

/// Check whether `semaphore_down` on `sem_id` by `tid` would cause deadlock
pub fn check_sem_deadlock(
    inner: &mut RefMut<'_, ProcessControlBlockInner>,
    tid: usize,
    sem_id: usize,
) -> bool {
    let n = thread_count(inner);
    let m = inner.semaphore_list.len();
    if sem_id >= m || inner.semaphore_list[sem_id].is_none() {
        return false;
    }
    let mut available = vec![0usize; m];
    let mut allocation = inner.sem_allocation.clone();
    let mut need = vec![vec![0usize; m]; n];

    // Safety: ensure allocation rows match task count
    if allocation.len() < n {
        while allocation.len() < n {
            allocation.push(vec![0; m]);
        }
    }

    for i in 0..n {
        while allocation[i].len() < m {
            allocation[i].push(0);
        }
    }

    for (j, sem_opt) in inner.semaphore_list.iter().enumerate() {
        if let Some(sem) = sem_opt {
            let sem_inner = sem.inner.exclusive_access();
            available[j] = sem_inner.count.max(0) as usize;
            for task in sem_inner.wait_queue.iter() {
                let waiter_tid = task.inner_exclusive_access().res.as_ref().unwrap().tid;
                if waiter_tid < n {
                    need[waiter_tid][j] += 1;
                }
            }
        }
    }

    for i in 0..n {
        if thread_finished(inner, i) {
            allocation[i].fill(0);
            need[i].fill(0);
        }
    }

    // simulate the down request
    if available[sem_id] > 0 {
        available[sem_id] -= 1;
        allocation[tid][sem_id] += 1;
    } else {
        need[tid][sem_id] += 1;
    }

    !is_safe(&available, &allocation, &need)
}

/// Enable or disable deadlock detection for the current process
pub fn enable_deadlock_detect(process: &ProcessControlBlock, enabled: usize) -> isize {
    if enabled > 1 {
        return -1;
    }
    process.inner_exclusive_access().deadlock_detect_enabled = enabled == 1;
    0
}

/// Ensure sem_allocation has a row for the given thread
pub fn ensure_thread_allocation(inner: &mut ProcessControlBlockInner, tid: usize) {
    while inner.sem_allocation.len() <= tid {
        inner.sem_allocation.push(vec![0; inner.semaphore_list.len()]);
    }
}

/// Add a column when a new semaphore is created
pub fn add_semaphore_column(inner: &mut ProcessControlBlockInner) {
    for row in inner.sem_allocation.iter_mut() {
        row.push(0);
    }
}
