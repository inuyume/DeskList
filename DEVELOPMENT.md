# DeskList 开发设计文档

## 1. 项目概述

### 1.1 项目名称

暂定名称：**DeskList**

其他可选名称：

- TodoPin
- FloatList
- TaskDock
- CornerTodo
- 桌面清单

### 1.2 项目定位

DeskList 是一款面向 Windows 的轻量桌面待办工具。

应用以小窗口形式常驻桌面，支持创建多个任务列表、快速添加任务、勾选已完成任务，并提供始终置顶、系统托盘、全局快捷键和开机启动功能。

DeskList 不定位为复杂的项目管理平台，不提供团队协作、云端账号、富文本编辑和复杂工作流。

### 1.3 核心价值

用户可以：

1. 随时创建新的 List。
2. 在当前 List 中快速添加任务。
3. 单击任务前的圆形复选框完成任务。
4. 使用快捷键快速显示或隐藏应用。
5. 将应用固定在桌面最前方。
6. 在不登录账号、不连接服务器的情况下使用。
7. 关闭并重新打开应用后保留全部数据。

---

## 2. 项目目标

### 2.1 产品目标

构建一个：

- 启动速度快
- 空闲 CPU 占用接近零
- 无后台服务器
- 无持续网络请求
- 数据完全保存在本地
- 操作路径短
- 适合长期驻留桌面

的 Windows 待办应用。

### 2.2 性能目标

以下内容作为验收目标，而不是绝对保证值：

- 冷启动尽量控制在 1 秒左右。
- 空闲 CPU 占用接近 0%。
- 不存在轮询任务。
- 不存在后台 HTTP 服务。
- 页面只使用一个主 WebView 和一个按需显示的透明悬浮 WebView。
- 正式安装包尽量保持较小。
- 任务数量达到 5000 条时仍可正常使用。
- 普通增删改操作应立即响应。
- 窗口隐藏时不执行动画和定时刷新。

### 2.3 平台范围

第一版只支持：

- Windows 10 64 位
- Windows 11 64 位

暂不要求：

- macOS
- Linux
- Android
- iOS
- Web 版本

代码结构应尽量避免硬编码 Windows 路径，为未来跨平台保留可能性。

---

## 3. 技术选型

### 3.1 技术栈

采用：

- Tauri 2
- Vue 3
- TypeScript
- Vite
- Composition API
- 原生 CSS
- 内嵌 SQLite（Rust `rusqlite`）
- Tauri Global Shortcut 插件
- Tauri Autostart 插件
- Tauri Window State 插件
- Tauri 系统托盘 API

不使用：

- Electron
- Node.js 后端
- Express
- PostgreSQL
- MySQL
- Redis
- Docker
- 完整 UI 组件库
- 远程 API
- 用户登录系统

### 3.2 前端状态管理

第一版不引入 Pinia。

使用一个集中式 composable 管理状态：

```text
useTodoStore.ts
```

它负责：

- Lists 状态
- Tasks 状态
- 当前选中的 List
- 设置状态
- 数据增删改
- 持久化调度
- 数据校验

当项目规模明显扩大时再考虑 Pinia。

### 3.3 本地存储

Rust 后端使用 `rusqlite` 持久化到 `desklist.sqlite3`，清单、任务、应用状态和设置分表保存。前端只调用加载、初始化、保存等 Tauri 命令，不直接执行 SQL。

数据应写入 Tauri 应用数据目录，不允许写到项目目录或程序安装目录。

必须满足：

- 数据变更后自动保存。
- 保存失败时给出非阻塞错误提示。
- 启动时读取已有数据。
- 文件不存在时创建默认数据。
- 数据损坏时尝试恢复。
- 保留最近一次有效备份。
- 不允许因为单条异常任务导致整个应用无法启动。

### 3.4 旧版数据迁移

仅在主、备 SQLite 数据库均不存在时读取旧版 Store 的 `desklist.json` 与 `desklist.backup.json`。从 `appData` 取出快照，沿用导入校验和规范化逻辑，再初始化 SQLite；保留原 JSON。双窗口同时启动时以先完成的初始化结果为准。

---

