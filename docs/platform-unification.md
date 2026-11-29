# 平台统一：调研与迁移计划

> 状态：**待用户确认**（2026-11-29）。方向已在对话中选定，最终以合并本文档的 PR 为准。
> 对应决策见 `docs/decisions.md`「平台统一：共享 Rust 核心，界面各自原生」。

## 0. 结论

- **方向**：采用方案 A，**共享 Rust 核心**。业务逻辑（数据模型、SQLite、快速添加解析、排序、导入校验、同步合并规则）只在 `crates/deadline-core` 写一份。Windows 的 Tauri 后端直接依赖这个 crate，macOS 的 SwiftUI 通过 FFI（Swift 调用 Rust 编译出的 C 接口）使用它。
- **界面各自独立**：Windows 继续用 React + Tauri，macOS 保留 SwiftUI / AppKit 原生效果。窗口、动画、材质、悬浮展开这些视效**不要求**两边一致，也不共享代码。
- **行为基准**：两边已经不一致的地方，统一以 **Windows 0.6.2** 为准，macOS 向它对齐。
- **带入方式**：macOS 代码**按目录导入**主线，只拷 `crates/deadline-core/`、`macos-native/` 和 macOS 发版文档，不 merge `macos-native-swiftui-experiment` 分支。
- **版本号**：两平台**锁定同一版本号**，同时发版，共用一个 `vX.Y.Z` tag。已有的 `v0.6.2`（macOS）和 `windows-v0.6.2` 保持不动，从下一个版本开始统一。

## 1. 两条线的现状

| | Windows | macOS |
| --- | --- | --- |
| 所在分支 | `dev` / `main` | `origin/macos-native-swiftui-experiment`（tip `64df31d` = tag `v0.6.2`） |
| 界面 | React 18 + TS（`src/`），Tauri 2 多窗口 | SwiftUI / AppKit（`macos-native/DeadlinePanelNative/`） |
| 业务逻辑 | TS：`src/domain/`、`src/sync/`；Rust：`src-tauri/src/lib.rs`（SQLite、命令） | Rust：`crates/deadline-core/`（模型、SQLite、解析、排序，FFI 导出）；Swift：同步、命令解析、导入导出 |
| 云同步 | TS `src/sync/supabaseSync.ts`（supabase-js） | Swift `NativeCloudSyncController.swift`（URLSession 直接调 RPC） |
| 发布物 | NSIS 安装包 + Tauri updater（`updates/latest.json`） | DMG，手动下载，没有自动更新 |
| 分叉点 | — | 从 0.5.1 时期（merge-base `646f962`）切出，比 main 多 31 个提交 |

已验证：把 `crates/deadline-core` 单独取出来在 Windows 上 `cargo test`，可以编译，8 个测试全部通过。它是纯 Rust（rusqlite bundled、chrono、regex），没有平台相关代码，可以放进主线并在 `windows-latest` 上跑。

## 2. 已经不一致的地方

以下逐项对照了 `src/domain/*.ts`、`src/sync/supabaseSync.ts`、`src-tauri/src/lib.rs`（Windows）和 `crates/deadline-core/src/*.rs`、`macos-native/.../*.swift`（macOS，`64df31d`）。「基准」一列是统一后的行为，按决定以 Windows 0.6.2 为准。

### 2.1 数据模型：一致

两边 `DeadlineTask` 字段完全相同：`id, title, dueAt, priority(low|medium|high|urgent), status(active|completed|postponed), notes, source(manual|command|codex|seed), isCurrent, createdAt, updatedAt, completedAt?`。JSON 字段都用 camelCase，Supabase 行都用 snake_case。「当前任务」最多 2 个，两边都有这个限制（Windows 返回 `current_task_limit`，macOS 返回 `CurrentTaskLimitReached`）。

细小差别：Swift 侧的 `DeadlineModels.swift` 把 priority / status 存成字符串，没有用枚举，非法值要到 Rust 层才会被拒绝。

### 2.2 SQLite schema：主表一致，辅助数据不同

