# 一、实现功能

1. 迁移 ch4 系统调用：修改 `sys_get_time` 使用 `translated_byte_buffer` 正确写入用户空间；修改 `sys_mmap` 和 `sys_munmap` 以适应 ch5 的进程模型，通过 `current_task()` 获取当前进程并访问其 `memory_set` 进行地址空间操作。

2. 实现 `sys_spawn` 系统调用：在 `TaskControlBlock` 中新增 `spawn` 方法，结合 `fork`（设置父子关系）和 `new`（从 ELF 创建新地址空间）的特点，创建子进程但不复制父进程地址空间。

3. 实现 `sys_set_priority` 系统调用：在 `TaskControlBlockInner` 中添加 `priority` 字段（初始值 16），实现设置进程优先级的功能，要求参数 `prio >= 2`。

4. 实现 stride 调度算法：在 `TaskControlBlockInner` 中添加 `stride` 字段（初始值 0）；修改 `TaskManager::fetch()` 方法，每次选择 stride 最小的进程执行，并更新 `stride += BIG_STRIDE / priority`。

# 二、简答题

### 1. stride 算法原理问题

**问题：** 使用 8bit 无符号整型存储 stride，p1.stride = 255, p2.stride = 250，在 p2 执行一个时间片后，理论上下一次应该 p1 执行。实际情况是轮到 p1 执行吗？为什么？

**答：** 不是。假设 pass = 10，p2 执行后 stride = 250 + 10 = 260，但 8bit 溢出后变成 260 % 256 = 4。此时 p1.stride = 255, p2.stride = 4。如果按普通数值比较，4 < 255，会选择 p2 继续执行，而不是理论上的 p1。这就是 stride 溢出导致的问题。

### 2. 证明 STRIDE_MAX – STRIDE_MIN <= BigStride / 2

**问题：** 在进程优先级全部 >= 2 的情况下，如果严格按照算法执行，为什么 STRIDE_MAX – STRIDE_MIN <= BigStride / 2？

**答：** 

由于 priority >= 2，所以每次调度后 pass = BigStride / priority <= BigStride / 2。

在时刻0，所有进程的 stride 都为 0。此时满足STRIDE_MAX – STRIDE_MIN <= BigStride / 2

假设时刻 k 时 满足 STRIDE_MAX – STRIDE_MIN <= BigStride / 2

考虑时刻 k + 1，STRIDE_MIN 被调度，STRIDE_MIN + pass <= STRIDE_MIN + BigStride / 2 

则 STRIDE_NEW_MAX = MAX(STRIDE_MAX, STRIDE_MIN + pass)

且 STRIDE_NEW_MIN > STRIDE_MIN

则 STRIDE_NEW_MAX - STRIDE_NEW_MIN < max(STRIDE_MAX, STRIDE_MIN + pass) - STRIDE_MIN <= BigStride / 2

根据数学归纳法得证

### 3. 已知以上结论，考虑溢出的情况下，可以为 Stride 设计特别的比较器，让 BinaryHeap<Stride> 的 pop 方法能返回真正最小的 Stride。补全下列代码中的 partial_cmp 函数，假设两个 Stride 永远不会相等。

```rust
use core::cmp::Ordering;

struct Stride(u64);

impl PartialOrd for Stride {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        // ...
    }
}

impl PartialEq for Stride {
    fn eq(&self, other: &Self) -> bool {
        false
    }
}
```

**答：**

```rust
use core::cmp::Ordering;

struct Stride(u64);

impl PartialOrd for Stride {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let diff = self.0.wrapping_sub(other.0);
        if diff < (1 << 63) {
            Some(Ordering::Greater)  // self > other
        } else {
            Some(Ordering::Less)     // self < other
        }
    }
}

impl PartialEq for Stride {
    fn eq(&self, other: &Self) -> bool {
        false
    }
}
```

# 三、荣誉准则

1. 在完成本次实验的过程（含此前学习的过程）中，我曾分别与 **以下各位** 就（与本次实验相关的）以下方面做过交流，还在代码中对应的位置以注释形式记录了具体的交流对象及内容：

   > 无

2. 此外，我也参考了 **以下资料** ，还在代码中对应的位置以注释形式记录了具体的参考来源及内容：

   > 无

3. 我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。 我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

4. 我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。 我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。 我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。 我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按“-100”分计。