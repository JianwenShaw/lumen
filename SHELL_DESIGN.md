# Lumen Shell - Unix 命令集成方案

## 1. 方案背景

### 1.1 设计目标

- **默认体验**：开箱即用的 Unix 命令环境，无需额外配置
- **零依赖**：不依赖 WSL、Cygwin、Git Bash 等外部工具
- **高性能**：命令执行速度接近原生，启动时间 <10ms
- **可切换**：支持切换到 PowerShell/CMD，满足不同用户需求

### 1.2 为什么需要内置 Shell？

传统终端的问题：

- ❌ PowerShell 默认不支持 `ls`、`grep` 等 Unix 命令
- ❌ WSL 需要额外安装，且有性能开销
- ❌ Git Bash 生态分散，更新困难

Lumen 的解决方案：

- ✅ 内置轻量级 Unix Shell
- ✅ 基于 uutils/coreutils（Rust 实现的 GNU 工具）
- ✅ 与终端深度集成，原生性能

---

## 2. 技术选型

### 2.1 uutils/coreutils

**项目信息**：

- **仓库**: https://github.com/uutils/coreutils
- **Star**: 17k+
- **语言**: Rust
- **许可**: MIT
- **状态**: 活跃维护

**覆盖工具**：

```
文件操作: ls, cat, cp, mv, rm, mkdir, touch, chmod, chown
文本处理: grep, sed, awk, cut, sort, uniq, wc, head, tail
系统工具: echo, pwd, env, true, false, yes, whoami
压缩工具: gzip, gunzip, bzip2, xz
...共 100+ 工具
```

**性能对比**（vs GNU coreutils）：

```
ls:    95-105% 性能
cat:   110-120% 性能  ⚡
grep:  90-100% 性能
sort:  105-115% 性能  ⚡
```

**兼容性**：

- ✅ 80% 工具完全兼容 GNU
- ⚠️ 20% 工具部分兼容（边缘特性）
- ✅ Windows 原生支持良好

---

## 3. 架构设计

### 3.1 整体架构

```
┌─────────────────────────────────────────────────────┐
│                   Lumen Terminal                    │
├─────────────────────────────────────────────────────┤
│  UI Layer                                           │
│  └─ Terminal Input/Output                           │
├─────────────────────────────────────────────────────┤
│  Shell Layer (NEW!)                                 │
│  ├─ Shell Trait (抽象接口)                          │
│  ├─ LumenShell (默认) ← uutils 集成                │
│  ├─ PowerShellBackend (可选)                        │
│  └─ CustomShellBackend (扩展)                       │
├─────────────────────────────────────────────────────┤
│  Command Execution Layer                            │
│  ├─ Builtin Commands (cd, exit, export)            │
│  ├─ Embedded Commands (ls, cat, grep) ← uutils     │
│  ├─ External Commands (*.exe)                       │
│  └─ Pipeline & Redirection                          │
├─────────────────────────────────────────────────────┤
│  System Layer                                       │
│  └─ Process Management                              │
└─────────────────────────────────────────────────────┘
```

### 3.2 模块结构

```
src/
└── shell/                  # Shell 层
    ├── mod.rs             # Shell trait 定义
    │
    ├── lumen_shell.rs     # Lumen Shell 实现
    │   ├─ 命令解析
    │   ├─ 环境变量管理
    │   └─ 工作目录管理
    │
    ├── backends/          # Shell 后端
    │   ├── mod.rs
    │   ├── powershell.rs  # PowerShell 后端
    │   └── custom.rs      # 自定义后端
    │
    ├── parser.rs          # 命令解析器
    │   ├─ 词法分析
    │   ├─ 语法分析
    │   └─ 引号处理
    │
    ├── executor.rs        # 命令执行器
    │   ├─ 进程启动
    │   ├─ 输出捕获
    │   └─ 退出码处理
    │
    ├── builtin/           # 内置命令
    │   ├── mod.rs
    │   ├── cd.rs          # 目录切换
    │   ├── export.rs      # 环境变量
    │   ├── exit.rs        # 退出 shell
    │   ├── history.rs     # 历史记录
    │   └── alias.rs       # 别名管理
    │
    ├── embedded/          # 嵌入式 uutils 命令
    │   ├── mod.rs
    │   ├── ls.rs          # uu_ls 封装
    │   ├── cat.rs         # uu_cat 封装
    │   ├── grep.rs        # uu_grep 封装
    │   └── ...
    │
    └── pipeline.rs        # 管道和重定向
        ├─ 管道构建
        ├─ 文件重定向
        └─ 流式处理
```