| 项目 | Windows | macOS | 基准 / 处理 |
| --- | --- | --- | --- |
| `tasks` 表、两个索引、`app_settings` 表 | 相同 | 相同 | 不用改 |
| PRAGMA（WAL、NORMAL、busy_timeout 5000、foreign_keys） | 相同 | 相同 | 不用改 |
| 补列 `is_current` 的迁移 | 有 | 有 | 不用改 |
| 删除重试队列 | `pending_deletes(namespace, task_id)` 表，namespace = `URL\|同步码哈希` | 没有表，存在 UserDefaults `sync_pending_deleted_ids`，**不分 namespace** | 用 Windows 的表，放进 core |
| 示例任务 | 首次启动写入示例任务（`seed_tasks_v1` / `v2` 标记） | 不写示例任务 | 待定（见 §6），默认保持各自现状 |
| 数据库备份 | 有 `backup_database_file`（含 WAL） | 无 | 备份逻辑放进 core，是否在 macOS 暴露入口由界面决定 |
| 同步配置存放位置 | SQLite `app_settings` | UserDefaults（首次启动从旧 Tauri 数据库 `deadline-panel.sqlite3` 迁移过来） | 统一存 SQLite `app_settings` |
| schema 版本号 | 无（靠 `CREATE IF NOT EXISTS` + 按列检测） | 无 | 迁移前给 core 加 `PRAGMA user_version`，以后的改表都走编号迁移 |

### 2.3 快速添加解析：差距最大

Windows 是 `src/domain/quickAddParser.ts`（252 行，规则见 `docs/quick-add-parsing.md`）。macOS 用的是 `crates/deadline-core/src/parser.rs`，基本还是 0.5.1 时期的简化规则。

| 行为 | Windows 0.6.2（基准） | macOS 0.6.2 |
| --- | --- | --- |
| **以什么时区解释输入** | 本机时区 | **UTC**：FFI `deadline_parse_quick_add_json` 调用 `parse_quick_add`，后者用 0 时区当作「现在」。东京用户早上 8 点输入「明天」，会算成 UTC 的明天；「10:30」会被当成 UTC 10:30，即 JST 19:30。这是现有 bug |
| 输出格式 | `toISOString()`，UTC `Z` 结尾 | `to_rfc3339()`，带偏移（当前恒为 `+00:00`） |
| 中文数字、`十月十二号`、`2026年10月12日`、`明年1月2日` | 支持 | 不支持（只认 `2026-10-12`、`2026/10/12`、`10/12`） |
| 英文月份 `Oct 12, 2026` | 支持 | 不支持 |
| 相对日期 `三天后`、`两个星期后`、`in three days`、`大后天` | 支持 | 只认 今天 / 明天 / 后天 |
| `下周五`、`下下周一`、`本周五`、`周末` | 按自然周（周一开始）计算 | 只认裸星期，取下一次；**当天的星期一律 +7 天** |
| 当天星期、时刻还没过 | 取今天 | 取下周 |
| `月底`、`下月底`、`15号` | 支持 | 不支持 |
| `下午三点`、`晚上八点半`、`三点一刻`、`3:30pm` | 支持 | 只认 `HH:MM` |
| `两小时后`、`30分钟后` | 支持 | 不支持 |
| 只写钟点不写日期 | 取下一次该时刻 | 报 `missing-date` |
| 不写年份且日期已过 | 取下一年 | 取今年（结果在过去） |
| 优先级 | 支持 `P0`–`P3`、`优先级：高`、`最高优先级`；多个标记取最高；嵌在词里（`重要性分析`）不算 | 按固定顺序取第一个匹配；**`重要性分析` 会被识别成 high 并删掉「重要」** |
| 备注 `，备注：…` / `notes:` / `メモ：` | 支持 | 不支持 |
| 歧义（两个不同日期 / 钟点、无效日期、夏令时不存在的时刻） | 拒绝并给出错误码 | 静默取第一个 |
| 时区标记（`UTC`、`JST`、`+09:00`） | 拒绝（`unsupported-timezone`） | 不识别 |
| 错误码 | `empty / too-long / missing-date / missing-title / invalid-date / invalid-time / ambiguous-date / ambiguous-time / unsupported-timezone` | `empty / missing-date / missing-title` |

`/add` 命令解析两边各有一份（`src/domain/commandParser.ts`、`NativeCommandParser.swift`），本次没有逐条对照，放进共享用例里一起覆盖。

### 2.4 排序

