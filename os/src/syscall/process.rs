//! Process management syscalls
use alloc::sync::Arc;
use crate::{
    loader::get_app_data_by_name,
    mm::{translated_refmut, translated_str,
        translated_byte_buffer, MapPermission},
    task::{
        add_task, current_task, current_user_token, exit_current_and_run_next,
        suspend_current_and_run_next,
    },
    timer::get_time_us,
};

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


    let task = current_task().unwrap();                                                                                                                             
    let mut inner = task.inner_exclusive_access();
    inner.memory_set.insert_framed_area_check(
            start.into(),
            (start + len).into(),
            permission,
        )
}

// YOUR JOB: Implement munmap.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    trace!("kernel: sys_munmap");
    if start % 4096 != 0 {
        return -1;
    }
    let task = current_task().unwrap();                                                                                                                             
    let mut inner = task.inner_exclusive_access();
    inner.memory_set.remove_framed_area(
            start.into(),
            (start + len).into(),
        )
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
pub fn sys_spawn(path: *const u8) -> isize {
    trace!("kernel:pid[{}] sys_spawn", current_task().unwrap().pid.0);

    // 1. 从用户空间读取路径
    let token = current_user_token();
    let path = translated_str(token, path);

    // 2. 查找应用
    let data = match get_app_data_by_name(&path) {
        Some(d) => d,
        None => return -1,
    };

    // 3. 获取当前进程并调用 spawn 方法
    let parent_task = current_task().unwrap();
    let child_task = parent_task.spawn(data);

    // 4. 获取子进程 PID
    let child_pid = child_task.pid.0;

    // 5. 加入调度队列
    add_task(child_task);

    child_pid as isize
}

// YOUR JOB: Set task priority.
pub fn sys_set_priority(prio: isize) -> isize {
    trace!("kernel:pid[{}] sys_set_priority", current_task().unwrap().pid.0);                                                                                   
                                                                                                                                                                  
      // 检查参数合法性：prio >= 2                                                                                                                                
      if prio < 2 {                                                                                                                                               
          return -1;                                                                                                                                              
      }                                                                                                                                                           
                                                                                                                                                                  
      // 设置当前进程的优先级                                                                                                                                     
      let task = current_task().unwrap();                   
      let mut inner = task.inner_exclusive_access();                                                                                                              
      inner.priority = prio as usize;                                                                                                                             
                                                                                                                                                                  
      prio  
}