## 4. 功能范围

### 4.1 List 管理

必须实现：

- 创建 List
- 切换 List
- 重命名 List
- 删除 List
- List 排序
- 显示每个 List 的未完成任务数量
- 保存上次打开的 List
- 至少保留一个默认 List

默认 List：

```text
今天
```

删除 List 时：

1. 必须弹出确认对话框。
2. 明确提示其中任务也会被删除。
3. 如果只剩一个 List，不允许直接删除。
4. 删除当前 List 后自动切换到相邻 List。

#### List 名称规则

- 去除首尾空格。
- 不允许为空。
- 最大长度 40 个字符。
- 可以重名，但界面应允许用户区分。
- 创建后立即进入该 List。

### 4.2 Task 管理

必须实现：

- 添加任务
- 勾选完成
- 取消完成
- 编辑任务标题
- 删除任务
- 调整任务顺序
- 显示或隐藏已完成任务
- 清除当前 List 的已完成任务
- 将已完成任务排在未完成任务之后

#### 添加任务规则

- 输入框始终位于任务列表底部。
- 按 Enter 添加任务。
- 输入为空时不添加。
- 自动去除首尾空格。
- 最大长度 300 个字符。
- 新任务添加到当前 List。
- 添加成功后清空输入框。
- 添加成功后输入框保持焦点。

#### 编辑任务规则

- 双击任务标题进入编辑状态。
- Enter 保存。
- Escape 取消。
- 失去焦点时保存。
- 编辑为空时恢复原内容，不自动删除任务。

#### 完成任务规则

- 点击任务前的复选按钮切换完成状态。
- 完成后文字显示删除线或弱化效果。
- 已完成任务移动到任务列表底部。
- 保存 `completedAt`。
- 取消完成时清除 `completedAt`。

### 4.3 窗口功能

必须实现：

- 始终置顶开关
- 记住窗口位置
- 记住窗口大小
- 窗口最小尺寸
- 关闭按钮隐藏到托盘
- 托盘菜单真正退出
- 单击托盘图标显示或隐藏窗口
- 全局快捷键显示或隐藏窗口
- 窗口显示时自动聚焦快速添加输入框
- 透明悬浮窗快速管理任务
- 主窗口与悬浮窗实时同步数据

建议窗口配置：

```text
默认宽度：440
默认高度：560
最小宽度：340
最小高度：400
默认居中：是
默认始终置顶：否
允许最大化：否
允许调整大小：是
```

主窗口保留系统原生标题栏。专用悬浮窗使用无边框透明窗口。

悬浮窗明确不使用：

- 亚克力模糊
- 毛玻璃效果
- 桌面吸附动画

悬浮窗配置：

```text
标签：floating
默认宽度：360
默认高度：500
最小宽度：300
最小高度：320
背景透明：是
系统边框：无
始终置顶：是
任务栏图标：隐藏
默认显示：否
允许调整大小：是
```

### 4.4 系统托盘

托盘菜单包含：

```text
显示 DeskList
快速添加
桌面悬浮窗
始终置顶
开机启动
退出
```

行为要求：

- 点击窗口关闭按钮时隐藏窗口，不退出进程。
- 选择“退出”时才真正结束进程。
- 第一次关闭到托盘时，可以显示一次提示。
- 后续不重复提示。
- 托盘图标双击时也可以显示主窗口。

### 4.5 全局快捷键

默认快捷键：

```text
Ctrl + Alt + Space
```

功能：

- 应用隐藏时显示窗口。
- 应用显示时隐藏窗口。
- 显示窗口后置于前台。
- 自动聚焦任务输入框。

要求：

- 快捷键注册失败不能导致程序崩溃。
- 注册失败时在设置页面显示提示。
- 后续可以允许用户修改快捷键。
- 第一版可以只使用固定快捷键。

不要默认使用：

```text
Alt + Space
```

因为它与 Windows 系统窗口菜单存在冲突。

### 4.6 开机启动

设置页面提供：

```text
开机启动
```

默认关闭。

开启后：

- 用户登录 Windows 时启动 DeskList。
- 建议启动后默认隐藏到托盘。
- 不主动抢占当前窗口焦点。

