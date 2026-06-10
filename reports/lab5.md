# 一、实现功能

1. **新建 `os/src/sync/deadlock.rs`**：基于银行家算法的死锁检测模块，实现 `is_safe` 安全性检查算法、`check_mutex_deadlock`（检查互斥锁加锁是否导致死锁）、`check_sem_deadlock`（检查信号量 down 是否导致死锁）、`enable_deadlock_detect`（启用/禁用死锁检测）、`ensure_thread_allocation`（确保信号量分配矩阵的行数足够）和 `add_semaphore_column`（创建新信号量时增加一列）。

2. **修改 `os/src/sync/mod.rs`**：添加 `deadlock` 模块的引用，公开导出死锁检测相关函数和常量。

3. **修改 `os/src/sync/mutex.rs`**：在 `Mutex` trait 中添加 `deadlock_info()` 方法，为 `MutexSpin` 和 `MutexBlocking` 分别实现，返回锁状态、持有者和等待队列信息；为 `MutexBlocking` 增加 `owner` 字段追踪锁持有者。

4. **修改 `os/src/syscall/sync.rs`**：在 `sys_mutex_lock` 中添加启用死锁检测时的调用；在 `sys_semaphore_create` 中维护分配矩阵；在 `sys_semaphore_up` 中跟踪分配矩阵递减；将 `sys_semaphore_down` 内联展开，加入死锁检测和分配矩阵递增/递减；实现 `sys_enable_deadlock_detect` 系统调用。

5. **修改 `os/src/syscall/thread.rs`**：在 `sys_thread_create` 中为新线程扩展分配矩阵行。

6. **修改 `os/src/task/process.rs`**：为 `ProcessControlBlockInner` 添加 `deadlock_detect_enabled: bool` 和 `sem_allocation: Vec<Vec<usize>>` 字段。

7. **修改 `os/src/task/mod.rs`**：公开导出 `ProcessControlBlockInner`。

**花费时间：** 约 10 小时

# 二、简答题

### 1. 主线程（thread 0）退出时，整个进程退出，需要回收所有线程及其资源

**哪些资源需要回收？**

- **线程相关资源：**
  - 每个线程的内核栈（`KernelStack`）和线程 ID（`tid`）
  - 线程的 `TaskControlBlock` 本身
  - 线程的用户态资源（`TaskUserRes`，包括 trap 上下文和用户栈）
- **进程相关资源：**
  - 用户地址空间（`memory_set`）中的数据页
  - 文件描述符表（`fd_table`）
  - PID（从 `PID2PCB` 中移除映射）
  - 信号处理相关状态
  - 子进程（重新托管给 `INITPROC`）
- **同步相关资源：**
  - 互斥锁列表、信号量列表、条件变量列表
- **调度相关资源：**
  - 就绪队列中的线程引用（通过 `remove_inactive_task` 移除）
  - 计时器队列中的线程引用（通过 `remove_timer` 移除）

**其他线程的 TaskControlBlock 可能在哪里被引用？是否需要回收？**

| 引用位置 | 说明 | 是否需要回收 |
|---------|------|-------------|
| `TASK_MANAGER.ready_queue` | 就绪队列可能持有 Ready 状态线程的 Arc | 是，需要在退出时通过 `remove_inactive_task` 移除 |
| 信号量的 `wait_queue` | 线程阻塞在 `semaphore_down` 时被加入等待队列 | 是，PCB 释放时会自动丢弃，但需先确保没有线程在等待 |
| 互斥锁的 `wait_queue` | 线程阻塞在 `mutex_lock` 时被加入等待队列 | 同上 |
| `TIMERS` 计时器堆 | `sys_sleep` 等操作将线程加入计时器 | 是，通过 `remove_timer` 移除 |
| `PID2PCB` 全局映射 | 进程控制块的全局引用 | 是，通过 `remove_from_pid2process` 移除 |
| 子进程的 `parent` 引用 | 子进程持有父进程的 `Weak<ProcessControlBlock>` | 否，使用 Weak 引用，父进程释放后自动失效 |

**每个引用是否需要回收？**

需要回收的引用（强引用 `Arc`）：

- `ready_queue`、信号量/互斥锁的 `wait_queue`、`TIMERS` 中的引用都是强引用，如果不主动移除，`TaskControlBlock` 将无法被释放，造成内存泄漏。
- `PID2PCB` 中的强引用阻止 PCB 回收，必须主动移除。

不需要回收的引用：

- 子进程 `parent` 使用的是 `Weak` 弱引用，父进程退出后 `Weak::upgrade()` 返回 `None`，不会影响 PCB 的释放。
- 其他线程的 `tasks[]` 数组中的引用需要明确设置对应槽位为 `None` 来释放。
- 进程退出时 `process_inner.tasks.clear()` 会释放所有线程的强引用。


### 2. 比较两种 Mutex 实现（MutexSpin vs MutexBlocking）

两种互斥锁实现的核心区别如下：

| 特性 | MutexSpin | MutexBlocking |
|------|-----------|---------------|
| **等待机制** | 循环检查锁状态，若锁定则调用 `suspend_current_and_run_next()` 主动让出 CPU | 若锁已被占用，调用 `block_current_and_run_next()` 将任务阻塞 |
| **锁持有者追踪** | 不记录持有者（`deadlock_info` 返回 `owner=None`） | 记录当前持有者线程 ID（`owner: Option<usize>`） |
| **等待队列** | 无等待队列，竞争者通过调度再次尝试 | 有 `wait_queue: VecDeque<Arc<TaskControlBlock>>`，等待者被加入队列 |
| **解锁行为** | 直接将 `locked` 置为 `false`，等待者下次被调度时发现锁可用 | 从等待队列中唤醒队首任务，将锁所有权转移给该任务 |
| **CPU 开销** | 等待线程反复进入调度（suspend → 重新调度 → 检查），增加了调度器压力 | 等待线程完全阻塞，不参与调度，直到被显式唤醒 |
| **公平性** | 不保证公平，依赖调度顺序 | 有队列保证 FIFO 顺序，较公平 |

**潜在问题：**

- **MutexSpin 的问题：**
  - 虽然使用了 `suspend_current_and_run_next()` 避免纯忙等，但每次被调度后只检查一次锁状态，若锁仍被占用则立即再次让出，造成频繁的上下文切换，调度开销较大。
  - 不记录持有者，无法准确提供死锁检测所需的持有者信息（`deadlock_info` 返回 `owner=None`），导致基于持有者-等待者图的死锁检测精度降低。

- **MutexBlocking 的问题：**
  - 实现复杂，需要正确处理等待队列的入队、出队和所有权转移。
  - 解锁时唤醒等待者涉及额外的调度开销（`wakeup_task`）。

整体而言，MutexBlocking 在 CPU 效率和公平性方面优于 MutexSpin，但实现复杂度更高；MutexSpin 实现简单，适合短临界区的场景。


# 三、荣誉准则

1. 在完成本次实验的过程（含此前学习的过程）中，我曾分别与 **以下各位** 就（与本次实验相关的）以下方面做过交流，还在代码中对应的位置以注释形式记录了具体的交流对象及内容：

   > 无

2. 此外，我也参考了 **以下资料** ，还在代码中对应的位置以注释形式记录了具体的参考来源及内容：

   > 无

3. 我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

4. 我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按"-100"分计。
