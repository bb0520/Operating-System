//! Process management syscalls
use alloc::sync::Arc;

use crate::{
    loader::get_app_data_by_name,
    mm::{translated_refmut, translated_str},
    task::{
        add_task, current_task, current_user_token, exit_current_and_run_next,
        suspend_current_and_run_next,
    },
};
use crate::{
    task::{change_program_brk, exit_current_and_run_next, suspend_current_and_run_next},
    timer::get_time_us,
};
use crate::task::{get_syscall_count, current_user_token};
use crate::mm::{translated_byte_buffer, VirtAddr, PageTable, PTEFlags, MapPermission};


#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(exit_code: i32) -> ! {
    trace!("kernel:pid[{}] sys_exit", current_task().unwrap().pid.0);
    exit_current_and_run_next(exit_code);
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel:pid[{}] sys_yield", current_task().unwrap().pid.0);
    suspend_current_and_run_next();
    0
}

pub fn sys_getpid() -> isize {
    trace!("kernel: sys_getpid pid:{}", current_task().unwrap().pid.0);
    current_task().unwrap().pid.0 as isize
}

pub fn sys_fork() -> isize {
    trace!("kernel:pid[{}] sys_fork", current_task().unwrap().pid.0);
    let current_task = current_task().unwrap();
    let new_task = current_task.fork();
    let new_pid = new_task.pid.0;
    // modify trap context of new_task, because it returns immediately after switching
    let trap_cx = new_task.inner_exclusive_access().get_trap_cx();
    // we do not have to move to next instruction since we have done it before
    // for child process, fork returns 0
    trap_cx.x[10] = 0;
    // add new task to scheduler
    add_task(new_task);
    new_pid as isize
}

pub fn sys_exec(path: *const u8) -> isize {
    trace!("kernel:pid[{}] sys_exec", current_task().unwrap().pid.0);
    let token = current_user_token();
    let path = translated_str(token, path);
    if let Some(data) = get_app_data_by_name(path.as_str()) {
        let task = current_task().unwrap();
        task.exec(data);
        0
    } else {
        -1
    }
}