关闭后：

- 移除自动启动配置。

### 4.7 设置页面

第一版设置项：

- 始终置顶
- 桌面悬浮窗
- 开机启动
- 启动后隐藏到托盘
- 显示已完成任务
- 完成任务自动移到底部
- 全局快捷键状态
- 导出数据
- 导入数据
- 重置应用数据
- 关于 DeskList

设置页面使用主窗口内视图。第二个 WebView 仅用于桌面悬浮窗，不承载设置内容。

---

## 5. 非功能范围

第一版明确不实现：

- 用户注册
- 用户登录
- 云同步
- 手机同步
- 团队协作
- 共享 List
- 评论
- 文件附件
- Markdown
- 富文本
- AI 功能
- 日历视图
- 甘特图
- 看板
- 番茄钟
- 消息推送
- 邮件提醒
- 任务提醒
- 截止时间
- 重复任务
- 标签系统
- 子任务
- 多语言
- 自动更新服务
- 遥测
- 数据分析
- 广告
- 网络请求

这些功能不得在 MVP 中提前加入。

---

## 6. 数据模型

### 6.1 根数据结构

```ts
export interface AppData {
  version: number;
  activeListId: string;
  lists: TodoList[];
  settings: AppSettings;
}
```

### 6.2 List 模型

```ts
export interface TodoList {
  id: string;
  name: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
  tasks: TodoTask[];
}
```

### 6.3 Task 模型

```ts
export interface TodoTask {
  id: string;
  title: string;
  completed: boolean;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}
```

### 6.4 Settings 模型

```ts
export interface AppSettings {
  alwaysOnTop: boolean;
  launchAtStartup: boolean;
  startHidden: boolean;
  showCompleted: boolean;
  moveCompletedToBottom: boolean;
  closeToTrayHintShown: boolean;
}
```

### 6.5 默认数据

```ts
export const DEFAULT_APP_DATA: AppData = {
  version: 1,
  activeListId: "default-list",
  lists: [
    {
      id: "default-list",
      name: "今天",
      sortOrder: 0,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      tasks: []
    }
  ],
  settings: {
    alwaysOnTop: false,
    launchAtStartup: false,
    startHidden: false,
    showCompleted: true,
    moveCompletedToBottom: true,
    closeToTrayHintShown: false
  }
};
```

ID 优先使用：

```ts
crypto.randomUUID()
```

不要使用数组索引作为 ID。

时间统一保存为 ISO 8601 UTC 字符串。

---

## 7. 数据持久化设计

### 7.1 保存策略

以下操作后立即保存：

- 添加任务
- 删除任务
- 勾选任务
- 创建 List
- 删除 List
- 修改设置

以下操作使用 300 毫秒防抖保存：

- 编辑任务标题
- 重命名 List
- 拖拽排序
- 调整窗口相关设置

保存流程：

```text
修改内存状态
→ 更新 updatedAt
→ 校验数据
→ 调用持久化服务
→ 保存成功
```

失败流程：

```text
保存失败
→ 保留内存状态
→ 显示错误提示
→ 写入应用日志
→ 允许用户再次尝试
```

### 7.2 备份策略

每次覆盖主要数据前：

1. 读取当前已保存数据。
2. 将当前有效数据保存为备份。
3. 再写入最新数据。

只保留一个最近备份即可。

逻辑名称：

```text
desklist.sqlite3
desklist.backup.sqlite3
```

### 7.3 启动恢复策略

启动时依次执行：

1. 加载主要数据。
2. 校验 `version`、`lists` 和 `settings`。
3. 如果主要数据有效，正常启动。
4. 如果主要数据无效，尝试加载备份。
5. 如果备份有效，恢复备份并提示用户。
6. 如果两者都不存在，执行旧版 JSON 迁移；全新安装才创建默认数据。
7. 无法安全恢复、版本过高或读取失败时，显示错误并允许重试，不写入默认数据。

### 7.4 导入与导出

导出：

- 导出完整 `AppData`。
- 文件扩展名为 `.json`。
- 文件名包含日期。
- 示例：`desklist-backup-2026-07-15.json`。