| | Windows（`src/domain/taskSorting.ts`） | macOS（`crates/deadline-core/src/sorting.rs`） |
| --- | --- | --- |
| 截止时间比较方式 | 解析成时间再比较 | **按字符串比较**。`...Z` 和 `...+09:00` 混在一起时顺序会错 |
| 优先级 | 高的在前 | 相同 |
| 状态 | 只有 `active` 排在前面，`postponed` 和 `completed` 视为同级 | `active < postponed < completed` |
| 创建时间 | 解析后比较 | 字符串比较 |

基准：按 Windows，比较时间一律先解析再比，状态只区分 active 和其他。实际使用中 completed 基本会先被过滤掉（`getActionableTasks`），所以状态这一项的差别很少能看到，但共享用例要把它固定下来。

另外，`AGENTS.md` 和 `docs/database.md` 写的排序规则以「未完成优先」开头，但两边的排序函数本身都没有这一步，是靠调用方先过滤 completed 实现的。迁移时把文档和实现对齐即可。

Windows Rust 侧 `query_tasks` 的 `ORDER BY due_at` 也是按字符串排的，但前端拿到数据后会再用 TS 排一次，所以界面显示是对的。迁移到 core 之后只保留一处排序。

### 2.5 JSON 导入

| | Windows（`src/domain/taskImport.ts`） | macOS |
| --- | --- | --- |
| 字段校验 | title 非空；priority / status / source 枚举；`dueAt / createdAt / updatedAt / completedAt` 必须是带时区的绝对时间；id、notes、isCurrent 类型 | Rust `deadline_import_tasks_json` 只做 serde 反序列化（会校验枚举和必填字段），**不校验时间戳格式** |
| 缺省值 | 可省略 id / status / source / createdAt 等，自动补 | 结构体字段全部必填 |
| 同 id 重复 | 保留 `updatedAt` 更新的那条 | 按顺序依次 upsert，最后一条覆盖 |
| 部分失败 | 只要有一条出错，整批拒绝，并列出每条的错误 | serde 失败时整批拒绝，只返回 `invalid-input` |

基准：Windows 的规则，移植到 core。

### 2.6 云同步

服务端协议**已经兼容**：两边都调用 `deadline_sync_pull / pull_deleted / upsert / delete` 四个 RPC，同步码哈希都是 `sha256(trim(同步码))` 的十六进制。main 上的 `supabase/schema.sql` 已经包含 tombstone（删除记录）表和 `updated_at` 较新才覆盖的规则，内容与 macOS 分支的 `supabase/migrations/20260730_sync_conflict_tombstones.sql` 等价。导入时**不要**带入 macOS 分支的 `supabase/` 目录（那边的 `schema.sql` 头部还是 0.4.0）。

客户端行为有差别：

| 行为 | Windows（基准） | macOS |
| --- | --- | --- |
| 删除重试队列 | SQLite，按 `URL\|哈希` 分 namespace | UserDefaults，不分 namespace。换同步码以后，旧码下没发出去的删除会发到新码下 |
| 重试删除失败时 | 抛错，本次同步中止 | 跳过继续；待删 id 仍会从合并结果里排除 |
| 时间戳解析失败 | 抛错，本次同步中止，避免用错误数据覆盖云端 | 当作最早时间（`distantPast`），继续合并 |
| 同步过程中改了配置 | `assertCurrent` 检测到就中止，不上传 | 不检测 |
| 合并规则 | 本地 `updatedAt` 严格更新时才覆盖远端，tombstone 过滤 | 相同 |
| 生成同步码 | `dp_sync_v1_` + 48 字节随机数的 base64url | `dp_sync_v1_` + 3 个 UUID 拼成的 96 位十六进制 |
| 同步时机 | 5 分钟一次、展开面板时（间隔不少于 60 秒）、写入后推送 | 相同；启动 10 秒后先同步一次 |
| 谁来执行 | 只有 `main` 窗口（`src/sync/owner.ts`） | 单进程，不涉及 |

两种同步码格式都合法，哈希方式相同，两边互相粘贴同步码可以正常用，不需要改。

## 3. 方案比较

### 方案 A：共享 Rust 核心，界面各自原生（**选定**）