---

## 4. 核心接口设计

### 4.1 Shell Trait

```rust
/// Shell 抽象接口
///
/// 所有 shell 后端必须实现此接口
pub trait Shell: Send {
    /// 初始化 shell 环境
    fn init(&mut self) -> Result<()>;

    /// 执行命令行
    ///
    /// 支持：
    /// - 单命令: `ls -la`
    /// - 管道: `cat file.txt | grep pattern`
    /// - 重定向: `echo hello > output.txt`
    fn execute(&mut self, input: &str) -> Result<CommandOutput>;

    /// 获取当前提示符
    fn prompt(&self) -> String;

    /// 获取当前工作目录
    fn current_dir(&self) -> &Path;

    /// 修改工作目录
    fn change_dir(&mut self, path: &Path) -> Result<()>;

    /// 获取环境变量
    fn get_env(&self, key: &str) -> Option<&str>;

    /// 设置环境变量
    fn set_env(&mut self, key: String, value: String);

    /// 自动补全
    fn autocomplete(&self, input: &str, cursor: usize) -> Vec<String>;

    /// 命令历史
    fn history(&self) -> &[String];
}

/// 命令输出
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}
```

### 4.2 命令分类

```rust
/// 命令类型
pub enum CommandType {
    /// Shell 内置命令 (cd, exit, export)
    Builtin(BuiltinCommand),

    /// 嵌入式命令 (ls, cat, grep) - 编译到二进制
    Embedded(EmbeddedCommand),

    /// 外部可执行文件 (*.exe)
    External(PathBuf),

    /// 管道命令
    Pipeline(Vec<Command>),
}

/// 内置命令枚举
pub enum BuiltinCommand {
    Cd,
    Pwd,
    Exit,
    Export,
    Alias,
    History,
    Source,
}

/// 嵌入式命令枚举
pub enum EmbeddedCommand {
    Ls,
    Cat,
    Grep,
    Echo,
    Rm,
    Cp,
    Mv,
    Mkdir,
    Touch,
    Chmod,
    Head,
    Tail,
    Wc,
    Find,
    // ... 更多
}
```

---

## 5. 实现策略

### 5.1 命令内置策略

**分层策略**：

```
第一层 - Shell 内置 (必须在 shell 进程内执行):
  cd, pwd, exit, export, alias, history, source

第二层 - 核心工具 (编译到二进制，高频使用):
  ls, cat, grep, echo, rm, cp, mv, mkdir, touch
  约 10-15 个，增加 ~8-12MB

第三层 - 扩展工具 (可选外部二进制):
  sed, awk, tar, gzip, curl, wget, ...
  用户可下载 uutils 完整包到 bin/ 目录
```

**依赖配置**：

```toml
[dependencies]
# 核心工具（编译时嵌入）
uu_ls = "0.0.27"
uu_cat = "0.0.27"
uu_grep = "0.0.27"
uu_echo = "0.0.27"
uu_rm = "0.0.27"
uu_cp = "0.0.27"
uu_mv = "0.0.27"
uu_mkdir = "0.0.27"
uu_touch = "0.0.27"
uu_chmod = "0.0.27"
uu_head = "0.0.27"
uu_tail = "0.0.27"
uu_wc = "0.0.27"
uu_pwd = "0.0.27"
uu_env = "0.0.27"

# 可选：完整工具集
# uutils = { version = "0.0.27", features = ["full"], optional = true }
```

### 5.2 LumenShell 实现