导入：

- 用户选择 JSON 文件。
- 先解析和校验。
- 显示导入确认。
- 导入前备份当前数据。
- 导入失败不得破坏当前数据。
- 导入成功后刷新界面。

---

## 8. UI 与交互设计

### 8.1 主界面布局

桌面宽度充足时使用双栏布局：

```text
┌──────────────────────────────────────┐
│ DeskList                       设置  │
├─────────────┬────────────────────────┤
│ 今天      3 │ 今天                   │
│ Homelab   2 │                        │
│ 学习      5 │ ○ 配置 Prometheus      │
│ 求职      1 │ ○ 整理 K3s 文档        │
│             │ ● 安装 Cilium          │
│ + 新建列表  │                        │
│             │ + 添加任务             │
└─────────────┴────────────────────────┘
```

窗口较窄时：

- 侧边栏可折叠。
- 顶部显示当前 List 名称。
- 通过菜单按钮打开 List 抽屉。
- 不允许出现横向滚动条。

### 8.2 视觉风格

风格要求：

- 浅色简洁
- 不使用大面积渐变
- 不使用复杂阴影
- 不使用持续动画
- 不使用背景视频
- 不使用玻璃拟态
- 保持较高信息密度
- 控件圆角适中
- 文字清晰
- 复选框点击区域足够大

品牌标识：

- 主 Logo：`assets/branding/desklist-logo.png`，透明 PNG。
- 视觉语义：深蓝 `D` 形外轮廓、亮蓝悬浮清单卡片与白色完成勾选。
- Tauri 多尺寸图标输出到 `src-tauri/icons/desklist/`，通过 `bun run tauri icon assets/branding/desklist-logo.png --output src-tauri/icons/desklist` 重新生成。
- `tauri.conf.json` 只引用该目录内的应用图标，旧图标目录保留用于历史对比。

建议设计变量：

```css
:root {
  --background: #f7f7f8;
  --surface: #ffffff;
  --surface-hover: #f1f1f2;
  --text-primary: #1f2328;
  --text-secondary: #6e7781;
  --border: #d8dee4;
  --accent: #2563eb;
  --danger: #dc2626;
  --radius-small: 6px;
  --radius-medium: 10px;
}
```

### 8.3 任务项交互

每个任务项包含：

- 完成复选按钮
- 任务标题
- 删除按钮
- 可选拖拽区域

删除按钮：

- 默认弱化。
- 鼠标悬停任务时显示。
- 删除任务不要求二次确认。
- 删除 List 必须确认。

任务完成动效：

- 只允许短暂的 CSS transition。
- 持续时间不超过 150ms。
- 不引入动画库。

### 8.4 空状态

当前 List 没有任务时显示：

```text
这里还没有任务

在下方输入内容并按 Enter 添加。
```

### 8.5 错误提示

采用轻量 Toast：

- 保存失败
- 导入失败
- 快捷键注册失败
- 数据恢复成功
- 操作不允许

Toast 自动消失时间：

```text
3～5 秒
```

错误信息必须对用户可理解，技术细节写入日志。

---

## 9. 项目结构

```text
desklist/
├─ src/
│  ├─ assets/
│  │  └─ icons/
│  ├─ components/
│  │  ├─ AppHeader.vue
│  │  ├─ ListSidebar.vue
│  │  ├─ ListItem.vue
│  │  ├─ TaskList.vue
│  │  ├─ TaskItem.vue
│  │  ├─ QuickAdd.vue
│  │  ├─ ConfirmDialog.vue
│  │  ├─ ToastContainer.vue
│  │  └─ SettingsView.vue
│  ├─ composables/
│  │  ├─ useTodoStore.ts
│  │  ├─ useToast.ts
│  │  └─ useWindowControls.ts
│  ├─ services/
│  │  ├─ storageService.ts
│  │  ├─ importExportService.ts
│  │  ├─ shortcutService.ts
│  │  └─ autostartService.ts
│  ├─ types/
│  │  └─ todo.ts
│  ├─ utils/
│  │  ├─ validation.ts
│  │  ├─ sorting.ts
│  │  └─ debounce.ts
│  ├─ styles/
│  │  ├─ variables.css
│  │  ├─ reset.css
│  │  └─ global.css
│  ├─ App.vue
│  └─ main.ts
├─ src-tauri/
│  ├─ capabilities/
│  │  └─ default.json
│  ├─ icons/
│  ├─ src/
│  │  ├─ lib.rs
│  │  └─ main.rs
│  ├─ Cargo.toml
│  └─ tauri.conf.json
├─ public/
├─ tests/
├─ package.json
├─ tsconfig.json
├─ vite.config.ts
├─ README.md
└─ LICENSE
```