- **做法**：`crates/deadline-core` 是唯一的业务实现。Tauri 后端以 path 依赖引用它，TS 只负责界面和调用 Tauri 命令；macOS 继续通过 FFI 调用。HTTP 请求（Supabase）先留在各平台，只把合并、tombstone、删除队列这些纯逻辑放进 core。
- **收益**：新功能的规则只写一次；Windows 后端本来就是 Rust、也用 rusqlite 0.31（与 core 版本一致，不会出现两份 `libsqlite3-sys` 冲突），接入成本低；macOS 已经在用 core，现成的 FFI 可以继续用；界面完全不受影响。
- **成本**：把 TS 快速添加解析移植到 Rust（最大的一块）；导入校验、排序、同步合并也要移植；Tauri 命令要重新整理；浏览器预览模式（`npm run dev`，没有 Tauri）拿不到 Rust 解析器，需要过渡方案（见 §4 第 5 步）。
- **风险**：
  - TS 解析器大量使用正则的前后断言（`(?<!…)`、`(?!…)`）和 `\p{L}`，Rust 的 `regex` crate **不支持断言**。需要改用 `fancy-regex` 或手写匹配，移植时必须靠共享用例逐条对照。
  - JS `Date` 的本地时间语义（夏令时空档、跨月进位）要用 chrono 的 `Local` 准确重现。
  - 迁移期间 Windows 的一部分逻辑在 TS、一部分在 Rust，要靠用例防止回归。
- **对发版的影响**：两平台版本号锁定后，一个 `vX.Y.Z` tag 下同时挂 Windows 安装包和 macOS DMG。`updates/latest.json` 仍然只有 `windows-x86_64` 条目（macOS 没有自动更新，Tauri updater 找不到本平台条目时不会提示更新）。Windows 的下载 URL 从 `windows-vX.Y.Z/` 改为 `vX.Y.Z/`：`scripts/make-latest-json.mjs` 的 `--release-tag` 默认值现在是 `windows-v${version}`，要改成 `v${version}`。

### 方案 B：macOS 回到 Tauri（不选）

- **收益**：一套代码，两个平台的功能天然一致。
- **成本 / 风险**：macOS 上的透明窗口、悬浮展开、菜单栏、材质要在 Tauri 里重新实现，之前 `macos-port-probe`（0.5.2）就是因为体验不够才另起了 SwiftUI 版；0.6.2 macOS 用户的原生体验会倒退。**不满足「macOS 保留 SwiftUI 原生效果」的要求。**
- **对发版的影响**：可以用 Tauri updater 给 macOS 做自动更新（`darwin-aarch64` 条目），这是它唯一明显的好处。

### 方案 C：两套并存，只用共享测试用例约束（不选）

- **收益**：不用动现有架构，马上可以开始。
- **成本**：每个功能写两遍（TS + Swift/Rust）；快速添加解析要在 macOS 再实现一遍；用例只能发现不一致，不能防止实现分叉。
- **对发版的影响**：和现在一样。
- 它的「共享用例」部分会被方案 A 吸收，作为迁移第一步。

## 4. 分步迁移计划

原则：每一步单独一个 `feat/*` 分支和一个 PR 合到 `dev`，合完 Windows CI 必须是绿的，Windows 用户可见的行为不变（除非这一步的目的就是修 bug）。macOS 在第 6 步之前一直用导入时的代码，不受影响。

Rust 侧按**拆分之后的模块结构**设计。另一个会话正在拆分 `src-tauri/src/lib.rs`，下面用「SQLite 模块」「任务命令模块」指代拆分后负责数据库读写和任务相关 Tauri 命令的文件（例如 `src-tauri/src/db.rs`、`src-tauri/src/commands/tasks.rs`），具体文件名以拆分结果为准。窗口、拖动、托盘、通知、材质、自启动这些平台模块不在迁移范围内。

### 第 1 步：共享行为用例（小，可独立落地）

- 新建 `fixtures/behavior/`，用 JSON 写用例：
  - `quick-add.json`：`{ input, now, timeZone, expected: { title, dueAt, priority, notes } | { error } }`。先把 `docs/quick-add-parsing.md` 里的每个例子和 `scripts/test-quick-add.mjs` 里已有的断言搬进来。
  - `sorting.json`、`import.json`、`sync-merge.json`：输入任务列表和期望输出。
- 新增一个 Node 测试脚本，用现有 TS 实现跑这批用例，挂进 `npm test`。
- **只加测试和用例，不改任何应用代码**，不依赖 macOS 代码是否已导入，CI 照常跑在 windows-latest。
- 产出：Windows 0.6.2 行为的「标准答案」。之后 Rust 移植和 macOS 对齐都以它为准。