```rust
/// Lumen 默认 Shell
pub struct LumenShell {
    /// 当前工作目录
    cwd: PathBuf,

    /// 环境变量
    env: HashMap<String, String>,

    /// 命令历史
    history: Vec<String>,

    /// 别名映射
    aliases: HashMap<String, String>,

    /// 内置命令注册表
    builtins: HashMap<String, Box<dyn BuiltinHandler>>,

    /// 嵌入式命令注册表
    embedded: HashMap<String, Box<dyn EmbeddedHandler>>,
}

impl LumenShell {
    pub fn new() -> Result<Self> {
        let mut shell = Self {
            cwd: std::env::current_dir()?,
            env: std::env::vars().collect(),
            history: Vec::new(),
            aliases: HashMap::new(),
            builtins: HashMap::new(),
            embedded: HashMap::new(),
        };

        // 注册内置命令
        shell.register_builtin("cd", Box::new(CdHandler));
        shell.register_builtin("exit", Box::new(ExitHandler));
        shell.register_builtin("export", Box::new(ExportHandler));

        // 注册嵌入式命令
        shell.register_embedded("ls", Box::new(LsHandler));
        shell.register_embedded("cat", Box::new(CatHandler));
        shell.register_embedded("grep", Box::new(GrepHandler));

        Ok(shell)
    }
}

impl Shell for LumenShell {
    fn execute(&mut self, input: &str) -> Result<CommandOutput> {
        // 1. 解析命令
        let command = parse_command(input)?;

        // 2. 展开别名
        let command = self.expand_aliases(command);

        // 3. 分类执行
        match classify_command(&command, &self.builtins, &self.embedded)? {
            CommandType::Builtin(builtin) => {
                self.execute_builtin(builtin, &command.args)
            }

            CommandType::Embedded(embedded) => {
                self.execute_embedded(embedded, &command.args)
            }

            CommandType::External(path) => {
                self.execute_external(&path, &command.args)
            }

            CommandType::Pipeline(commands) => {
                self.execute_pipeline(&commands)
            }
        }
    }

    fn prompt(&self) -> String {
        format!("{}> ", self.cwd.display())
    }

    fn current_dir(&self) -> &Path {
        &self.cwd
    }
}
```

### 5.3 命令执行示例

#### cd (内置命令)

```rust
pub struct CdHandler;

impl BuiltinHandler for CdHandler {
    fn execute(&self, args: &[String], shell: &mut LumenShell) -> Result<CommandOutput> {
        let target = match args.first() {
            Some(path) => PathBuf::from(path),
            None => {
                // 无参数，切换到 HOME
                let home = shell.get_env("HOME")
                    .or_else(|| shell.get_env("USERPROFILE"))
                    .ok_or_else(|| anyhow!("HOME not set"))?;
                PathBuf::from(home)
            }
        };

        // 展开 ~ 符号
        let target = if target.starts_with("~") {
            let home = shell.get_env("HOME").unwrap();
            PathBuf::from(home).join(target.strip_prefix("~").unwrap())
        } else {
            target
        };

        // 切换目录
        std::env::set_current_dir(&target)?;
        shell.cwd = std::env::current_dir()?;

        Ok(CommandOutput {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: 0,
        })
    }
}
```

#### ls (嵌入式命令)

```rust
pub struct LsHandler;

impl EmbeddedHandler for LsHandler {
    fn execute(&self, args: &[String]) -> Result<CommandOutput> {
        // 捕获 stdout/stderr
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        // 调用 uu_ls
        let exit_code = {
            use std::io::Write;

            // 重定向输出
            let _stdout_guard = redirect_stdout(&mut stdout);
            let _stderr_guard = redirect_stderr(&mut stderr);

            // 执行命令
            uu_ls::uumain(args.iter().map(|s| s.as_str()).collect())
        };

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&stdout).to_string(),
            stderr: String::from_utf8_lossy(&stderr).to_string(),
            exit_code,
        })
    }
}
```

#### grep (外部命令示例)

```rust
fn execute_external(&self, path: &Path, args: &[String]) -> Result<CommandOutput> {
    let output = std::process::Command::new(path)
        .args(args)
        .current_dir(&self.cwd)
        .envs(&self.env)
        .output()?;

    Ok(CommandOutput {
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        exit_code: output.status.code().unwrap_or(-1),
    })
}
```

### 5.4 管道实现