---

## 10. Tauri 集成设计

### 10.1 插件

使用官方插件：

- Global Shortcut
- Autostart
- Window State
- Dialog
- File System

只安装实际使用的插件。

### 10.2 权限原则

Tauri capabilities 遵循最小权限原则。

只开放：

- 必要文件读写权限
- 对话框权限
- 全局快捷键权限
- 开机启动权限
- 窗口显示、隐藏和置顶权限

不要开放：

- 任意 Shell 命令
- 任意外部程序执行
- 无限制文件系统访问
- 任意 HTTP 请求
- 不需要的剪贴板权限

### 10.3 窗口关闭逻辑

监听主窗口关闭事件：

```text
用户点击关闭
→ 阻止默认退出
→ 隐藏主窗口
```

真正退出时：

```text
托盘菜单点击退出
→ 设置退出标志
→ 保存数据
→ 注销全局快捷键
→ 退出应用
```

必须避免“退出菜单也只隐藏窗口”的死循环。

### 10.4 单实例

建议启用单实例行为。

再次启动应用时：

- 不创建第二个主窗口。
- 显示已有窗口。
- 将已有窗口置于前台。
- 聚焦快速添加输入框。

---

## 11. 轻量化约束

开发时必须遵守：

1. 不使用 Electron。
2. 不运行本地 Web 服务器作为正式架构。
3. 不引入完整组件库。
4. 不引入动画库。
5. 不引入日期处理库，使用原生 `Date`。
6. 不引入 Axios，因为项目无远程请求。
7. 不引入 Lodash。
8. 不引入大型图标包的完整集合。
9. 图标按需使用，或使用少量内联 SVG。
10. 只创建一个主窗口和一个专用悬浮窗。
11. 不使用持续定时器。
12. 不执行后台轮询。
13. 不进行自动网络访问。
14. 不保存无意义日志。
15. 不在前端状态中保存重复数据。
16. 不为简单 CRUD 编写复杂抽象层。
17. 不使用虚拟列表库，除非性能测试证明必要。
18. 正式版本关闭开发工具。
19. 正式版本使用 release 构建。
20. 所有依赖都要说明用途。

---

## 12. 异常处理

必须处理：

- 数据文件不存在
- 数据文件为空
- JSON 无法解析
- 数据版本未知
- `activeListId` 指向不存在的 List
- `lists` 为空
- Task 缺少 ID
- 重复 ID
- 保存失败
- 快捷键被占用
- 开机启动设置失败
- 导入文件格式错误
- 用户取消文件选择
- 窗口位置位于已断开的显示器之外

恢复规则：

- `activeListId` 无效时选择第一个 List。
- `lists` 为空时创建默认 List。
- 非法任务尽量跳过，不阻止其他数据加载。
- 窗口不可见时恢复到主显示器中央。
- 不允许使用 `any` 逃避类型检查。
- 不允许吞掉异常而没有日志或用户提示。

---

## 13. 测试要求

### 13.1 单元测试

至少测试：

- 创建 List
- 删除 List
- 最后一个 List 不可删除
- 添加任务
- 空任务不可添加
- 完成和取消完成
- 删除任务
- 任务排序
- 已完成任务移到底部
- 数据校验
- 损坏数据恢复
- 导入数据校验

### 13.2 手工测试

必须验证：