### 第 2 步：按目录导入 macOS 代码

见 §5。导入后 core 只多一条 `cargo test`，Windows 构建不依赖它。

### 第 3 步：core 去掉 macOS 专属定位，补齐基础设施

- `crates/deadline-core/Cargo.toml` 的 description 改成平台中立；拆成两个 crate：`deadline-core`（rlib，纯逻辑）和 `deadline-core-ffi`（staticlib / cdylib，只放 `ffi.rs`）。这样 Tauri 引用 core 时不会顺带编译 macOS 用的动态库。macOS 构建脚本改为链接 `deadline-core-ffi`。
- 加 `PRAGMA user_version` 和编号迁移；把 `pending_deletes` 表、数据库备份移进 core。
- 在 core 里加一个测试，读取 `fixtures/behavior/*.json`。这一步先只让排序和导入用例通过（见第 4 步），解析用例标记为暂时跳过。

### 第 4 步：在 core 里移植排序、导入校验、同步合并

- 排序：改成解析时间后比较，状态规则按 Windows。
- 导入校验：移植 `taskImport.ts`（含时间戳校验 `timestamp.ts`）。
- 同步纯逻辑：`merge(local, remote, deleted_ids)`、删除队列（按 namespace）、时间戳异常时报错。HTTP 不动。
- 共享用例中排序、导入、合并三类在 TS 和 Rust 两边都通过。此时 Windows 还没切换过去，行为不变。

### 第 5 步：移植快速添加解析，Windows 切到 core

- 在 core 里按 `quickAddParser.ts` 重写解析器（`fancy-regex` 或手写），解析时用本机时区（`chrono::Local`），由调用方传入「现在」，方便测试。
- `quick-add.json` 全部用例在 Rust 下通过后，Tauri 侧：
  - `src-tauri/Cargo.toml` 加 `deadline-core = { path = "../crates/deadline-core" }`。
  - SQLite 模块改用 core 的仓储（repository）实现，删掉重复的建表、增删改代码；广播 `deadline-state-changed`、窗口相关的部分保留在 src-tauri。
  - 任务命令模块新增 `parse_quick_add`、`import_tasks` 等命令，内部直接调 core。
  - 前端 `deadlineStore` 改为调用这些命令；`src/domain/quickAddParser.ts`、`taskImport.ts`、`taskSorting.ts` 在 Tauri 环境下不再使用。
- 浏览器预览模式（没有 Tauri）的过渡方案：先保留 TS 解析器，只给浏览器预览用，共享用例继续约束它；以后再考虑把 core 编译成 wasm，然后删掉 TS 版。
- 这一步拆成两个 PR：先加 Rust 解析器和用例，再切换 Windows 调用。

### 第 6 步：macOS 对齐

- Swift 改为调用 core 的新接口：解析器（顺带修掉 §2.3 的 UTC bug）、导入校验、同步合并；删除 `CloudSyncReconciler`。
- 删除队列和同步配置从 UserDefaults 迁移到 SQLite（启动时一次性迁移，迁完清掉旧键）。
- 补齐 Windows 0.6.2 有、macOS 还没有的功能（以 Windows 0.6.2 release notes 为清单），界面部分用 SwiftUI 自己实现。

### 第 7 步：首次同版本发布

