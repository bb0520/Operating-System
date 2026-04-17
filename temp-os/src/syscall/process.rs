//! Process management syscalls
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
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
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
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