1. 首次启动。
2. 创建多个 List。
3. 添加大量任务。
4. 勾选和取消任务。
5. 重启后数据仍存在。
6. 关闭按钮隐藏到托盘。
7. 托盘菜单能够真正退出。
8. 全局快捷键能够显示和隐藏。
9. 快捷键冲突时应用不会崩溃。
10. 始终置顶设置重启后保留。
11. 开机启动开启和关闭。
12. 改变窗口位置后重启。
13. 从双显示器切换为单显示器。
14. 导出、删除数据、重新导入。
15. 人为破坏主要数据后从备份恢复。
16. Windows 缩放比例为 125% 和 150%。
17. 任务标题包含中文、英文、Emoji 和特殊字符。

### 13.3 质量检查

交付前执行：

```powershell
npm run type-check
npm run test
npm run build
npm run tauri build
```

项目不得存在：

- TypeScript 编译错误
- Rust 编译错误
- 未处理的 Promise
- 明显控制台报错
- 无用途依赖
- 未使用变量
- 硬编码绝对路径
- 明文敏感信息

---

## 14. 开发阶段

### 阶段一：基础原型

完成：

- Vue 页面
- List CRUD
- Task CRUD
- 内存状态
- 基础样式

验收：

- 浏览器开发模式下可以完整操作。

### 阶段二：持久化

完成：

- SQLite 数据库
- 数据加载
- 自动保存
- 默认数据
- 数据校验
- 备份恢复

验收：

- 关闭并重新打开应用后数据不丢失。

### 阶段三：桌面能力

完成：

- 始终置顶
- 窗口状态恢复
- 系统托盘
- 关闭到托盘
- 全局快捷键
- 单实例

验收：

- 可以作为常驻 Windows 工具正常使用。

### 阶段四：设置和导入导出

完成：

- 设置页面
- 开机启动
- JSON 导入导出
- 数据重置
- 错误提示

验收：

- 用户可以自行备份和恢复数据。

### 阶段五：质量与打包

完成：

- 测试
- 图标
- README
- Windows 安装包
- Release 构建
- 依赖审查

验收：

- 可在另一台 Windows 机器完成安装和运行。

---

## 15. 验收标准

项目满足以下条件才算 MVP 完成：

- 可以创建多个 List。
- 可以重命名和删除 List。
- 可以快速添加任务。
- 可以编辑和删除任务。
- 可以勾选和取消完成。
- 可以显示或隐藏已完成任务。
- 数据重启后不丢失。
- 数据损坏时有恢复机制。
- 可以始终置顶。
- 可以关闭到托盘。
- 可以从托盘真正退出。
- 可以通过全局快捷键显示或隐藏。
- 可以记住窗口位置和大小。
- 可以启用或关闭开机启动。
- 可以导入和导出 JSON。
- 没有后端服务。
- 没有网络请求。
- 空闲时没有持续 CPU 工作。
- Windows 安装包可以正常使用。

---

## 16. 后续版本候选功能

MVP 稳定后，可以逐项评估：

- 极简模式
- 深色模式
- 自定义快捷键
- List 拖拽排序
- 任务拖拽排序
- 截止时间
- 重复任务
- 子任务
- 搜索
- 标签
- 桌面边缘吸附
- 快速添加小窗口
- 数据加密
- WebDAV 同步

每次只增加一个主题，不要同时扩展多个方向。

---

## 17. 开发原则

整个项目遵循：

> 轻量优先、离线优先、可靠优先、交互优先，功能数量其次。

出现设计取舍时，按照以下优先级决定：

1. 数据不能丢失。
2. 应用不能崩溃。
3. 操作必须简单。
4. 运行必须轻量。
5. 界面保持清晰。
6. 最后才考虑视觉效果。

---

## 18. 实施状态与维护记录

### 18.1 当前实现状态（2026-07-16）