- 两平台同时发 `vX.Y.Z`（建议 `v0.7.0`，因为 `v0.6.2` 已经被 macOS 用掉）。
- `scripts/make-latest-json.mjs` 的默认 tag 改为 `v${version}`。
- 新增 `scripts/bump-version.mjs`，一次改齐版本号：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src/version.ts`、`crates/deadline-core*/Cargo.toml`、`macos-native/DeadlinePanelNative/Info.plist`、`macos-native/scripts/package-macos-release.sh` 的默认 `VERSION`。
- 发版检查清单合并成一份，同时覆盖两个平台。

## 5. macOS 代码怎么带进主线

### 5.1 为什么不 merge

`macos-native-swiftui-experiment` 从 0.5.1 切出，除了新增目录，还改了 Windows 共用的文件：

- `updates/latest.json`：内容停在 **0.4.3**。合并时如果选错，Windows 自动更新会退回 0.4.3 的清单。
- `src-tauri/src/lib.rs`（+643 行）、`src-tauri/Cargo.toml`、`tauri.conf.json`、`Info.plist`：来自更早的 Tauri 版 macOS 移植，主线不需要。另一个会话正在拆分 `lib.rs`，冲突会更多。
- `src/App.tsx`、`src/styles.css`、`src/runtime/tauri.ts`、`package.json`、`src/version.ts`：0.5.x 时期的改动，已经被主线后来的版本取代。
- `supabase/schema.sql`：比主线旧。

所以采用**按目录导入**：分支历史仍保存在 tag `v0.6.2` 和远程分支上，随时可以查。

### 5.2 导入什么、放在哪

| 来源（`64df31d`） | 放到主线 | 说明 |
| --- | --- | --- |
| `crates/deadline-core/` | `crates/deadline-core/`（路径不变） | 含 `Cargo.lock` |
| `macos-native/` | `macos-native/`（路径不变） | `RustCoreBridge/deadline_core.h`、`scripts/*.sh` 里的相对路径不用改 |
| `docs/release-v0.6.2-macos-checklist.md`、`docs/release-v0.6.2-macos-draft.md` | `docs/` | 留作 macOS 发版记录 |
| `.gitignore` 中 macOS 相关的条目 | 手动加进现有 `.gitignore` | 只加 `macos-native/.build/`、`macos-native/**/.build/`、`macos-native/**/.swiftpm/`（`target/`、`.DS_Store` 主线已有）。**不要整份覆盖**：macOS 分支的 `.gitignore` 缺少主线的密钥规则（`.env`、`*.key`、`*.pem` 等） |
| 其他文件 | **不导入** | `src/`、`src-tauri/`、`updates/`、`supabase/`、`package*.json`、`vite.config.ts`、旧版 `docs/*` |

操作方式（第 2 步执行时用，本阶段不执行）：

```bash
git switch dev
git pull --ff-only
git switch -c feat/import-macos-native
git checkout 64df31d -- crates/deadline-core macos-native docs/release-v0.6.2-macos-checklist.md docs/release-v0.6.2-macos-draft.md
```

提交信息示例：`feat: 从 macos-native-swiftui-experiment(64df31d / v0.6.2) 导入 macOS 原生代码和 deadline-core`。

### 5.3 不破坏 Windows CI

- 根目录**暂时不建 Cargo workspace**。core 继续用自己的 `Cargo.lock`，与 `src-tauri` 互不影响；到第 5 步 Tauri 依赖 core 时，再决定要不要合成一个 workspace。
- `.github/workflows/ci.yml` 只加一步，并把缓存目录加上 core：

  ```yaml
  - uses: Swatinem/rust-cache@v2
    with:
      workspaces: |
        src-tauri
        crates/deadline-core
  # ……现有步骤……
  - run: cargo test --manifest-path crates/deadline-core/Cargo.toml
  ```

  已在本机 Windows 上验证这条命令通过。
- `macos-native/` 是 Swift Package，Windows CI 不碰它。可以另加一个 `macos-latest` job 跑 `swift build` 和 `macos-native/scripts/smoke-rust-bridge.sh`；仓库是公开的，GitHub Actions 的 macOS runner 不收费。这个 job 可以设为非必需检查，避免 macOS runner 排队拖慢 Windows 的合并。
- `tsc`、`vite build` 只扫描 `src/`，不会被新目录影响；`npm test` 不会进入 `macos-native/`。

### 5.4 远程分支怎么处理

- `macos-native-swiftui-experiment`：导入完成后**不再在上面开发**，保留作历史。要不要删由用户决定（删除前先问）。
- `macos-port-probe`：保留作历史，不在本次范围内。
- 以后 macOS 的开发和 Windows 一样走 `dev` / `feat/*`。

## 6. 还需要用户确认的点

1. 本文档整体方向（PR 审阅时确认）。
2. 示例任务：macOS 首次启动要不要也写入示例任务（Windows 现在会写）。默认保持现状：Windows 写，macOS 不写。
3. macOS 自动更新：目前选的是两平台版本号锁定，但 macOS 仍然只能手动下载 DMG。以后要不要接 Sparkle（原生 Swift 应用不能用 Tauri updater），另行决定。
4. 浏览器预览模式里的 TS 解析器：第 5 步之后是保留（继续由共享用例约束），还是改成 wasm 后删除。
5. `macos-native-swiftui-experiment` 远程分支导入后是否删除。