```rust
/// 管道执行器
pub struct Pipeline {
    commands: Vec<Command>,
}

impl Pipeline {
    pub fn execute(&self, shell: &LumenShell) -> Result<CommandOutput> {
        if self.commands.is_empty() {
            bail!("Empty pipeline");
        }

        if self.commands.len() == 1 {
            return shell.execute_single(&self.commands[0]);
        }

        // 多命令管道
        let mut processes = Vec::new();
        let mut prev_stdout: Option<ChildStdout> = None;

        for (i, cmd) in self.commands.iter().enumerate() {
            let mut command = self.build_process(cmd, shell)?;

            // 设置 stdin
            if let Some(stdout) = prev_stdout.take() {
                command.stdin(Stdio::from(stdout));
            } else {
                command.stdin(Stdio::inherit());
            }

            // 设置 stdout
            if i < self.commands.len() - 1 {
                // 中间命令：stdout -> 管道
                command.stdout(Stdio::piped());
            } else {
                // 最后命令：stdout -> 捕获
                command.stdout(Stdio::piped());
            }

            let mut child = command.spawn()?;

            if i < self.commands.len() - 1 {
                prev_stdout = child.stdout.take();
            }

            processes.push(child);
        }

        // 等待最后一个进程
        let output = processes.pop().unwrap().wait_with_output()?;

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            exit_code: output.status.code().unwrap_or(-1),
        })
    }
}

// 使用示例：
// cat file.txt | grep pattern | wc -l
```

---

## 6. 配置系统

### 6.1 配置文件

```toml
# config/shell.toml

[shell]
# 默认 shell: "lumen" | "powershell" | "cmd" | "custom"
default = "lumen"

# 自定义 shell 路径（当 default = "custom" 时使用）
custom_path = "C:\\msys64\\usr\\bin\\bash.exe"
custom_args = ["--login"]

[shell.lumen]
# 提示符格式
# 支持变量: $USER, $HOST, $PWD, $HOME
prompt = "\u001b[32m$USER\u001b[0m:\u001b[34m$PWD\u001b[0m> "

# 启动脚本
init_script = "~/.lumenrc"

# 命令历史
history_file = "~/.lumen_history"
history_size = 1000

# 别名
[shell.lumen.aliases]
ll = "ls -lah"
la = "ls -A"
".." = "cd .."
"..." = "cd ../.."

# 环境变量（附加）
[shell.lumen.env]
EDITOR = "code"
PAGER = "less"

# 内置命令开关
[shell.lumen.builtin]
cd = true
pwd = true
exit = true
export = true
alias = true
history = true

# 嵌入式命令开关（编译时决定）
[shell.lumen.embedded]
ls = true
cat = true
grep = true
echo = true
rm = true
cp = true
mv = true
mkdir = true
touch = true

[shell.powershell]
executable = "powershell.exe"
args = ["-NoLogo", "-NoExit"]
profile = "~/.config/lumen/powershell_profile.ps1"
```

### 6.2 启动脚本

```bash
# ~/.lumenrc
# Lumen Shell 启动脚本

# 环境变量
export EDITOR=code
export LANG=en_US.UTF-8

# 别名
alias gs='git status'
alias gp='git pull'
alias gc='git commit'

# 自定义提示符
PS1='\[\033[01;32m\]\u@\h\[\033[00m\]:\[\033[01;34m\]\w\[\033[00m\]\$ '

# 启动消息
echo "Welcome to Lumen Shell!"
```

---

## 7. 开发路线图

### Phase 1: 基础框架（1 周）

**目标**：建立 Shell 层架构，验证可行性

**任务**：

- [x] 定义 `Shell` trait
- [ ] 实现 `LumenShell` 基础结构
- [ ] 实现命令解析器（单命令）
- [ ] 集成 3 个 uutils 命令（ls, cat, echo）
- [ ] 实现 2 个内置命令（cd, exit）
- [ ] 测试：执行 `ls`, `cat file.txt`, `cd /tmp`

**验收标准**：

```
> ls
[文件列表]
> cat README.md
[文件内容]
> cd ..
> pwd
D:\dev
> exit
```

---

### Phase 2: 核心功能（1 周）

**目标**：完善命令执行，支持基本 Unix 操作

**任务**：

- [ ] 扩展嵌入式命令至 10 个
- [ ] 实现环境变量管理（export, $VAR）
- [ ] 实现外部命令执行（\*.exe）
- [ ] 实现命令历史
- [ ] 实现基础配置加载

**验收标准**：

```
> export NAME=lumen
> echo $NAME
lumen
> grep pattern file.txt
[匹配结果]
> notepad.exe
[启动记事本]
```

---

### Phase 3: 高级特性（1 周）

**目标**：支持管道、重定向等高级特性

**任务**：

- [ ] 实现管道（|）
- [ ] 实现重定向（>, <, >>）
- [ ] 实现别名系统
- [ ] 实现 Tab 补全
- [ ] 启动脚本支持

**验收标准**：