- 已完成：数据模型、默认数据、严格规范化、重复 ID 修复和未来版本拒绝策略。
- 已完成：List/Task 增删改查、完成状态、手动排序、完成项过滤和清理。
- 已完成：SQLite 主数据库/最近备份、旧版 Store 迁移、启动恢复、立即保存和 300ms 防抖保存。
- 已完成：双栏主界面、设置页、确认对话框、Toast、空状态和键盘焦点样式。
- 已完成：JSON 导入导出、导入/重置前备份。
- 已完成：始终置顶、窗口状态恢复、托盘菜单、关闭到托盘、真正退出、全局快捷键、开机启动和单实例代码。
- 已完成：透明无边框悬浮窗、任务快捷 CRUD、主/悬浮窗口事件同步和独立最小权限。
- 已完成：TypeScript 自动化测试、前端生产构建、Rust 编译与 NSIS Release 安装包。
- 待 Windows 手工验证：真实托盘交互、开机启动、全局快捷键冲突路径和多显示器下的透明悬浮窗表现。

### 18.2 已执行质量结果

- `vue-tsc --noEmit`：通过。
- `vitest run`：3 个测试文件、11 个测试通过。
- `vite build`：通过，生成 `dist/`。
- `cargo check --manifest-path src-tauri/Cargo.toml`：在 Conda `minidev` 环境通过。
- `tauri build --bundles nsis`：在 Conda `minidev` 环境通过，生成 `src-tauri/target/release/desklist.exe` 与 `src-tauri/target/release/bundle/nsis/DeskList_0.1.0_x64-setup.exe`。
- WiX MSI 目标在本机执行 `light.exe` 时失败且没有返回具体诊断；项目的默认 Windows 安装包因此固定为已验证通过的 NSIS，不把 MSI 计入当前交付物。

### 18.3 文档维护规则

1. `CODEX_PROMPT.md` 维护需求真相与版本记录。
2. 本文维护技术决策、实际实现状态和待验证项目。
3. `README.md` 只面向使用者和贡献者描述已经实现的行为、实际脚本与限制。
4. 每次功能变化必须同时检查数据校验、Tauri 权限、自动化测试和手工测试清单。
5. 构建结果必须记录真实执行环境，不用“代码已写完”代替“已通过运行验证”。

---

## 19. 透明桌面悬浮窗设计

### 19.1 目标

悬浮窗用于用户不打开完整主界面时快速查看和维护当前 List。它不是第二个主窗口，不包含设置、导入导出或清单删除等低频操作。

支持：

- 切换当前 List。
- 添加任务。
- 点击标题进入编辑，Enter 保存，Escape 取消。
- 完成和取消完成。
- 删除任务。
- 打开主窗口。
- 隐藏悬浮窗。
- 拖动窗口和调整窗口大小。

### 19.2 窗口与视觉

- Tauri 标签为 `floating`。
- `transparent: true`、`decorations: false`、`alwaysOnTop: true`。
- `skipTaskbar: true`，避免出现第二个任务栏入口。
- 窗口根背景完全透明，任务内容使用约 90% 不透明度的浅色卡片。
- 不使用 `backdrop-filter`、实时模糊、动画库或持续动画。
- 顶部非交互区域使用 Tauri drag region，按钮和输入控件保持正常点击。

### 19.3 数据同步

两个 WebView 各自维护 Vue 响应式状态，但共用 Rust 后端管理的同一份 SQLite 数据库：

1. 任一窗口完成业务操作。
2. 生成去除 Vue Proxy 的可序列化 `AppData` 快照。
3. 保存成功后发送 `app-data-changed` 事件，载荷包含来源窗口标签和完整快照。
4. 其他窗口应用快照时使用 `persist = false`，避免形成事件和保存循环。
5. 导入、重置和设置变化使用同一同步通道。

### 19.4 权限边界

- 两个窗口通过限定操作的 Tauri 命令读写 SQLite，不能传入 SQL 或数据库文件路径。
- `main` capability 保留 Dialog、FS、Global Shortcut、Autostart 和窗口控制权限。
- `floating` capability 只允许必要的窗口显示/隐藏/聚焦/拖动、置顶和 Window State。
- 悬浮窗不获得文件导入导出、开机启动修改或快捷键注册权限。

### 19.5 开发环境

当前验证环境：

```text
Conda：26.3.2
环境：minidev
Node.js：24.18.0
Bun：1.3.14
Rust：1.97.0
```

当 `conda` 未加入普通 PowerShell PATH 时，使用完整路径：

```powershell
C:\ProgramData\miniforge3\Scripts\conda.exe run -n minidev <command>
```
