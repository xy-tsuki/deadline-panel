# 跨平台开发规则

本文规定 Windows 和 macOS 两个平台在同一个仓库里怎么共存：改一个平台不能破坏另一个平台的构建、发布文件和自动更新。

> 2026-11-29 更新：旧版本里的分支规则（`macos-port-probe` 作为 macOS 迁移分支、`windows/*` / `macos/*` 短分支）和 Tauri 版 macOS 配置拆分已经作废。平台统一的方向和迁移步骤见 `docs/platform-unification.md`（待用户确认）。

## 目标

- Windows 和 macOS 可以并行开发。
- 平台相关的改动不能破坏另一个平台。
- 线上更新清单永远不能把 Windows 安装包推给 macOS，反过来也一样。
- 开发构建不能误发布或误读取线上更新。
- `main` 始终保持可发布、稳定。

## 平台架构（统一后）

| 层 | Windows | macOS |
| --- | --- | --- |
| 界面和窗口 | React + Tauri 2（`src/`、`src-tauri/`） | SwiftUI / AppKit（`macos-native/`） |
| 业务逻辑 | 共享 Rust 核心 `crates/deadline-core`（迁移中，目前 Windows 仍有一部分在 `src/domain/`） | 同一个 `crates/deadline-core`，通过 FFI 调用 |

- 界面和窗口视效两边各自实现，不要求一致，也不共享代码。
- 任务模型、SQLite、快速添加解析、排序、导入校验、同步合并规则只写在 core 里，两个平台行为一致；有分歧时以 Windows 0.6.2 为准。
- macOS 代码目前仍在远程分支 `macos-native-swiftui-experiment`，还没导入主线；导入方式见 `docs/platform-unification.md` §5。

## 分支规则

- 两个平台都按全局约定走：`main` 是发布分支，只通过 `dev` → `main` 的 PR 更新；日常开发在 `dev` 上开 `feat/*`，方向不确定的大实验开 `spike/*`。
- 不再按平台开长期分支或 `windows/*`、`macos/*` 前缀的分支。一个改动只涉及一个平台时，在分支名或 PR 标题里写清楚即可，例如 `feat/macos-menu-bar-icon`。
- 历史分支：
  - `macos-port-probe`：更早的 Tauri 版 macOS 移植（0.5.2），只保留作历史，不在上面开发。
  - `macos-native-swiftui-experiment`：macOS 0.6.2 原生版（tag `v0.6.2`）。导入主线后不再在上面开发；是否删除由用户决定。
- 不 force push 共享分支。删分支、删 tag 前先问用户。

## 代码隔离

- `src-tauri/` 里平台相关的 Rust 代码必须放在 `#[cfg(windows)]` / `#[cfg(target_os = "macos")]` 后面。
- 共享 core（`crates/deadline-core`）里**不能**有平台相关代码，也不能依赖 Tauri 或 Swift。需要平台能力时（例如时区、文件路径），由调用方作为参数传入。
- `macos-native/` 是独立的 Swift Package，Windows 构建和 CI 不读取它；`src/`、`src-tauri/` 也不能引用 `macos-native/` 里的任何东西。
- 修改 core 时，两个平台的调用方都要能编译：Windows 跑 `cargo test`，macOS 跑 `swift build` 和桥接冒烟测试（`macos-native/scripts/smoke-rust-bridge.sh`）。
- 不要为了实现某个平台的功能，去替换另一个平台已经能正常工作的原生行为。

## CI

- `.github/workflows/ci.yml` 跑在 `windows-latest`，检查 `tsc`、`npm test`、`vite build`、`src-tauri` 的 `cargo check` / `cargo test`。
- core 导入后加一步 `cargo test --manifest-path crates/deadline-core/Cargo.toml`（core 是纯 Rust，已验证能在 Windows 上通过）。
- macOS 可以另加一个 `macos-latest` job；设为非必需检查，不阻塞 Windows 的合并。

## 版本号和 tag

- 两平台**锁定同一版本号**，同时发版，共用一个 tag `vX.Y.Z`，同一个 GitHub Release 下同时挂两个平台的文件。
- 已有的 `v0.6.2`（macOS）和 `windows-v0.6.2`（Windows）保持不动，从下一个版本开始统一。
- 版本号要在所有地方一起改（`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src/version.ts`、`crates/deadline-core/Cargo.toml`、`macos-native/DeadlinePanelNative/Info.plist`、`macos-native/scripts/package-macos-release.sh`），计划用一个脚本统一修改。
- 功能提交和改版本号分开，改版本号固定写 `chore(release): vX.Y.Z`。

## 自动更新

- `updates/latest.json` 是 Tauri updater 的线上清单，目前只有 `windows-x86_64` 条目。
- macOS 原生版不能用 Tauri updater，现在只发 DMG、手动下载；以后要不要接 Sparkle 另行决定。
- 规则：
  - `updates/latest.json` 只在发版时改，并且只能指向已经上传到 GitHub Release 的文件。
  - 一个平台的发版脚本只能改自己的条目，不能删掉别的平台的条目。
  - 不能为了发布候选版去改线上清单。
  - 从实验分支带代码进主线时，**不要**带入那边的 `updates/latest.json`（`macos-native-swiftui-experiment` 上还是 0.4.3 的清单）。
- 统一 tag 之后，`scripts/make-latest-json.mjs` 的默认 tag 要从 `windows-v${version}` 改成 `v${version}`。

## 发版检查

发布前确认：

- 本平台的构建产物存在；Windows 安装包的 `.sig` 签名文件存在。
- `updates/latest.json` 指向已上传的 Release 文件。
- tag 存在，并且指向预期的提交。
- `main` 是干净的。

文件命名：

```text
Windows：Deadline.Panel_<version>_x64-setup.exe（及 .sig）
macOS：  Deadline-Panel-<version>-macOS-arm64.dmg（及 .dmg.sha256）
```

## 只留在本地、不要提交的文件

```text
src-tauri/updater.key
.env
.env.*（.env.example 除外）
*.key / *.pem / *.p12 / *.pfx / *.cer / *.mobileprovision
.DS_Store
dist/
target/、src-tauri/target/
macos-native/.build/
```

只在自己机器上用的临时文件，放进 `.git/info/exclude`，不要写进仓库的 `.gitignore`。