```
> cat file.txt | grep pattern | wc -l
42
> echo "hello" > output.txt
> cat output.txt
hello
> ll   # 别名展开为 ls -lah
```

---

### Phase 4: Shell 切换（3 天）

**目标**：支持切换到 PowerShell

**任务**：

- [ ] 实现 `PowerShellBackend`
- [ ] 实现配置切换机制
- [ ] 添加 UI 切换选项
- [ ] 测试两种 shell 切换

**验收标准**：

```
配置文件：default = "powershell"
启动终端 -> PowerShell 环境

配置文件：default = "lumen"
启动终端 -> Lumen Shell 环境
```

---

### Phase 5: 优化与完善（持续）

**任务**：

- [ ] 性能优化（命令执行延迟 <5ms）
- [ ] 错误处理完善
- [ ] 文档和示例
- [ ] 单元测试覆盖率 >70%
- [ ] Windows 特性集成（路径转换等）

---

## 8. 性能目标

### 8.1 启动性能

| 指标           | 目标      | 对比                   |
| -------------- | --------- | ---------------------- |
| Shell 初始化   | <10ms     | PowerShell: ~500ms     |
| 配置加载       | <5ms      | -                      |
| 环境变量处理   | <2ms      | -                      |
| **总启动时间** | **<20ms** | **PowerShell: ~500ms** |

### 8.2 命令执行性能

| 命令             | 目标         | 对比         |
| ---------------- | ------------ | ------------ |
| 内置命令（cd）   | <1ms         | -            |
| 嵌入式命令（ls） | <5ms         | GNU ls: ~8ms |
| 外部命令         | 进程启动开销 | -            |
| 管道（3 命令）   | <20ms        | Bash: ~25ms  |

### 8.3 内存占用

| 场景                | 目标      |
| ------------------- | --------- |
| Shell 基础占用      | <5MB      |
| 命令历史（1000 条） | <1MB      |
| 环境变量            | <0.5MB    |
| **总计**            | **<10MB** |

---

## 9. 风险与挑战

### 9.1 技术风险

| 风险              | 概率 | 影响 | 缓解措施                          |
| ----------------- | ---- | ---- | --------------------------------- |
| uutils 兼容性问题 | 中   | 中   | 保留外部命令机制，回退到 GNU 工具 |
| 管道实现复杂      | 中   | 高   | 参考 nushell、alacritty 实现      |
| 性能不达标        | 低   | 中   | 逐步优化，先保证功能              |
| Windows 路径兼容  | 高   | 低   | 统一路径处理层                    |

### 9.2 用户体验风险

| 风险                | 缓解措施                     |
| ------------------- | ---------------------------- |
| 用户习惯 PowerShell | 提供切换选项，默认可配置     |
| Unix 命令学习曲线   | 提供内置帮助和示例           |
| 兼容性问题          | 清晰的错误提示，建议替代方案 |

---

## 10. 参考资源

### 10.1 相关项目

- **uutils/coreutils**: https://github.com/uutils/coreutils
- **nushell**: https://github.com/nushell/nushell (现代化 shell)
- **alacritty**: https://github.com/alacritty/alacritty (终端实现参考)
- **starship**: https://github.com/starship/starship (提示符参考)

### 10.2 技术文档

- [POSIX Shell 规范](https://pubs.opengroup.org/onlinepubs/9699919799/utilities/V3_chap02.html)
- [Bash 参考手册](https://www.gnu.org/software/bash/manual/)
- [Windows 控制台 API](https://docs.microsoft.com/en-us/windows/console/)

---

## 11. 总结

### 11.1 核心优势

1. **开箱即用**：默认提供完整 Unix 命令环境
2. **高性能**：Rust 实现，启动和执行速度快
3. **轻量级**：无需外部依赖（WSL/Cygwin）
4. **灵活性**：支持切换到 PowerShell 或自定义 shell
5. **集成度高**：与终端深度集成，原生体验

### 11.2 技术亮点

- Shell 抽象设计，后端可插拔
- 分层命令执行策略（内置/嵌入/外部）
- 管道和重定向完整支持
- 配置驱动，用户可定制

### 11.3 下一步行动

1. 先实现 Phase 1 验证可行性
2. 根据反馈调整架构
3. 逐步扩展功能
4. 持续优化性能

---

**文档版本**: v1.0  
**最后更新**: 2026-01-10  
**维护者**: Lumen Team
