# 一、实现功能

1. 修改 `easy-fs/src/layout.rs`：将 `DiskInode` 的直接块数量从 28 减至 27，新增 `nlink: u32` 字段记录硬链接计数，保持 DiskInode 总大小为 128 字节不变。在 `initialize` 中设置 `nlink` 初始值为 1。

2. 修改 `easy-fs/src/efs.rs`：为 `EasyFileSystem` 新增 `dealloc_inode` 方法，通过清零 inode bitmap 中对应位来回收 inode。

3. 修改 `easy-fs/src/vfs.rs`：为 `Inode` 新增 `inode_id` 字段及相关方法（`inode_id()`、`nlink()`、`is_dir()`）；实现 `link` 方法（在目录中追加 DirEntry 并增加目标 inode 的 nlink）和 `unlink` 方法（删除 DirEntry、减少 nlink，nlink 为 0 时回收数据块和 inode）。

4. 修改 `os/src/fs/mod.rs`：为 `File` trait 新增 `fstat()` 方法声明。

5. 修改 `os/src/fs/stdio.rs`：为 `Stdin` 和 `Stdout` 实现 `fstat`，返回默认 Stat 值。

6. 修改 `os/src/fs/inode.rs`：为 `OSInode` 实现 `fstat`，从 easy-fs Inode 获取真实的 inode 编号、类型和 nlink 信息。

7. 修改 `os/src/syscall/fs.rs`：实现 `sys_linkat`（翻译用户空间文件名后调用 `ROOT_INODE.link`）、`sys_unlinkat`（调用 `ROOT_INODE.unlink`）、`sys_fstat`（通过 fd 获取文件对象，调用 fstat 后将结果拷贝到用户空间）。

# 二、简答题

### 1. 在我们的 easy-fs 中，根 inode 的作用是什么？如果根 inode 的内容损坏了会怎样？

**根 inode 的作用：**

根 inode 是整个文件系统的入口点，它是一个类型为 Directory 的 inode。它的数据区域存储了所有文件和目录的目录项（DirEntry），每个目录项记录了文件名到 inode 编号的映射。所有文件操作（查找、创建、删除、链接）都通过根 inode 完成。

**如果根 inode 内容损坏：**

- 所有文件名将无法解析，因为文件名到 inode 的映射关系丢失，`find`、`create`、`link`、`unlink` 等操作全部失效。
- 文件系统的数据块和 inode 虽然还在磁盘上，但无法被找到和访问，相当于整个文件系统不可用。
- 系统启动时无法从文件系统加载初始进程（`ch6b_initproc`），内核将无法正常运行。

根 inode 是文件系统的关键元数据，一旦损坏会导致整个文件系统瘫痪。

# 三、荣誉准则

1. 在完成本次实验的过程（含此前学习的过程）中，我曾分别与 **以下各位** 就（与本次实验相关的）以下方面做过交流，还在代码中对应的位置以注释形式记录了具体的交流对象及内容：

   > 无

2. 此外，我也参考了 **以下资料** ，还在代码中对应的位置以注释形式记录了具体的参考来源及内容：

   > 无

3. 我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

4. 我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按"-100"分计。