/// If there is not a child process whose pid is same as given, return -1.
/// Else if there is a child process but it is still running, return -2.
pub fn sys_waitpid(pid: isize, exit_code_ptr: *mut i32) -> isize {
    trace!("kernel::pid[{}] sys_waitpid [{}]", current_task().unwrap().pid.0, pid);
    let task = current_task().unwrap();
    // find a child process

    // ---- access current PCB exclusively
    let mut inner = task.inner_exclusive_access();
    if !inner
        .children
        .iter()
        .any(|p| pid == -1 || pid as usize == p.getpid())
    {
        return -1;
        // ---- release current PCB
    }
    let pair = inner.children.iter().enumerate().find(|(_, p)| {
        // ++++ temporarily access child PCB exclusively
        p.inner_exclusive_access().is_zombie() && (pid == -1 || pid as usize == p.getpid())
        // ++++ release child PCB
    });
    if let Some((idx, _)) = pair {
        let child = inner.children.remove(idx);
        // confirm that child will be deallocated after being removed from children list
        assert_eq!(Arc::strong_count(&child), 1);
        let found_pid = child.getpid();
        // ++++ temporarily access child PCB exclusively
        let exit_code = child.inner_exclusive_access().exit_code;
        // ++++ release child PCB
        *translated_refmut(inner.memory_set.token(), exit_code_ptr) = exit_code;
        found_pid as isize
    } else {
        -2
    }
    // ---- release current PCB automatically
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(_ts: *mut TimeVal, _tz: usize) -> isize {
    trace!(
        "kernel:pid[{}] sys_get_time NOT IMPLEMENTED",
        current_task().unwrap().pid.0
    );
    -1
}

/// YOUR JOB: Implement mmap.
pub fn sys_mmap(_start: usize, _len: usize, _port: usize) -> isize {
    trace!(
        "kernel:pid[{}] sys_mmap NOT IMPLEMENTED",
        current_task().unwrap().pid.0
    );
    -1
}

/// YOUR JOB: Implement munmap.
pub fn sys_munmap(_start: usize, _len: usize) -> isize {
    trace!(
        "kernel:pid[{}] sys_munmap NOT IMPLEMENTED",
        current_task().unwrap().pid.0
    );
    -1
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    trace!("kernel: sys_get_time");

    
    let us = get_time_us();
    let time_val = TimeVal {
        sec: us / 1_000_000,
        usec: us % 1_000_000,
    };

    let token = current_user_token();
    let buffers = translated_byte_buffer(
        token, 
        ts as *const u8, 
        core::mem::size_of::<TimeVal>()
    );
    let mut current_offset = 0;
    let src_ptr = &time_val as *const TimeVal as *const u8;
    
    for buffer in buffers {
        let len = buffer.len();
        unsafe {
            core::ptr::copy_nonoverlapping(
                src_ptr.add(current_offset),
                buffer.as_mut_ptr(),
                len
            );
        }
        current_offset += len;
    }
    0
}

/// TODO: Finish sys_trace to pass testcases
/// HINT: You might reimplement it with virtual memory management.
pub fn sys_trace(trace_request: usize, id: usize, data: usize) -> isize {
    trace!("kernel: sys_trace");
    let token = current_user_token();
    let page_table = PageTable::from_token(token);
    
    // 把 id 转为虚拟页号
    let va = VirtAddr::from(id);
    let vpn = va.floor();

    match trace_request {
        // 0: 读取 1 字节
        0 => {
            // 校验是否有 User + Read 权限
            if page_table.check_permission(vpn, PTEFlags::R).is_err() {
                return -1; // 权限不足或未映射，返回 -1
            }
            
            // 校验通过，安全读取
            let buffers = translated_byte_buffer(token, id as *const u8, 1);
            buffers[0][0] as isize
        }
        
        // 1: 写入 1 字节
        1 => {
            // 校验是否有 User + Write 权限
            if page_table.check_permission(vpn, PTEFlags::W).is_err() {
                return -1; // 权限不足或未映射，返回 -1
            }
            
            // 校验通过，安全写入
            let mut buffers = translated_byte_buffer(token, id as *const u8, 1);
            buffers[0][0] = data as u8;
            0
        }
        
        // 2: 获取系统调用次数（这个通常是第三章留下的逻辑，直接复用）
        2 => {
            get_syscall_count(id)
        }
        
        _ => -1,
    }
}

// YOUR JOB: Implement mmap.
pub fn sys_mmap(start: usize, len: usize, prot: usize) -> isize {
    trace!("kernel: sys_mmap");
    if start % 4096 != 0 {
        return -1;
    }
    // 2. 参数校验：prot 的低三位以外必须为 0，且不能全为 0 (至少有读/写/执行之一)
    if (prot & !0x7 != 0) || (prot & 0x7 == 0) {
        return -1;
    }

    // 3. 权限转换：prot (1,2,4) -> MapPermission (R,W,X,U)
    // 必须加上 MapPermission::U，否则用户态无法访问
    let mut permission = MapPermission::U;
    if prot & 0x1 != 0 { permission |= MapPermission::R; }
    if prot & 0x2 != 0 { permission |= MapPermission::W; }
    if prot & 0x4 != 0 { permission |= MapPermission::X; }

    // 4. 修改当前进程地址空间
    crate::task::current_task_mmap_action(|task| {
        task.memory_set.insert_framed_area_check(
            start.into(),
            (start + len).into(),
            permission,
        )
    })
}

// YOUR JOB: Implement munmap.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    trace!("kernel: sys_munmap");
    if start % 4096 != 0 {
        return -1;
    }

    crate::task::current_task_mmap_action(|task| {
        task.memory_set.remove_framed_area(
            start.into(),
            (start + len).into(),
        )
    })
}

/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel:pid[{}] sys_sbrk", current_task().unwrap().pid.0);
    if let Some(old_brk) = current_task().unwrap().change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}

/// YOUR JOB: Implement spawn.
/// HINT: fork + exec =/= spawn
pub fn sys_spawn(_path: *const u8) -> isize {
    trace!(
        "kernel:pid[{}] sys_spawn NOT IMPLEMENTED",
        current_task().unwrap().pid.0
    );
    -1
}

// YOUR JOB: Set task priority.
pub fn sys_set_priority(_prio: isize) -> isize {
    trace!(
        "kernel:pid[{}] sys_set_priority NOT IMPLEMENTED",
        current_task().unwrap().pid.0
    );
    -1
}
