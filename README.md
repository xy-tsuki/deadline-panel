# Deadline Panel

中文 | [English](README.en.md)

Deadline Panel 是一个 ADHD 友好的 Windows / macOS 桌面常驻 Deadline 看板。

它是一个低干扰、始终可见的环境提示工具：在电脑右下角常驻一个小信息条，提醒你现在正在做什么、最近的 Deadline 是什么、还剩多久。

![左：桌面右下角的折叠信息条；右：鼠标靠近后，面板在信息条上方展开](docs/preview/preview.png)

<sub>示意图：桌面壁纸、任务栏和背景窗口是模拟的；信息条和面板是真实前端界面（示例数据）。真机上的半透明由 Windows 亚克力材质合成，这里用毛玻璃效果模拟。源文件是 [docs/preview/preview.html](docs/preview/preview.html)。</sub>

| 折叠信息条 | 展开面板 |
| --- | --- |
| ![折叠状态的信息条](docs/assets/screenshot-strip.png) | <img src="docs/assets/screenshot-panel.png" alt="鼠标靠近后展开的面板" width="372"> |

## 核心目标

它意在避免传统 To Do 软件常见的问题：

- 展示很长的待办列表
- 导入、分类操作复杂
- 容易忘记已添加的待办事项
- 正在进行的事情一旦被打断容易被抛之脑后
- 功能臃肿繁琐
- 依赖频繁强通知

Deadline Panel 仅通过常驻提示，让你在使用电脑时，时刻都不会忘记当前最重要的任务和截止时间。

## 主要功能

- 支持中文 / 日文 / 英文
- 右下角桌面悬浮信息条
- 鼠标靠近时自动展开完整面板
- 常驻置顶，存在全屏窗口时自动隐藏
- 支持拖动改变位置
- 支持开机启动
- 本地 SQLite 数据存储
- Top 3 / 5 / 10 重点任务显示
- 历史记录查看与恢复
- 快速添加自然语言解析
- 命令导入预览
- JSON 导入导出
- 可选 Supabase 云同步

## 安装

从 [Releases](https://github.com/xy-tsuki/deadline-panel/releases) 下载安装包：Windows 选 `*_x64-setup.exe`，macOS（Apple Silicon）选 `*-macOS-arm64.dmg`。

## 本地开发

需要 Node.js 和 Rust（Tauri 2 的依赖见 [Tauri 官方文档](https://v2.tauri.app/start/prerequisites/)）。

```bash
npm install
npm run tauri:dev   # 启动桌面应用（开发模式）
npm test            # 运行测试
npm run tauri:build # 打包发布版本
```

## 命令导入格式

支持从 ChatGPT / Gemini / 其他工具生成 `"/add"` 命令后导入：

```text
/add title="Graph Mining Quiz" due="2026-06-23 23:59" priority="high" notes="LMS"
```

导入前会显示预览列表，可以修改标题、截止时间、优先级、备注，也可以删除不想导入的条目。

## Supabase 云同步

0.4.0 起支持可选 Supabase 同步码云同步。

使用步骤：
1. 在第一台设备的“设置与工具”里生成同步码。
2. 复制同步码。
3. 在另一台设备粘贴同一个同步码。
4. 点击“立即同步”进行首次合并同步。
5. 高级用户也可使用自己的 Supabase 项目：在 SQL Editor 里执行 [`supabase/schema.sql`](supabase/schema.sql)。从 0.5.x 及更早版本升级到 0.6.2 时，需要把这个文件重新执行一遍（会保留已有数据），否则同步会失败。

## 技术栈

- React
- TypeScript
- Vite
- Tauri
- SQLite
- Zustand

## License

GPL-3.0
