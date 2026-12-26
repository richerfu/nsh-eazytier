# EasyTier GUI 设计系统与 `nsh 0.11.0` 技术对齐规范

> **文档角色**：本项目三端（Phone / Tablet·Foldable / Desktop·PC·HarmonyOS 2-in-1）统一 UI 架构的**设计系统基准与框架能力契约**。  
> **配套 Token 文件**：[`design/theme.json`](./theme.json)（可直接被 `nsh 0.11.0` 的 `nsh-base` 与 `nsh.json` `"theme"` 加载）。  
> **上游权威基线**：
> - `nsh` 官方发布版本 **`0.11.0` (`02c8f4f`)**（对照 `$CARGO_HOME/registry/src/.../{nsh-core,nsh-base,nsh-extra,nsh-js}-0.11.0/` 源码实测）
> - NSH 规范性设计指南（`longbridge/nsh` `skills/nsh-design-guides/references/design-guides.md`、`https://nsh.dev/docs/design-guides`）
> - HarmonyOS 社区平台扩展 **`nsh-platform-harmonyos` `0.11.0`**（`../nsh-platform-harmonyos`，分支 `feat/upgrade-nsh-0.11`）
> - EasyTier 官方端（`EasyTier/EasyTier` `v2.7.2`）与鸿蒙端（`EasyTier-ArkTS` `v2.6.4`、`etohos` `v1.0.9`）功能审计基线

---

## 一、NSH 三层架构与 7 条设计原则的 EasyTier 落地规范

### 1.1 NSH 三层职责边界（Three-Layer Architecture）

NSH（Native Shell）的核心哲学是 **"Build once, native everywhere — 平台拥有原生渲染与交互，应用拥有视觉设计系统"**。UI 严格分为三层，**严禁跨层耦合或在业务页面中散落未 Token 化的样式字面量**：

```mermaid
flowchart TD
    L3["Layer 3: 应用自有视觉系统与业务组件 (eazytier-ui / src/ui/)
    design/theme.json 语义 Token · 样式化控件封装 · 业务域组件 (HeroCard/PeerInspector/LogViewer/QrCode)"]
    L2["Layer 2: 无样式行为与无障碍基座 (nsh-base 0.11.0 / 'nsh/base')
    78 个原生行为组件 + NavStack/NavPage/Dialog/Input + nsh/base/plot (17 图表组件)
    负责状态机、键盘漫游、焦点环、弹窗层叠与无障碍语义，不含产品视觉"]
    L1["Layer 1: 核心渲染图元与系统能力 (nsh-core 0.11.0 / 'nsh')
    View/Text/Svg/List/Scroll/Canvas/Shader/Overlay · 细粒度信号图 (无 VDOM)
    Taffy Flexbox/Grid · Tailwind v4.1 解析器 · 原生 UI 线程动效 · FileDialog/Tray/Keymap"]
    P["原生平台后端 (Native Platform Backends)
    macOS (AppKit) · Windows (Win32/D2D) · Linux (GTK4) · iOS (UIKit) · Android (Views)
    HarmonyOS / OpenHarmony (nsh-platform-harmonyos 0.11.0 · ArkUI C-API + OH_Drawing)"]

    L3 --> L2
    L2 --> L1
    L1 --> P
```

| 层级 | Rust Crate / TSX 模块 | 职责范围 | 本项目硬性禁令 |
|---|---|---|---|
| **Layer 1** | `nsh-core` (`"nsh"`), `"nsh/mobile"`, `"nsh/desktop"`, `nsh-extra` | 布局图元、响应式信号、设备/安全区/折痕环境、文件对话框、系统托盘、开机自启、网络监听、原生动效 | 禁止直接承载业务状态或硬编码产品色板 |
| **Layer 2** | `nsh-base` (`"nsh/base"`, `"nsh/base/plot"`) | 控件交互行为、焦点管理、快捷键、无障碍角色、自适应弹层（桌面 Popover ↔ 手机 Sheet）、虚拟化 `DataTable` / `Editor` / `Plot` | 不依赖其视觉默认（其设计上无外观）；严禁在 `<Button>` 内嵌套 `<Button>` |
| **Layer 3** | 应用自有 `design/theme.json` + `src/ui/` | 统一视觉语言、浅/深语义 Token、可复用控件变体（`AppButton` / `FormField` / `Card` / `StatusPill` 等）与 EasyTier 业务视图 | **业务页面禁止出现任何 `#hex` / `rgb()` / `hsl()` 或 `bg-zinc-100` 等原始色板类**；必须先建好 `src/ui/` 再写页面 |

### 1.2 NSH 7 条设计原则在 EasyTier 中的具体转化

| # | NSH 设计原则 | EasyTier 旧客户端反面问题（已验证） | 本次统一设计规范要求 |
|---|---|---|---|
| 1 | **Clarity before personality（清晰优于个性）** | `EasyTier-ArkTS` v2 首页 Bento 卡片在空闲态空旷且隐藏连接状态与虚拟 IP；官方 GUI 单屏堆砌无信息层级 | 首页直出当前活动网络状态、顶栏右上主连接开关、大号等宽虚拟 IP（点按复制）、实时 RX/TX 速率与精简吞吐图，底层 NAT/STUN/加密细节收纳于「连接详情」按需披露 |
| 2 | **Composition before invention（组合优于造轮）** | `EasyTier-ArkTS` 用 `Swiper` 在桌面端做配置翻页；官方 GUI 用裸 `<Textarea>` 当 TOML 编辑器 | 严格复用 `nsh-base` 的 `SplitView`、`DataTable`、`Editor`（语法高亮 TOML）、`Plot`（双线吞吐与 Sparkline）、`Command`（`Cmd/Ctrl+K`）、`Sheet`、`Tabs` |
| 3 | **Tokens before values（Token 优于字面量）** | 多端颜色、圆角、状态色分散在代码各处，浅/深色切换后对比度失衡 | 全部色彩、圆角、字体与语法高亮定义集中于 [`design/theme.json`](./theme.json)，通过 `theme()`（Rust）或 Tailwind 语义类（TSX）消费 |
| 4 | **Platform before web convention（平台习惯优于 Web 惯性）** | 官方 GUI 在 Android 端因 WebView 屏蔽 `contextmenu` 导致无法复制、30+ 悬停 `?` Tooltip 在触屏彻底失效；桌面端无侧边栏与托盘状态 | 触屏端使用原生 `NavStack`/`TabBar`/底部 `Sheet`/点击型 `HelpPopover`；桌面端使用 `Window` v2、`TitleBar`、`SplitView`、`ContextMenu`、`Tray` 与 `keymap`；按钮保持默认指针，仅外部 `Link` 使用 `cursor-pointer` |
| 5 | **State must be visible（状态必须显性可辨）** | `etohos` 点击即假报 Connected；旧版 v1 需点亮 Chip 才生效；官方 GUI 托盘图标状态失效且反向 | 严格落地 **6 态运行状态机**（`disconnected` / `authorizing` / `connecting` / `connected[healthy|degraded|reconnecting|stale]` / `disconnecting` / `error`），并给所有交互控件补齐 `Rest / Hover / Active / Focus-Visible / Selected / Checked / Disabled / Loading / Error` 9 态样式 |
| 6 | **Geometry explains containment（几何表达包含关系）** | 卡片套卡片且阴影泛滥，圆角不共心导致边角割裂 | 基础平面完全扁平（`card` 零阴影，靠色阶与 `1px` 细线分层）；嵌套圆角遵循共心公式 `inner ≈ max(0, outer - gap)`（`12pt` 卡片 → `8pt` 嵌槽 → `6pt` 控件）；阴影仅赋予浮层 |
| 7 | **Feedback reflects reality（反馈忠实反映真实态）** | HarmonyOS 首启 `startVpnExtensionAbility` Promise 挂起或统计超时 `>5s` 仍显示“已连接”；开关采用双重否定（`disable_encryption`） | 仅在真实 TUN fd 绑定并收到内核快照后才进入 `connected`；超时 `>5s` 显式展示 `stale` 健康横幅；所有高级开关改为**正向语义**（如“流量加密”开→展开加密算法下拉框），彻底消灭双重否定 |

---

## 二、视觉系统与完整设计 Token 规范

### 2.1 色彩美学方向与 `design/theme.json` 结构

- **视觉定位**：**原生 NSH 标志性草绿 C 端设计语言（NSH Grass-Green C-Side Craft on Porcelain Light / Deep Graphite Dark）**，100% 对齐 `nsh/examples/nsh-gallery-ui/theme.json`、`finishes.json`、`nsh-music` 与 `nsh/website/DESIGN.md`：
  - **亮度阶梯分层优先于硬边框**：桌面卡片采用微弱发丝边 `card-border`（`rgba(16,19,25,0.07)` 浅 / `rgba(255,255,255,0.07)` 深）配温润底面与 `16pt` 圆角；**移动端（Phone）卡片 100% 无外边框**，纯靠 `mobile-background`（`#f2f2f7` / `#0c0e12`）与 `mobile-card`（`#ffffff` / `#1a1d24`）的柔和亮度差和 `20pt` 连续圆角建立 C 端原生质感；
  - **统一 NSH 草绿品牌焦点**：**Hero 主连接开关（`MasterSwitch` ON 态）**、已连接 Hero 顶部柔光（`hero-aura`）、常规 `Switch` ON 态、`Checkbox`/`Radio` 选中态与唯一主提交 CTA **统一采用 NSH 标志草绿（`primary: #c6ef6a` 浅 / `#c4ec6a` 深，前景 `#13160c`，橄榄描边 `primary-border: #9cc43a` / `#8db536` + 白圆钮 `knobOn`）**，彻底消除过去“深青绿开关 vs 亮草绿按钮”的双绿割裂；
  - **遥测状态色严格收敛于微徽标**：翡翠绿 `status-connected`（`#0d734a` / `#45d49a`）仅用于**在线状态圆点、P2P 直连标签与延迟数值**；琥珀橙用于中继/告警；绯红用于错误/破坏性操作；静谧蓝用于过渡态；矿石青/薰衣紫用于 RX/TX 曲线。
- **可选 NSH Neutral 中性单色预设**：设计审阅栏保留 NSH `default-theme.json` 单色石墨预设供对照；**NSH 草绿（Grass-Green）为正式默认主题**。
- **格式兼容**：[`design/theme.json`](./theme.json) 严格采用 `nsh-base 0.11.0` 的 shadcn/ui `cssVars` 格式，经 `nsh-base-0.11.0/src/theme.rs` 解析规则校验，**0 忽略键、0 警告**。
- **访问方式**：
  - Rust：`use nsh_base::theme;` → `theme().background`、`theme().primary`、`theme().color("accent-ink")`、`theme().color("card-border")`、`theme().color("mobile-background")`、`theme().color("mobile-card")`、`theme().color("hero-aura")`、`theme().color("glass-surface")`
  - TSX / Tailwind：`bg-background`、`bg-primary text-primary-foreground`、`text-(--accent-ink)`、`bg-(--primary-tint)`、`border-(--card-border)`、`rounded-(--radius-hero)`、`token("traffic-rx")`

### 2.2 全量语义颜色 Token 表（Light & Dark · 全部 128 组通过 WCAG AA 校验）

> **无障碍硬约束**：桌面与移动端全部正文/标签/状态色/草绿强调文字/Hero 柔光叠加/语法高亮共 **128 组全量通过 WCAG AA 校验（实测 `4.50:1 – 18.60:1`，`ring` 非文本 UI ≥ `3.36:1`，0 项不及格）**；**硬性禁令：严禁在白色或浅灰表面直接用 `#c6ef6a` 绘制文字或细线图标**，必须改用 `accent-ink`（`#3f7306`）或在实心 `primary` 表面使用 `primary-foreground`（`#13160c`）。

#### A. 基础表面、C 端亮度阶梯与微弱分隔线

| Token 名 | Light 值 | Dark 值 | 关键对比度实测 (L / D) | 语义职责与禁用说明 |
|---|---|---|---|---|
| `background` | `#f6f6f9` | `#14161b` | 桌面主底面 | Desktop / Tablet 主工作区底色（深色加深至 `#14161b` 提升通透层次） |
| `foreground` | `#101319` | `#eeeff1` | `17.24:1` / `15.72:1` | 主标题、核心正文、等宽虚拟 IP |
| `card` | `#ffffff` | `#1d2027` | 桌面卡片表面 | 桌面 Hero 卡、分组表单卡（配微弱 `card-border`，**严禁硬灰边框与阴影**） |
| `card-border` | `rgba(16, 19, 25, 0.07)` | `rgba(255, 255, 255, 0.07)` | 桌面柔微边 | 桌面静态卡片的极轻边界（取代刺眼的 `#cacbcd` / `#31343a` 线框感） |
| `mobile-background` | `#f2f2f7` | `#0c0e12` | 手机原生底面 | Phone（iOS / HarmonyOS Next）浅灰 / OLED 深黑底面，衬托无边框白/深灰卡 |
| `mobile-card` | `#ffffff` | `#1a1d24` | 手机无边框卡 | Phone Hero 与分组列表卡表面（**100% 无外边框**，纯靠亮度差与 `20pt` 连续圆角分层） |
| `glass-surface` | `rgba(255, 255, 255, 0.82)` | `rgba(18, 20, 26, 0.84)` | 毛玻璃浮层 | Phone 底部原生 `TabBar` 与滚动吸顶导航栏（配合 `backdrop-filter: blur(24px)`） |
| `popover` | `#f8f8fb` | `#1f2228` | 浮层表面 | `Popover` / `Menu` / `ContextMenu` / `Command` / 偏好子窗表面（配分层浮影） |
| `sidebar` | `#ecedf0` | `#101217` | 导航轨底面 | Desktop 全高侧边栏（`232pt`，`y=0` 至底）与 Tablet `72pt` 图标轨 |
| `sidebar-accent` | `#ffffff` | `#23262d` | 选中底 | 侧边栏当前激活项背景 |
| `sidebar-border` | `rgba(16, 19, 25, 0.07)` | `rgba(255, 255, 255, 0.07)` | 柔和边界 | 侧边栏与主工作区之间的极轻分割线 |
| `surface-inset` | `#f1f2f5` | `#181b21` | 内凹槽面 | TOML `Editor` 背景、日志区、分段控制器轨道、内嵌表格头 |
| `surface-raised` | `#f3f4f7` | `#262930` | 微抬升面 | NSH 抬升中性按钮、分段控制器选中滑块 |
| `surface-line` | `rgba(16, 19, 25, 0.07)` | `rgba(255, 255, 255, 0.08)` | 内部发丝线 | 组内行分隔线（`0.5–1px` 内缩发丝线）、`DataTable` 行分割线 |
| `border` | `#cacbcd` | `#31343a` | 控件结构边 | **仅用于交互控件**（抬升按钮、弹窗外框、`Popover`）；不再用于静态内容卡片外框 |
| `input` | `#c1c2c4` | `#393c42` | 输入框边框 | `Input` / `Select` / `NumberInput` 默认态边框 |
| `ring` | `#6f9915` | `#8db536` | `3.36:1` / `6.67:1` (`>=3:1` UI) | `focus-visible:` 键盘草绿柔和 `3px` 外晕基准色 |
| `selection` | `rgba(140, 192, 29, 0.22)` | `rgba(196, 236, 106, 0.22)` | 选区高亮 | 文本选中与表格多选草绿淡选区高亮背景 |
| `scrim` | `rgba(0, 0, 0, 0.45)` | `rgba(0, 0, 0, 0.56)` | 遮罩幕布 | `Dialog` 与 `Sheet` 背后模态遮罩 |

#### B. 交互强调、Hero 柔光与破坏性语义（对齐 `nsh-gallery-ui/theme.json` 官方草绿 `primary`）

| Token 名 | Light 值 | Dark 值 | 关键对比度实测 (L / D) | 使用规范 |
|---|---|---|---|---|
| `primary` | `#c6ef6a` | `#c4ec6a` | 配合 `primary-foreground` 达 `13.90:1` / `13.55:1` | **统一品牌焦点**：**Hero `MasterSwitch` ON 轨**、常规 `Switch` ON 轨、`Checkbox`/`Radio` 选中填充、局部决策区唯一默认主提交 CTA（`新建网络`/`保存`）；**严禁作为浅色底面上的文字颜色** |
| `primary-foreground` | `#13160c` | `#13160c` | 在 `primary` 上 `13.90:1` / `13.55:1` | `primary` 草绿实心按钮、复选框 `✓`、单选圆点上的深橄榄黑前景（AAA 级对比） |
| `primary-border` | `#9cc43a` | `#8db536` | 对齐 `finishes.json` 橄榄边 | `primary` 草绿按钮外框、Hero/常规 `Switch` ON 轨与纯白圆钮（`knobOn`）橄榄绿描边 |
| `primary-tint` | `rgba(140, 192, 29, 0.14)` | `rgba(196, 236, 106, 0.14)` | 配合 `accent-ink` 达 `5.16:1` / `8.44:1` | 空状态圆形柔光徽标底、选中图标按钮 `on` 底色、轻量草绿提示胶囊 |
| `hero-aura` | `rgba(198, 239, 106, 0.18)` | `rgba(196, 236, 106, 0.10)` | 叠加后 `muted-fg >= 4.50:1` | 已连接状态下 Hero 卡片右上角轻柔径向环境柔光（让草绿品牌气质自然融入主屏而不刺眼） |
| `accent-ink` | `#3f7306` | `#c6ef6a` | `card` `5.73:1` / `12.11:1`；`mobile-card` `5.73:1` / `12.50:1`；`primary-tint@card` `5.16:1` / `8.44:1` | **浅/深色中性表面上唯一合法的草绿文字与图标前景色**（导航激活态、底部 `TabBar` 选中态、链接、空态徽标图标、单选行尾 `✓`、TOML 表头） |
| `secondary` | `#f3f4f7` | `#272a30` | 抬升中性底 | 常规次级按钮、非高亮标签底色 |
| `muted` | `#eeeff2` | `#25282e` | 弱化容器 | 表格表头底色、禁用态槽底、空状态中性容器底 |
| `muted-foreground` | `#5f636a` | `#a0a4ac` | 在 `card` / `hero-aura` 均 `>= 4.50:1` | 副标题、表头标签、字段帮助说明、次级元数据 |
| `text-faint` | `#686d76` | `#868b94` | 在 `bg`/`card`/`mobile-card` 均 `>= 4.66:1` | 占位符、版本号、时间戳、非活跃图标 |
| `accent` | `#e8eaec` | `#303339` | 柔和交互底 | 菜单项悬停、列表/表格行悬停与选中态 |
| `destructive` | `#be2b3b` | `#ff7380` | 在 `card` 上 `5.84:1` / `6.08:1` | 仅用于确认弹层内“删除网络 / 清空全部日志”与致命错误语义 |
| `destructive-foreground` | `#ffffff` | `#1a0709` | 在 `destructive` 上 `5.84:1` / `7.43:1` | 破坏性实心按钮文字 |

#### C. EasyTier 遥测状态、流量与图表扩展 Token（严控于微状态与数据可视化）

| Token 名 | Light 值 | Dark 值 | 对比度实测 (`tint@card` / `tint@bg`) | 映射的 EasyTier 领域语义 |
|---|---|---|---|---|
| `status-connected` / `-tint` | `#0d734a` / `rgba(19,138,90,0.10)` | `#45d49a` / `rgba(69,212,154,0.16)` | `5.17:1` / `4.80:1` (L) · `6.09:1` / `6.78:1` (D) | **仅限遥测微信号**：在线状态圆点、`P2P` 直连徽标、低延迟数值、路由 `Active`、VPN 客户端 `Online`（不再用于大面积开关，避免与草绿冲突） |
| `status-relay` / `-tint` | `#945600` / `rgba(178,106,0,0.10)` | `#ffb547` / `rgba(255,181,71,0.16)` | `5.17:1` / `4.80:1` (L) · `6.35:1` / `7.09:1` (D) | **中继转发 (`Relay(cost >= 2)`)**、高延迟/高丢包告警 |
| `status-warn` / `-tint` | `#945600` / `rgba(178,106,0,0.10)` | `#ffb547` / `rgba(255,181,71,0.16)` | `5.17:1` / `4.80:1` (L) · `6.35:1` / `7.09:1` (D) | `degraded` / `reconnecting` / `stale` (`>5s` 无快照)、单隧道切换提示、`Manual Override` 路由提示 |
| `status-error` / `-tint` | `#be2b3b` / `rgba(212,58,74,0.10)` | `#ff7380` / `rgba(255,97,112,0.16)` | `5.06:1` / `4.70:1` (L) · `4.86:1` / `5.44:1` (D) | `error` 运行错误、授权拒绝、连接器失败、日志 `ERROR` 级别 |
| `status-info` / `-tint` | `#375bc7` / `rgba(61,99,209,0.10)` | `#7ea8ff` / `rgba(126,168,255,0.16)` | `5.25:1` / `4.87:1` (L) · `5.07:1` / `5.67:1` (D) | `authorizing` / `connecting` / `disconnecting` 过渡态、Exit Node 标记、日志 `INFO` 级别 |
| `traffic-rx` (`chart-2`) | `#1f6f86` | `#5cc8d7` | `5.71:1` / `8.12:1` (on `card`) | RX 下行吞吐曲线、接收字节速率读数（静谧矿石青，与 NSH 草绿按钮/翡翠状态清晰区分） |
| `traffic-tx` (`chart-5`) | `#6e56c4` | `#b9a2ff` | `5.54:1` / `7.34:1` (on `card`) | TX 上行吞吐曲线、发送字节速率读数（exact `nsh-gallery-ui` `violet`） |
| `chart-1` / `chart-3` / `chart-4` | `#3f7306` / `#0d734a` / `#945600` | `#c4ec6a` / `#45d49a` / `#ffb547` | 均 `>= 5.73:1` | 主系列 NSH 草绿、健康翡翠绿与告警琥珀多序列数据可视化 |

#### D. 语法高亮 Token（`cssVars.{light,dark}.syntax` · 用于 TOML `Editor` 与结构化日志）

8 个键完全对齐 `nsh-base-0.11.0/src/theme.rs` 的 `SYNTAX_KEYS`（全部在 `surface-inset` 上通过 `>= 4.76:1` 对比度验证）：

| `syntax` Key | Light 样式 | Dark 样式 | TOML / 日志对应元素 |
|---|---|---|---|
| `comment` | `#5f636a` · `italic` | `#8a8f98` · `italic` | `#` 注释、日志时间戳 |
| `keyword` | `#644bb8` · `600` | `#b9a2ff` · `600` | 布尔值 `true`/`false`、保留字 |
| `string` | `#0f7a4f` | `#45d49a` | URI (`tcp://...`)、CIDR 字符串、路径 |
| `number` | `#9c5c00` | `#ffb547` | 端口号、MTU、延迟毫秒数值 |
| `title` | `#3f7306` · `600` | `#c6ef6a` · `600` | TOML 表头 (`[flags]`, `[[peer]]`) —— 与 NSH 草绿品牌色呼应 |
| `attribute` | `#1f6f86` | `#5cc8d7` | 配置键名 (`network_name`, `ipv4`) |
| `type` | `#3457be` | `#7ea8ff` | 枚举算法名、协议类型 |
| `operator` | `#4b5058` | `#9a9ea5` | `=`、`->`、括号与标点 |

### 2.3 排版系统（Typography Scale）

基于 `nsh-core-0.11.0/src/tailwind/theme.rs`（`1rem = 16pt`）：

- **字体族**：
  - 界面文本（`font-sans`）：**保留未覆盖（`None`）以采用平台原生 UI 字体**（macOS/iOS SF Pro + PingFang SC、Windows Segoe UI + Microsoft YaHei、HarmonyOS Sans、Android Roboto + Noto Sans SC）。
  - 技术数据（`font-mono`）：`"'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace"`，**强制配合 `tabular-nums`** 用于虚拟 IPv4/IPv6、CIDR、端口、Peer ID、延迟（`ms`）、丢包率（`%`）、RX/TX 速率、TOML 源码、快捷键和日志时间戳。
- **字号层级（严禁滥用字号，收敛为 6 级）**：

| 语义角色 | Tailwind 类 | 字号 / 行高 | 字重 | 使用场景 |
|---|---|---|---|---|
| **Hero 虚拟 IP** | `font-mono text-2xl font-semibold tabular-nums` | `24pt / 32pt`（手机）· `28pt / 34pt`（宽屏） | `600` | 活动网络 Hero Card 的主虚拟 IPv4（`maxFontSizeMultiplier = 1.35`） |
| **页面标题** | `text-xl font-semibold` | `20pt / 28pt` | `600` | Desktop/Tablet 页面顶栏主标题（Phone 由原生 `NavPage` 承载） |
| **区块标题** | `text-base font-semibold` | `16pt / 24pt` | `600` | 卡片标题、表单分区头（须设 `role="header"` 供读屏跳转） |
| **正文 / 控件** | `text-sm`（桌面） / `text-base`（手机） | `14pt / 20pt` · `16pt / 24pt` | `400` / `500` | 常规列表项、表单标签、按钮、输入框、Peer 主机名 |
| **次级元数据** | `text-xs` | `12pt / 16pt` | `400` / `500` | 表头、辅助说明、Peer 协议/NAT、时间戳、日志行 |
| **微标签 / 眉标** | `text-[11px] font-medium` | `11pt / 14pt` | `500` | 仅用于极短状态胶囊与侧边栏分组眉标（**中文不加宽字距、不强制大写**） |

- **动态字号适配（`font_scale()`）**：所有按钮、表单行、卡片必须使用内容撑开 + `min-h-*`（禁止写死固定高度截断文字）；当 `font_scale() > 1.3` 时，双列键值行自动切换为 `flex-col` 堆叠。
- **`0.11.0` 渐变文字 (`bg-clip-text`)**：仅可克制用于“关于页”品牌标识，**禁止**用于任何状态、数据或正文。

### 2.4 间距文法、对齐脊线与共心圆角

#### 间距阶梯（基准步长 `4pt`，遵循“内归组件、外归父容器”）

| 语义关系 | Tailwind / Rust | 数值 | EasyTier 典型场景 |
|---|---|---|---|
| 光学微调 | `gap-0.5` / `.gap_0_5()` | `2pt` | 状态圆点与文字基线微调 |
| 单控件内部 | `gap-1` / `.gap_1()` | `4pt` | 标题与副描述、胶囊内图标与文字 |
| 关联控件组 | `gap-2` / `.gap_2()` | `8pt` | 按钮图标与标签、弹窗操作按钮组、工具栏相邻按钮 |
| 单内容分组 | `gap-3` / `.gap_3()` | `12pt` | Toast 图文列、紧凑表单项间距、Peer 卡片内信息块 |
| 同区独立组 | `gap-4` / `.gap_4()` | `16pt` | 卡片内边距（`p-4`）、页面主内容栏间距、手机页边距 |
| 区块大分隔 | `gap-6` / `.gap_6()` | `24pt` | 设置大分区、桌面页水平边距（`px-6`） |
| 区域留白带 | `gap-8` / `.gap_8()` | `32pt` | 空状态插画与引导文案上下呼吸区 |

- **结构对齐硬规则**：
  - 使用逻辑边（`ps-*`、`pe-*`、`ms-*`、`me-*`）天然兼容 RTL；
  - 列表/表格固定功能泳道（图标固定 `20×20pt` 槽位、数字右对齐 + `tabular-nums`、操作按钮固定尾部宽度），缺省徽章不得导致相邻列错位；
  - 滚动条归属滚动容器边缘：**给 `Scroll` 的内容层加 padding（`contentClass="p-4"`），切勿给 `Scroll` 容器自身加 padding**；
  - 细线厚度用 `1 / pixel_ratio()`，相邻区域只能由单一边界所有者绘制一次。

#### 共心圆角体系（`inner_radius ≈ max(0, outer_radius - gap)`）

| Token | 数值 | 使用范围 | 共心关系校验 |
|---|---|---|---|
| `radius-mobile-card` | `20px` | Phone 无边框 Hero 卡与 Inset Grouped 分组卡片（连续曲率） | 配合 `16–20pt` 内距，呈现出 iOS 26 / HarmonyOS Next C 端温润质感 |
| `radius-hero` | `16px` | Desktop / Tablet 主连接 Hero 卡片、底部 `Sheet` 顶部双角（`radius-sheet`） | 桌面端宽裕柔润的主舞台轮廓 |
| `radius-card` | `12px` | 桌面分组表单卡片、桌面 `Dialog`、`Command` 面板 | 外框 `12px` + 内距 `4px` (`p-1`) → 内子项 `8px` (`radius-inset`) |
| `radius` | `10px` | 锚定 `Popover`、`Menu`、`?` 帮助浮层、触屏分段轨道 | 菜单外框 `10px` + `p-1` (`4px`) → 菜单项 `6px`（`10 - 4 = 6px` 严格共心） |
| `radius-inset` | `8px` | 嵌于 `12px` 卡片内的分段轨道、TOML 槽、内嵌表、触屏大按钮 | `12 - 4 = 8px` 严格共心 |
| `radius-control` | `6px` | 全部桌面按钮（`sm`/`md`/`lg`/`icon`）、输入框/下拉框、分段滑块、Checkbox 框、紧凑 Badge、筛选芯片（`xs` 用 `5px`） | 仅圆形徽标、顶栏圆形 `+` 按钮与状态胶囊用 `rounded-full` |

### 2.5 层次海拔、材质与阴影约束

| 层级 | 表面 Token | 边框 | 阴影 / 材质 | 适用组件 |
|---|---|---|---|---|
| **L0 基准面** | Desktop `background` / `sidebar`；Phone `mobile-background` | 仅侧栏边 `sidebar-border` (`rgba 7%`) | **无阴影** | 窗口底面、全高侧边栏、导航轨 |
| **L1 静态内容面** | Desktop `card` / `surface-inset`；Phone **`mobile-card`（100% 无外边框）** | Desktop 仅极轻 `card-border` (`rgba 7%`)；**Phone 卡片严禁外边框**（组内仅 `0.5px` 内缩 `surface-line`） | **严禁阴影** | Hero 卡、配置列表卡、表单分组（分组标题 `SectionHead` 置于卡片外上方） |
| **L2 浮层锚定面** | `popover` / `glass-surface` | `border` (`1px`) 或毛玻璃微光边 | `shadow-lg`（Phone 底部 `TabBar` & 滚动顶栏用 `backdrop-filter: blur(24px)`） | `Popover`、`Menu`、`ContextMenu`、`Select` 下拉、Phone `TabBar` |
| **L3 模态决策面** | `popover` / `card` + `scrim` | `border` (`1px`) | `shadow-2xl` | 偏好设置子窗（`760×560pt`）、`Dialog`、`Sheet`、`Command`、`Toast` |

#### 2.5.1 总览信息节食与反杂乱硬规范（Overview Information Diet & Anti-Clutter Rules）

> **设计依据**：NSH 原则 #1（*Clarity before personality — every element earns its space*）与原则 #6（*Geometry explains containment*）。

1. **严禁卡片内套盒（Zero Nested Boxes Inside Cards）**：Hero 连接卡必须是单一扁平 `card` 容器，内部仅靠 `1px` `surface-line` 发丝线与留白分层（顶栏 / 单行核心指标带 / 无边框吞吐图 / 底部折叠披露条），**严禁在卡片内再套灰色圆角子卡片**。
2. **严禁首屏默认元数据徽章墙（Zero Default Metadata Badge Walls）**：IPv6、UDP/TCP NAT、STUN、AES-256-GCM、ZSTD、Noise 等底层协议参数**禁止**在首屏平铺为 5–6 枚徽章墙；默认折叠在 Hero 底部 **`连接详情 ▾`** 内联展开区（Desktop/Tablet）或 **`连接详情 ›`** 二级 `NavPage`（Phone）中按需查看。
3. **总览页至多 2 个主内容区块（Max 2 Primary Blocks on Overview）**：
   - **Desktop（`1360×840`）**：仅保留「① 统一连接卡 + ② `活跃节点` 速览（4–5 行）」——**彻底取消** 4-KPI 独立卡片网格与第二个独立子网路由卡（节点数与路由数直接以内联可点指标呈现于连接卡核心指标带，1 次点击即直达 `节点与路由`）。
   - **Tablet / Foldable**：左栏仅留干净的网络配置列表 + `+ 新建`（**移除**底部 4-KPI 卡片）；右栏仅留连接卡 + 紧凑 3 行 `活跃节点` 速览。
   - **Phone（`390×844`）**：首页仅保留「① 紧凑连接卡 + ② `我的网络` 单选分组列表」——**彻底取消**重复的 `运行概览` 分组（`节点` 与 `诊断` 已常驻底部 `TabBar`）。
4. **顶栏与侧栏极简减噪（Quiet Chrome）**：移除主 `TitleBar` 与 Phone 顶栏中的「隐私防窥」眼睛图标按钮（收纳至 `设置` 与 `Cmd/Ctrl+K`，仅在隐私防窥开启时于顶栏呈现极简琥珀提示胶囊）；移除 Desktop 侧栏 4 个导航项的常驻数字圆标（仅诊断存在活跃错误时显示极简红点）。

### 2.6 三端密度、断点与触控/键鼠人机规范

| 维度 | Phone（Compact） | Tablet / Foldable（Medium） | Desktop / PC / HarmonyOS 2-in-1（Expanded） |
|---|---|---|---|
| **判定规则 (`nsh-core 0.11.0`)** | `window().width < 600pt`（`SizeClass::Compact`） | `600pt <= width < 900pt` 或 `idiom() == Idiom::Pad` | `width >= 900pt` 或 `is_desktop()`（含 HarmonyOS `2in1` → `Os::Linux`） |
| **参考视口** | `390 × 844 pt` | 竖屏 `820 × 1024 pt` · 折叠屏展开 `1024 × 768 pt` | `1360 × 840 pt`（最小可用窗口 `760 × 540 pt`） |
| **外壳与主导航** | `NavStack` + `NavPage`（`28pt Bold` 原生大标题，滚动吸顶毛玻璃）+ 底部毛玻璃原生 `TabBar`（无厚重胶囊框，二级页自动隐藏） | `SplitView`（全高 `72pt` 图标轨 / `200pt` 侧栏 + 右侧主工作区，**无横跨全屏顶栏**）；折叠屏监听 `reserved_regions()` `Division` 避让折痕 | `desktop::window()`（Window Model v2，1:1 对齐 `nsh-music` / `nsh/examples/gallery`）：**全高 `232pt` 左侧栏（`y=0..底`，直贴交通灯下方）** 内置品牌标、折叠钮、紧凑 `⌘K` 搜索、3 项主工作区导航、网络列表与底部 `设置(⌘,)`；**右工作区从 `y=0` 起步，仅置无边框 `44pt` 拖拽条**（滚动时才显发丝线）；**设置打开独立 `760×560pt` macOS 偏好子窗**，系统托盘仅存在于 OS 菜单栏 |
| **详情与检查器** | 底部 `Sheet`（支持 `detents: ["medium", "large"]` + `grabber` + 下滑关闭）或推入二级 `NavPage` | 右侧滑出 `Sheet` 检查器（宽 `360pt`） | 右侧可停靠/关闭检查器面板（宽 `380pt`，基于 `SplitView` / `ResizablePanelGroup`） |
| **控件密度与高度** | 视觉紧致 + `hitSlop` 触控扩展：按钮视觉高 `sm:32 / md:36 / lg:40pt`（图标 `32–34pt`），均经 `hitSlop` 扩展至 `>= 44×44pt`（Android `48dp`）；分段轨 `34pt`；分组列表行 `50–56pt`（单行设置项 `>= 44pt`）；正文 `15–16pt`，页边距 `16pt` | 触控 + 键鼠双模：按钮视觉高 `sm:30–32 / md:34–36 / lg:38–40pt`（经 `hitSlop` 保障触控热区 `>= 44×44pt`），2 列卡片/表单网格，水平页边距 `20pt` | 指针紧凑密度：按钮 **`xs:22 / sm:24 / md(默认):28 / lg:32–34pt`**、图标 `28×28pt`（工具栏 `24×24pt`）、输入框 `28–30pt`、开关 `28×16pt`、分段轨 `28–30pt`、右区无边框拖拽条 `44pt`、侧栏行 `30pt`、`DataTable` 行高 `32pt`、页边距 `24pt` |
| **安全区与键盘** | 四边 `env(safe-area-inset-*)` + `cx.insets()` + 软键盘 `env(keyboard-inset-height)` | 同左 + 自由窗口/分屏动态 `window()` + `reserved_regions()` 折痕与挖孔避让 | `TitleBar` 自动通过 `title_bar_insets()` 避让系统窗控（入/出全屏 `180ms` 平滑移位） |
| **交互与焦点** | 触控优先；`Menu`/`ContextMenu` 自动转为底部 `Sheet`；无悬停专属操作；系统右滑/预测返回受 `popOnBack` / `on_back_press` 保护 | 触控 + 外接键鼠双模；支持 `keymap` 快捷键 | 键鼠优先：`InputModality` 自动驱动 `focus-visible:` 焦点环；完整 `keymap`（`Cmd/Ctrl+K` 等）；右键 `ContextMenu`；托盘 `Tray` 状态与菜单 |

#### 2.6.1 NSH 按钮与基础控件精确尺寸与样式规范表

> **源码依据**：`nsh/examples/nsh-gallery-ui/look/{button.ts,press.ts,tabs.tsx,switch-geometry.ts,surface.tsx}`、`finishes.json`、`design-guides.md`（"Density tiers" / "Components and composition" / "Motion"）、`accessibility.md`（"Touch targets"）以及 `nsh-core 0.11.0` `ElementBuilder::hit_slop` / `nsh-base 0.11.0` `{Button, Switch, Tabs}::hit_slop`。

##### A. 视觉尺寸 vs 触控热区（`hitSlop` 分离原则）

NSH 无障碍规范明确要求：**“触控目标至少 `44×44pt`，但当控件视觉上需要更精致紧致时，必须通过 `hit_slop` / `hitSlop` 扩展不可见点击热区，绝不可把按钮本身画得臃肿庞大。”**

- **热区扩展公式**：`slop(h) = max(0, (44 - h) / 2)`（桌面指针端为 `0`；Android 端按平台约定兼容 `48dp`）。
- **原生实现（`nsh 0.11.0`）**：Rust 使用 `.hit_slop(EdgeInsets::uniform(slop))`，TSX 使用 `<Button hitSlop={slop} />`（`Switch`、`Tab` 同支持 `hitSlop`）。
- **HTML/CSS 交互原型等价实现**：控件本体保持精确视觉高度并设 `position: relative;`，通过伪元素 `::after { content: ""; position: absolute; inset: -<slop>px; }` 透明扩展热区至 `>= 44×44px`。

| 控件 / 尺寸档 | Desktop / Pointer（精确值） | Touch · Phone / Tablet（视觉值 + `hitSlop`） | 典型使用位置 |
|---|---|---|---|
| **Button `xs`** | 高 `22pt` · 字 `11.5pt` · 图标 `12pt` · `px 7pt` · `gap 4pt` · 圆角 `5px` | 视觉高 `28pt` + `hitSlop 8pt`（`44pt` 热区）· 字 `12pt` · 图标 `12pt` · `px 9pt` · `gap 4pt` · 圆角 `5px` | 表格/列表行内微操作、只读提示条内联动作 |
| **Button `sm`** | 高 **`24pt`** · 字 `12pt` · 图标 `12–13pt` · `px 8pt` · `gap 5pt` · 圆角 `6px` | 视觉高 **`32pt`** + `hitSlop 6pt`（`44pt` 热区）· 字 `13pt` · 图标 `14pt` · `px 10pt` · `gap 6pt` · 圆角 `6px` | 桌面 `TitleBar` / 工具栏动作、子表头工具条、次级行操作 |
| **Button `md`（默认）** | 高 **`28pt`** · 字 `13pt` · 图标 `14pt` · `px 11–12pt` · `gap 6pt` · 圆角 `6px` | 视觉高 **`36pt`** + `hitSlop 4pt`（`44pt` 热区）· 字 `14pt` · 图标 `15pt` · `px 14pt` · `gap 6–8pt` · 圆角 `7px` | 常规表单/卡片/弹窗按钮（全站默认按钮档位） |
| **Button `lg`（主提交/空状态）** | 高 **`32–34pt`** · 字 `13.5–14pt` · 图标 `15pt` · `px 14–16pt` · `gap 6pt` · 圆角 `6–7px` | 表单/弹窗视觉高 **`40pt`** + `hitSlop 2pt`（`44pt` 热区）· 字 `15pt` · 圆角 `8px`；Phone 首启全屏空态独享 **`48pt` 胶囊主按钮**（`radius: 14–24pt`）营造温暖 C 端引导手感 | 表单/导入唯一主提交、空状态唯一主 CTA（Hero 启停由顶栏右上 `MasterSwitch` 承载） |
| **IconButton（纯图标）** | **`28×28pt`**（工具栏紧凑 `24×24pt`）· 图标 `14–15pt` · 圆角 `6px` | 视觉 **`32–34×32–34pt`** + `hitSlop 5–6pt`（`44×44pt` 热区）· 图标 `16–18pt` · 圆角 `6–8px`（顶栏可 `rounded-full`） | 顶栏 `+` / `⋯` / 关闭 / 复制图标按钮 |
| **Segmented / Sub-Tabs** | 外轨高 **`28–30pt`**（`p: 2px`, 圆角 `8–9px`, 凹槽内阴影）；选项 **`24–26pt`** · 字 `12pt` · `px 9–10pt` · 圆角 `6px` | 外轨高 **`34pt`**（`p: 2px`, 圆角 `9–10px`）；选项 **`30pt`** + 纵向 `hitSlop 7pt`（`44pt` 热区）· 字 `13–14pt` · 圆角 `7px`（**严禁 `44pt` 巨型页签**） | 节点与路由子页签、筛选模式切换、主题三段选择器 |
| **Hero Master Switch（主连接开关）** | 轨道 **`44×24pt`**（`knob 20pt`, `border 1pt`, `inset 1pt`, 行程 `20pt`）；**锚定于 Hero 顶栏右上角**，ON 轨道采用 **NSH 草绿 `primary`（`#c6ef6a`/`#c4ec6a`）+ 橄榄描边 `primary-border` + 纯白 `knobOn`**，已连接时 Hero 顶右叠柔和 `hero-aura` | Tablet **`48×28pt`**（`knob 24pt`, `hitSlop 8pt`）· Phone **`52×30pt`**（`knob 26pt`, `border 1pt`, `inset 1pt`, 行程 `22pt`, 纵向 `hitSlop 7pt` → `44pt` 热区）；**锚定于 Hero 顶栏右上角**，ON 轨道同为 **NSH 草绿 `primary` + 纯白 `knobOn`**，过渡态 `aria-busy` 脉冲/微旋 | 三端 Hero 连接卡唯一权威启停焦点的 0.2s 首眼入口（彻底消除双绿冲突） |
| **Switch（常规开关）** | 轨道 **`28×16pt`**（`knob 12pt`, `border 1pt`, `inset 1pt`, 行程 `12pt`；托盘微缩 `26×15pt`） | 独立 **`38×22pt`**（`knob 18pt`）或标准 `42×24pt` / 行内紧凑 `34×20pt`（`knob 16pt`）；仅独立开关加 `hitSlop`，位于 `>= 44pt` 整行可点项内时不叠加 `hitSlop` | 仅限即时生效设置（应用设置、分流开关、分享脱敏、托盘多隧道快切）；手机配置分组行需显性标注草稿态 |
| **Checkbox / Radio** | **`16×16pt`**（Checkbox 圆角 `5px` / Radio 全圆；`icon 12pt`；`group-active:scale-90`） | **`20–22pt`**（Checkbox 圆角 `6–7px` / Radio 全圆或单选行尾 `✓` 图标）；整行 `>= 44–52pt` 承接热区 | Desktop/Tablet 延迟提交配置编辑器（`Checkbox`）；Phone/HarmonyOS 单隧道 `我的网络` 互斥选择（`Radio` / `✓`） |
| **Input / Select** | 高 **`28–30pt`** · 字 `13pt` · `px 8–10pt` · 圆角 `6px` | 高 **`36–38pt`** · 字 `14–15pt` · `px 12pt` · 圆角 `7–8px`（内嵌分组表单行高 `48–52pt`） | 搜索框、表单文本/数字输入、协议/算法选择器 |
| **FilterChip（筛选芯片）** | 高 **`24pt`** · 字 `11.5–12pt` · `px 8pt` · 圆角 `6px` | 视觉高 **`28–30pt`** + `hitSlop 7–8pt`（`44pt` 热区）· 字 `12.5–13pt` · `px 10pt`（**严禁 `40pt` 厚重胶囊**） | 节点状态筛选（全部/P2P/中继）、日志级别筛选 |
| **桌面右区顶栏 / 侧栏行** | **取消全宽顶部 SaaS 栏**；全高 `232pt` 侧栏顶部留 `44pt` 交通灯区，侧栏导航行 **`30pt`**（字 `13pt`, 图标 `15pt`, 圆角 `6px`）；右工作区顶置无边框 **`44pt` 拖拽栏**（仅滚动后显底发丝线） | —（Phone 使用 `28pt Bold` 原生大标题栏 + 底部 `50pt` 毛玻璃 `TabBar`） | Desktop 主窗原生 chrome 与全高侧栏 |

##### B. 6 变体视觉材质与 9 态交互契约

- **字重与圆角统一**：全部按钮与分段选项统一使用 **`font-weight: 500`（`font-medium`）**，**严禁**使用粗重的 `600`（`semibold`）；统一使用连续曲率圆角（`borderCurve: "continuous"`），桌面 `sm`/`md`/`lg`/`icon` 统一收敛在 **`radius-control`（`6px`）**（`xs` 用 `5px`），不得把 `lg` 按钮擅自放大为 `8–12px` 失衡圆角。
- **物理按压与过渡**：所有按钮状态变化统一 `150ms ease-out`（作用于 `background-color, border-color, box-shadow, opacity, transform`）；按下态采用 NSH `pressSink` 微缩——常规按钮 **`active: scale(0.97)`**，纯图标按钮 **`active: scale(0.92)`**；`reduce_motion()` / `prefers-reduced-motion: reduce` 开启时自动关闭缩放（`scale(1)`）。
- **禁用态与键盘焦点环**：禁用态统一 **`opacity: 0.4`**（非 `0.5`）且取消 Hover/Active 反馈；键盘 `focus-visible` 统一采用 **`border-color: var(--ring)` + 柔和 `3px` 半透明外晕（`box-shadow: 0 0 0 3px color-mix(in srgb, var(--ring) 22%, transparent)`）**，禁止使用生硬外扩 `outline: 2px; outline-offset: 2px`；所有应用内按钮保持系统默认指针 `cursor: default`（仅外部 URL/邮件 `Link` 使用 `cursor: pointer`）。

| 变体 (`kind`) | Rest（静息态材质） | Hover（指针悬停） | Active（按压态） | Selected / Open（选中或弹层打开态） |
|---|---|---|---|---|
| **`primary`** *(NSH 官方草绿主钮 — `finishes.json` `accent`)* | `bg: var(--primary)` (`#c6ef6a` 浅 / `#c4ec6a` 深) · `text: var(--primary-foreground)` (`#13160c`, `13.90:1` / `13.55:1`) · `1px solid var(--primary-border)` (`#9cc43a` 浅 / `rgba(40,60,0,0.55)` 深) · 浅色 `inset 0 1px 0 rgba(255,255,255,0.55), inset 0 -1px 0 rgba(60,90,0,0.12), 0 1px 0 rgba(60,90,0,0.14)`；深色 `inset 0 0 0 1px rgba(255,255,255,0.22), inset 0 1px 1px rgba(255,255,255,0.35), 0 1px 1px rgba(0,0,0,0.12)` | `opacity: 0.94` | `opacity: 0.88` + `scale(0.97)` + 去外阴影 | `opacity: 0.88`（无 Hover） |
| **`default` / `secondary`** *(NSH 抬升中性)* | `bg: surface-raised` · `text: foreground` · `1px solid border` · 浅色 `inset 0 1px 0 rgba(255,255,255,0.85), 0 1px 1px rgba(10,15,25,0.05)`；深色 `inset 0 1px 0 rgba(255,255,255,0.07), 0 1px 1px rgba(0,0,0,0.16)` | 表面微提亮 + 略强 `border` | 轻度内凹 `inset 0 1px 1px rgba(0,0,0,0.12)` + `scale(0.97)` | `bg: accent` + `border: input`（持续高亮、无 Hover） |
| **`outline`** | `bg: transparent` · `text: foreground` · `1px solid input` | `bg: accent/60%` | `bg: accent` + `scale(0.97)` | `bg: primary-tint` + `text: accent-ink` + `border: primary-border` |
| **`ghost`** *(安静工具栏/行内)* | `bg: transparent` · `text: muted-foreground` · `1px solid transparent` | `bg: foreground/5%` · `text: foreground` | `bg: foreground/10%` + `scale(0.97)`（图标按钮 `scale(0.92)`） | `bg: accent` · `text: foreground`（切换类图标按钮 `on` 态可用 `bg: primary-tint` + `text: accent-ink`） |
| **`danger`** *(NSH 柔和警示)* | `bg: status-error-tint` · `text: status-error` · **`1px solid color-mix(in srgb, var(--status-error) 32%, transparent)`** · 微抬升底影 `0 1px 1px rgba(0,0,0,0.04)`（**严禁无边框扁平红块**） | `bg: status-error/16%` | `bg: status-error/22%` + `box-shadow: none` + `scale(0.97)` | `bg: status-error/20%`（无 Hover） |
| **`destructive`** *(实心破坏提交)* | `bg: destructive` · `text: destructive-foreground` · 暗化 `1px` 细边 · 顶沿微高光 | `opacity: 0.92` | `opacity: 0.86` + `scale(0.97)` | 同 Active |

> **草绿对比度与统一焦点约束（Unified NSH Grass-Green Contract）**：
> 1. **实心草绿面配深橄榄黑**：任何使用 `var(--primary)`（`#c6ef6a` / `#c4ec6a`）作填充的按钮、Checkbox、Radio 必须配 `var(--primary-foreground)`（`#13160c`）文字或图标（对比度 `13.55–13.90:1`）。
> 2. **浅色底面禁用 `#c6ef6a` 文字**：在 `#ffffff`、`#f6f6f9`、`#f2f2f7`、`#ecedf0` 或 `var(--primary-tint)` 上呈现激活文字、链接、侧栏/底部 `TabBar` 激活图标、单选 `✓`、空态徽标图标时，**一律使用 `var(--accent-ink)`**（Light `#3f7306` `5.16–5.73:1` / Dark `#c6ef6a` `8.44–14.13:1`）。
> 3. **草绿统一掌控交互，翡翠绿专司遥测微点**：**NSH 草绿（`primary` + `primary-border` + `knobOn` 白圆钮 + 已连接 `hero-aura` 柔光）**统一承载 **Hero `MasterSwitch` ON 态**、常规 `Switch` ON、表单 `Checkbox`/`Radio` 选中与唯一主提交 CTA——让用户在首页 0.1 秒即感受到纯正的 NSH 草绿 C 端气质；**翡翠绿（`status-connected` `#0d734a` / `#45d49a`）**则仅收敛为在线圆点、`P2P` 路径徽标与低延迟读数，彻底消除大面积双绿冲突。

##### C. Primary 按钮克制矩阵（严格遵循 NSH `design-guides.md`）

> *"Primary is reserved for the explicit default commit in a decision area—normally the action invoked by Return on the desktops. An `Add` command in a management toolbar normally uses a default button; a form's default `Create` commit may use primary."*

| 按钮变体 | EasyTier 允许使用的精确场景 | 明确禁止的误用 |
|---|---|---|
| **`primary`** | 配置编辑器/导入表单的唯一最终提交 **「保存配置」/「保存并连接」/「导入配置」**；诊断工具主执行 **「开始测试」**；空状态唯一主 CTA（注：Hero 连接启停统一由右上 `MasterSwitch` 承担） | ❌ 禁止用于顶栏/工具栏的 **`+ 新建 / 导入`**；❌ 禁止用于 **`+ 添加客户端`**、**`复制 .conf`**、**`复制 IP`** 等常规操作 |
| **`default`（抬升中性）** | 顶栏与工具栏 **`+ 新建`**、Hero 右上安静 **`编辑`** 按钮、`+ 添加客户端`、`复制 .conf`、`复制 IP`、`导出日志`、`取消` | — |
| **`ghost`** | 顶栏/侧栏安静辅助项（侧栏折叠、主题切换）、克隆/刷新/复制行内图标、折叠与关闭按钮、Hero **`⋯`** 更多菜单触发器（OS 托盘仅在系统菜单栏，窗口内不设假托盘钮） | 不可用于主提交操作 |
| **`danger`（带 32% 边框）** | 停止特定异常隧道、移除单条路由/客户端/规则 | 不可去掉 `1px` 32% 边框变成裸色块 |
| **`destructive`（实心红）** | **仅限**高危二次确认 `Dialog` 或手机底部 Action Sheet 内的最终不可逆提交（**「删除网络」**、**「清空全部日志」**） | ❌ 禁止直接出现在主工作区工具栏或列表行中 |

#### 2.6.2 移动端原生规范（Mobile-Native vs Desktop / Pad 架构差异）

> **源码依据**：`design-guides.md`（"Platform before web convention" / "Feedback and overlays" / "Internationalization and platform fit"）、`nsh/website/docs/navigation.md`、`nsh-base-0.11.0/src/sheet.rs` 以及 `nsh-music/src/shell/phone.rs`、`nsh-music/src/pages/settings.rs`。

**核心原则**：Phone（`Compact`, `< 600pt`, 参考 `390×844`）绝不是 Desktop 或 Tablet 仪表盘的等比缩窄版。三端共享同一套语义 Token（[`design/theme.json`](./theme.json)）与业务状态机，但在**信息架构、导航堆栈、列表形态、表单层级与弹层模式**上必须严格服从移动端原生范式（iOS HIG / HarmonyOS Design / Android M3 / `nsh/mobile`）：

| 设计维度 | Desktop / Pad（PC 与平板 C 端工作台） | Phone（iOS 26 / HarmonyOS Next 原生 C 端移动） |
|---|---|---|
| **顶栏与层级导航** | Desktop 用**全高 `232pt` 左侧栏（`y=0..底`，内置 `⌘K` 搜索与底栏 `设置`）+ 右区无边框 `44pt` 拖拽条**（零全宽 SaaS 顶栏、零假 `托盘` 钮）；Tablet 用全高 `72pt` 图标轨 / `200pt` 侧栏 `SplitView` | **原生 `NavStack` + `NavPage`**：根页顶置 **`28pt Bold` 原生大标题**（顶部透明无分割线，仅在滚动后渐显毛玻璃顶栏与 `0.5px` 细线）+ 右侧圆形 `34pt` 柔和底 `+` 按钮（`44pt` 热区）；所有详情与编辑流**推入二级 `NavPage`**（左上 `‹ 返回`/`取消` + 居中 `17pt Semibold` + 右上上下文主动作，系统右滑/预测返回受 `popOnBack` 保护） |
| **底部 `TabBar` 约束** | 不使用底部 `TabBar` | 仅在 4 个根页底部呈现 **毛玻璃原生 `TabBar`**（`glass-surface` + `backdrop-filter: blur(24px)` + 极轻 `0.5px` 顶线，高 `50pt` + 安全区；**严禁使用笨重的 Material-3 椭圆背景胶囊套在图标外**——直接以 `22pt` 矢量图标 + `10.5pt` 标签配 `accent-ink` 表达选中）；**推入任何二级 `NavPage` 时自动隐藏 `TabBar`** |
| **卡片与列表材质** | 桌面采用极轻 `card-border`（`rgba 7%`）+ `16pt` Hero / `12pt` 卡片，`SectionHead` 置于卡片外上方；零 5 列 B2B 指标框 | **100% 无外边框（Borderless）`20pt` 连续圆角卡片！** 严禁任何 `1px` 灰色线框；浅色用 `#f2f2f7` 底托 `#ffffff` 卡片，深色用 OLED `#0c0e12` 底托 `#1a1d24` 卡片，组内仅保留 `0.5px` 内缩发丝线（带图标行左缩进 `52pt`） |
| **首页 Hero 与网络列表** | Airy `16pt` Hero（草绿 `MasterSwitch` + `hero-aura` 柔光 + IP 胶囊 + 内联速率 + 无框吞吐图 + 折叠详情）+ 外置标题 `活跃节点` | **通透 C 端 Hero 卡（`20pt` 无边框）**：右上角柔光 `hero-aura` + **`52×30pt` NSH 草绿 `MasterSwitch`** + 点按复制虚拟 IP 胶囊 + 简洁两栏实时速率（`↓` / `↑`）+ 底部 `连接详情 · 6 节点 · 2 路由 ›`（**折线图收纳进推入的 `连接详情` 二级页**，首页零拥挤）；下方 `我的网络` 无边框 `20pt` 分组（`56pt` 行，**严禁整行泥泞绿底或四重绿色徽标堆叠**，仅干净状态点 + 单枚 `✓`） |
| **复杂配置与表单** | 桌面单侧栏集中编辑（居中 `680pt` + 顶部 `30pt` NSH 胶囊 `Tabs`，零双侧栏） | **严禁 5-Tab 横向挤压条！** 配置编辑器作为 `NavStack` 二级页（顶栏 `取消`/`保存`），首页以无边框分组展示核心项，高阶项折叠为 `›` 钻取行逐级推入专注 `NavPage` |
| **弹层与选择器** | 偏好设置用独立 `760×560pt` 子窗；菜单/选择器用定制 NSH `Select`/`Menu`（严禁裸浏览器原生下拉箭头） | 全量选择器、新建/导入、分享二维码、对象 `⋯` 操作统一使用自底向上滑出的 **`Sheet`**（`16pt` 顶双角 + `36×4pt` `grabber` + `320ms / damping 0.9` 弹簧 + 安全区） |

#### 2.6.3 开关、复选框、单选与异步启停交互规范（Switch / Checkbox / Radio & Async Toggle Matrix）

> **源码依据**：`nsh-base-0.11.0/src/switch.rs`、`nsh/examples/nsh-gallery-ui/look/{switch.ts,switch-geometry.ts,choice.tsx}`、`finishes.json` 与 `design-guides.md`（"Forms and settings" / "Feedback reflects reality"）。

##### A. 控件语义选型矩阵（严禁混用）

NSH `switch.rs` 明确界定：`Switch` 是**立即生效的独立二元开关**；延迟提交表单的独立勾选应优先采用 `Checkbox`；互斥选择必须采用 `Radio` / 单选 `✓` 或分段控件；而当前活动网络的总启停作为 VPN/组网应用的**0.2 秒首眼核心开关**，统一采用锚定于 Hero 顶栏右上角的 **Hero 主连接开关（`MasterSwitch`）**。

| 控件类型 | 语义契约 | EasyTier 法定适用场景 | 明确禁止的误用 |
|---|---|---|---|
| **`Hero Master Switch`（主连接开关）** | 醒目异步电源总开关，**固定锚定于 Hero 顶栏右上角**（紧邻网络名），**ON 态统一采用 NSH 草绿 `primary` + 橄榄描边 `primary-border` + 纯白 `knobOn`**，已连接时 Hero 叠柔和 `hero-aura`，含诚实 `aria-busy` 过渡态 | **三端（Desktop / Tablet / Phone）Hero 连接卡唯一权威启停控制**（`已连接` / `已断开` / `授权中…` / `连接中…` / `断开中…`） | ❌ 禁止埋藏在 Hero 底部；❌ 禁止在主开关使用与草绿主题冲突的深青绿；❌ 不可 0ms 假跳变 |
| **`Switch`（常规即时开关）** | 独立布尔项，拨动即刻生效，**无需另点“保存”** | **设置页**（实况窗、自动重连、开机自启、关闭到托盘、隐藏 Dock、隐私防窥）、**应用分流**单应用开关、**分享弹窗**「剥离本机敏感字段」、**桌面托盘**多实例快切；*(Phone 配置编辑分组行按 iOS/HarmonyOS 习惯可用 `Switch`，但顶栏必须清晰标明草稿未保存态并由右上 `保存` 统一提交)* | ❌ 禁止用于 **HarmonyOS 单隧道互斥网络列表**；❌ 禁止在 Desktop/Tablet 总览同屏放置 2–3 套开关与 Hero 互相竞争 |
| **`Checkbox`（复选框）** | 独立布尔选项，适用于**需点「保存配置」才生效的延迟提交表单** | **Desktop & Tablet 配置编辑器**的全部独立正向选项（启用 Noise 安全模式、启用 DHCP、启用 IPv6 / DHCPv6 / Magic DNS、手动覆盖路由、启用 WG VPN 入口、启用本地 SOCKS5、启用端到端加密、延迟优先、允许 P2P / KCP / QUIC / UDP FEC / 中继 / TUN、启用 ACL） | 不可用于需立即生效的系统设置 |
| **`Radio` / 单选勾选（`✓`）** | 互斥多选一（选中 A 必然取消 B） | **Phone 与 HarmonyOS 单隧道模式下的 `我的网络` 列表**（单选激活/查看配置）、Desktop 引擎运行模式、认证方式、主题/语言/日志级别选择器 | ❌ 严禁拆成多个独立 `Switch` 让用户误以为可同时开启 |

##### B. 单一权威连接控制与 Hero 顶栏焦点布局（消除同屏重复开关与视觉杂乱）

- **Hero 顶栏右上主开关（三端统一 0.2s 首眼焦点）**：
  - 始终置于 Hero 头部最右上角、与左侧网络名称水平对齐，绝不再埋在图表或参数下方；
  - 开关左侧紧邻清晰状态文案（`已连接` / `已断开` / `连接中…` / `断开中…`），**ON 态统一采用 NSH 草绿 `var(--primary)` + 橄榄描边 `var(--primary-border)` + 纯白 `knobOn` 圆钮**，已连接时 Hero 顶右叠柔和 `hero-aura`（翡翠绿 `var(--status-connected)` 仅收敛于状态点与 `P2P` 延迟徽标），OFF 态采用冷静中性内凹轨，过渡态锁死 `aria-busy="true"` 并显示柔和脉冲/微旋指示器。
- **Desktop（`1360×840`）**：
  - 全高 `232pt` 侧栏 + 右区无边框 `44pt` 拖拽条；主工作区仅保留 **2 个通透 C 端区块**：① `16pt` 柔微边 `Hero` 连接卡（顶栏右置 **`44×24pt` 草绿 `MasterSwitch`** + 至多 1 枚安静 `编辑` 按钮 + `⋯` 更多菜单；点按复制 IP 胶囊 + 内联速率/可点节点路由摘要；无边框 `100pt` 实时波形图；底部折叠 `连接详情 ▾`）+ ② 外置 `SectionHead`（`活跃节点`）与柔微边 4–5 行节点速览；彻底移除 5 列 B2B 指标框与底部网络开关网格；
  - 左侧全高侧栏网络列表以实时状态点（`●`/`◌`/`○`）切换右侧检视对象，多实例模式下仅通过悬停/选中安静 `24×24pt` `ghost` 播放/停止图标（`stopPropagation()`）与 Hero 同步。
- **Phone（`390×844`）与 HarmonyOS 单隧道模式**：
  - 首页仅保留「① **100% 无边框 `20pt` Hero 卡**（右上轻柔 `hero-aura` + **`52×30pt` 草绿 `MasterSwitch`** + 点按复制虚拟 IP 胶囊 + 简洁两栏实时速率 `↓/↑` + 底部 `连接详情 · 6 节点 · 2 路由 ›` —— **折线图移入推入的 `连接详情` 二级 `NavPage`**，保证首页呼吸感）+ ② 外置标题 + **无边框 `20pt` `我的网络`** 单选分组列表（`56pt` 干净行：状态点 + 网络名 + 副信息 + 单枚 `accent-ink` `✓`，**严禁整行泥泞绿底**）」；
  - 空闲时点其他配置行立即切换 Hero 检视对象；运行态点其他配置行触发平滑“停旧 → 切换 → 启动”流程（若旧网络开启 Exit Node / WG 入口 / 端口转发则弹底部确认 `Sheet`）。
- **Tablet / Foldable**：
  - 全高 `72pt` 图标轨 + 左栏干净配置列表与 `+ 新建`（HarmonyOS 单隧道用单选 `✓` 行，Desktop 多实例用状态点 + 安静同步行内图标启停）；右栏同柔微边连接卡（顶栏右上 **`48×28pt` 草绿 `MasterSwitch`** + 折叠 `连接详情 ▾`）+ 外置 `SectionHead` 紧凑 3 行 `活跃节点` 速览。

##### C. 异步过渡诚实性、只读锁定与依赖联动规则

1. **诚实异步过渡（Busy / Pending 态）**：连接（`authorizing` → `connecting` → `connected`）与断开（`disconnecting` → `disconnected`）均须经过真实过渡阶段（原型模拟约 `450–650ms`），期间所有对应连接控件同步锁定（`aria-busy="true"`、`disabled` 防双击与并发竞态、展示旋转指示器或柔和过渡态），**绝不 0ms 瞬断或假报开启**；授权拒绝或启动失败时自动回滚至原态并弹出错误提示。
2. **`${ENV}` 只读配置边界**：`readOnlyEnv == true` 时，配置编辑器内所有输入框、复选框、开关全部锁定禁用（显性 `opacity: 0.4` + `aria-disabled="true"`）；但 **Hero / 侧栏 / 托盘的运行启停控制保持可用**（运行时生命周期控制 ≠ 篡改只读配置）。
3. **依赖项联动**：`dhcp == true` 禁用静态 IPv4/前缀输入；`enableIpv6 == false` 禁用 `dhcpv6` 与 IPv6 地址输入；`enableEncryption == false` 禁用加密算法选择；`vpnPortalEnabled` / `socks5Enabled` / `aclEnabled` 关闭时禁用或收起其子配置项。

##### D. NSH `Switch` & `Checkbox` 精确几何、材质物理与无障碍规范

- **精确几何公式（`switch-geometry.ts`）**：`knobTravel = width - 2 * (border + inset) - knob`
  - **Hero Master Switch（主连接开关）**：
    - Desktop：`44 × 24 pt`（`border: 1`, `inset: 1`, `knob: 20`, `travel: 20pt`）；
    - Tablet / Foldable：`48 × 28 pt`（`border: 1`, `inset: 1`, `knob: 24`, `travel: 20pt`，纵向 `hitSlop: 8pt` → `44pt` 触控热区）；
    - Phone：`52 × 30 pt`（`border: 1`, `inset: 1`, `knob: 26`, `travel: 22pt`，纵向 `hitSlop: 7pt` → `44pt` 触控热区）；
    - ON 轨道统一采用 **NSH 草绿 `var(--primary)`（`#c6ef6a` 浅 / `#c4ec6a` 深）** + 橄榄绿边 `var(--primary-border)`（`#9cc43a` / `#8db536`）+ 顶沿微亮 + 纯白圆钮 `knobOn`（橄榄绿描边）；已连接态 Hero 卡片右上叠加轻柔 `hero-aura` 径向柔光；OFF 轨道冷静中性内凹；过渡态 `aria-busy="true"` 显示柔和过渡脉冲与旋环。
  - **常规 Switch — Desktop / Pointer**：`28 × 16 pt`（`border: 1`, `inset: 1`, `knob: 12`, `travel: 12pt`）；托盘紧凑 `26 × 15 pt`（`knob: 11`, `travel: 11pt`）；
  - **常规 Switch — Touch（Phone / Tablet）**：标准独立/设置项 `38 × 22 pt`（`knob: 18`, `travel: 16pt`；或 NSH 原生 `42 × 24 pt`, `knob: 20`, `travel: 18pt`），行内紧凑 `34 × 20 pt`（`knob: 16`, `travel: 14pt`）；
  - **NSH `Checkbox` / `Radio`（`choice.tsx`）**：Desktop `16 × 16 pt`（圆角 `5px` / 勾选 `12pt`），Touch `20–22 pt`（圆角 `6–7px` / 勾选 `15pt`），整行按压时框体微缩 `group-active:scale-90`（`150ms ease-out`）；选中态亮起 **NSH 草绿 `var(--primary)`** + 橄榄绿边 `var(--primary-border)` + 深橄榄黑 `var(--primary-foreground)`（`#13160c`）粗笔锋 `✓` 或圆点。
- **必须齐全的 7 态视觉与物理反馈（修复样式缺失）**：
  - **Rest (OFF)**：内凹轨道 `inset 0 1px 1px rgba(10,15,25,0.05)`（深色 `rgba(0,0,0,0.35)`）+ 清晰 `1px` 轨道边（浅 `#cacbcd` / 深 `#292c32`）；圆钮带 `1px` 细边与微底影（浅色纯白 `#ffffff`，深色微冷灰 `#9a9da3` 渐变，对齐 `finishes.json` `knob`）；
  - **Rest (ON — 常规 Switch)**：**NSH 草绿 `var(--primary)`**（浅 `#cdf47c → #c4ed68` / 深 `#c3ea6c → #b4dc58`）+ 橄榄绿 `1px` 边 **`var(--primary-border)`**（浅 `#9cc43a` / 深 `#8db536`）+ 顶沿微亮；圆钮采用 **`knobOn`** 材质（纯白 `#ffffff` + 橄榄绿描边 `#8fb536` / `#8db536`，在草绿轨道上轮廓锐利可辨）；
  - **Hover**：轨道边框与表面微提亮；
  - **Active（NSH 标志性按压伸展 — `switch.rs` L54）**：按住时圆钮沿行进方向微伸展（OFF 向右 `origin-left`，ON 向左 `origin-right`，`scale-x-[1.18]` 或宽 `+2px`，`150ms ease-out`，`reduce_motion` 关闭）；
  - **Focus-Visible**：`border-color: var(--ring)` + 柔和 `3px` `ring/22%` 外晕（`outline: none`）；
  - **Disabled**：统一 **`opacity: 0.4`**，取消 Hover/Active 反馈；
  - **Busy / Pending**：`aria-busy="true"` + 禁用交互 + 过渡态脉冲轨或内联旋转环。
- **整行可点、防冒泡与防 `hitSlop` 越界（`switch.ts` L74）**：
  - 带标签的开关行与复选行须支持**整行/标签点击触发**（排除 `?` 帮助按钮并 `stopPropagation()`）；
  - **`hitSlop` 仅施加于独立无标签开关**；当开关位于 `>= 44pt` 可点设置行内时，**严禁再给开关加越界 `hitSlop`**（否则相邻行的 `hitSlop` 会互相遮挡抢点）；
  - 全部控件必须携带完整语义属性（`role="switch"` / `role="checkbox"` / `role="radio"`、`aria-checked`、`aria-disabled`、`aria-busy`、`aria-label`/`aria-labelledby`），原生支持键盘 `Space` 与 `Enter` 激活且不触发页面误滚动。

#### 2.6.4 NSH 弹层与浮层规范（Dialog / AlertDialog / Sheet / Popover & Menu / Command / Toast）

> **源码依据**：`nsh/examples/nsh-gallery-ui/{popup.tsx,finishes.json,look/overlay.ts,look/menu.tsx}`、`design-guides.md`（"Surfaces and elevation" / "Feedback and overlays" / "Buttons and confirmation dialogs"）与 `nsh-base-0.11.0/src/sheet.rs`。

**统一材质与层级法则**：所有浮层/弹层统一消费 `var(--popover)` 表面 + `1px solid var(--border)` 边界 + NSH 分层柔和浮影（浅色 `0 1px 0 rgba(0,0,0,0.06), 0 12px 28px -8px rgba(15,23,42,0.16)`；深色 `0 1px 0 rgba(0,0,0,0.40), 0 16px 32px -10px rgba(0,0,0,0.55)`），模态浮层背后使用单一 `var(--scrim)` 幕布；**严禁叠加多层浮层**，按 `Esc` / 遮罩点击 / Android·OHOS 返回键依次关闭最顶层并**将键盘焦点恢复至触发控件**。

| 弹层族 | 精确宽度与圆角（共心几何） | 结构解剖与内部间距 | 动效与平台适配（含减弱动态效果） |
|---|---|---|---|
| **`Dialog` / `AlertDialog`** *(桌面 / 平板居中；手机自动转为 Bottom `Sheet`)* | 决策分级宽度（**严禁所有弹窗一刀切 `540px`**）：<br>• **短确认 / 轻量表单**：**`380–400px`**（删除确认、隧道切换确认、添加 WG 客户端）<br>• **中等工作流**：**`480–540px`**（新建/导入、分享 QR/URI）<br>• 圆角：**`12px`**（`radius-card`）；`max-width: calc(100% - 28px)` | 严格 3 段式：<br>• **Header**：`12px 16px` 内边距，`15–16px semibold` 标题 + 可选 `12.5px muted` 副标 + 右上 **`24×24px` `ghost` `×`** 关闭钮 + `1px surface-line` 底线<br>• **Body**：`16px` 内边距、`12px` 垂直间距、超长独立滚动<br>• **Footer**：`1px surface-line` 顶线、`10px 16px` 内边距、右对齐 **`Cancel`（抬升中性 `default`）在左 + 唯一 `Commit`（`primary` 或实心 `destructive`）在右**（桌面 `28px` 按钮；用精确动词如「删除」「切换隧道」，不用「确认删除」） | 桌面 `150ms cubic-bezier(0.16, 1, 0.3, 1)`（`opacity 0→1, scale 0.96→1`）；须带 `role="dialog" aria-modal="true" aria-labelledby`；`prefers-reduced-motion: reduce` 降级 `0ms`；**HarmonyOS 破坏性确认统一使用样式化 `Dialog` / 红色项 Bottom `Sheet`**（规避原生 `showAlertDialog` 无红钮限制） |
| **Bottom `Sheet` & Action `Sheet`** *(Phone 全量弹层载体)* | 贴底全宽（`max-height: 86–88%`）；顶部双角 **`16px`**（`radius-sheet`），无底圆角；顶部居中 **`36×4px`** `grabber` 拖拽条（`bg: var(--input)`）；侧边 `Sheet`（Tablet 检查器）宽 `360px`、内角 `16px` | • **常规 Sheet**（选择器、新建/导入、分享 QR、添加 WG、切换/删除确认）：`grabber` + 简洁头 + `16px` 侧边距内容 + 底部安全区 `max(16px, env(safe-area-inset-bottom))`<br>• **Action Sheet**（Hero `⋯` 更多操作）：分组操作行高 **`46px`**（`menu.tsx` 触屏标准，`1px` 内缩发丝线，破坏项 `status-error` 红字）+ 底部独立间距分离的 **全宽 `取消` 行**（无需多余标题栏 `×` 按钮） | `280–320ms cubic-bezier(0.22, 1, 0.36, 1)`（原生 `nsh-base` `Sheet` 弹簧 `320ms / damping 0.9`）；支持下滑、点遮罩与系统返回关闭；软键盘弹出时自动顶升至键盘上方 |
| **`Menu` & `Popover`** *(Hero `⋯` 菜单、`?` 帮助浮层、OS 托盘面板)* | • **`Menu`**：最小宽 `188–200px`，外框圆角 **`10px`**（`radius`）+ **`4px`（`p-1`）内框** → 菜单行圆角 **`6px`**（`10 - 4 = 6px` 严格共心）<br>• **OS 系统托盘面板**：仅从 OS 菜单栏图标弹出（宽 **`268px`**，圆角 `10px`，**严禁在应用窗口顶栏伪造托盘按钮**）<br>• **`?` 帮助 `Popover`**：`max-width: 260px`，圆角 `10px`，内边距 `10px 12px` | • **桌面菜单行**：高 **`26–28px`**、`px 8px`、`gap 8px`、`13px` 字号（`weight 400/500`）、`14px` `muted` 图标、右端 `11.5px text-faint` 快捷键；Hover / 键盘焦点均用 `var(--accent)`；分组分割线 `1px surface-line`（`my: 4px, mx: 4px`）；破坏项 `var(--status-error)`<br>• **视口防裁切（Viewport Clamping）**：所有锚定 `Menu`/`Popover` 自动向视口内夹紧，严禁溢出裁切 | NSH `PopIn`：`150ms cubic-bezier(0.16, 1, 0.3, 1)`（`opacity 0→1, scale 0.96→1, translateY -4px→0`）；菜单支持 `↑`/`↓`/`Enter`/`Esc` 键盘漫游；打开态触发按钮保持 `selected` 视觉反馈 |
| **`Command` 面板** *(`Cmd/Ctrl+K`)* | 宽 **`520px`**（居中上三分之一 `margin-top: 64–72px`），圆角 **`12px`**（`radius-card`） | • **顶部搜索栏**：无边框 **`42px`** 输入行 + `15px` 搜索图标 + 右侧 `ESC` 键帽 + `1px border` 底线<br>• **分组结果列表**：`4px` 内边距、分组眉标（`网络`/`节点`/`操作`，`11px semibold text-faint`）、行高 **`30px`**、共心 **`6px`** 圆角、活跃行 `var(--accent)`<br>• **底部提示条**：`28px` 极简栏（`↑↓ 选择 · ↵ 执行 · Esc 关闭`） | `150ms` `scaleIn` 入场；实时键盘 `↑`/`↓` 漫游（自动滚入视口）+ `Enter` 执行 + `Esc` 关闭 |
| **`Toast` (`ToastStack`)** | `min-height: 34px`、`max-width: 320px`、圆角 **`8px`**（`radius-inset`）、内边距 `7px 12px` | `var(--popover)` + `1px solid var(--border)` + 浮影 + `14px` 语义状态矢量图标（`check`/`alert`/`info`）+ 单/双行 `12.5px medium` 文案；须设 `role="status" aria-live="polite"` | 桌面右下（避开 `TitleBar`），手机居中悬于 `TabBar` 上方 `12–16px`；`150ms` 淡入微升，自动去重消失 |

#### 2.6.5 NSH 空状态与零数据界面设计文法（Empty-State & Zero-Data Design Grammar）

> **设计依据**：NSH 原则 #1（*Clarity before personality*）、#5（*State must be visible*）与 #7（*Feedback reflects reality*）。零数据界面绝不是“有数据界面的全零截图”，而应当成为清晰、克制、零压迫感且一步直达行动的起点。

##### A. 4 类零数据场景分级（Zero-Data Taxonomy）

| 场景分级 | 触发条件 | 视觉结构与内容策略 | 严禁出现的反面模式 |
|---|---|---|---|
| **Scenario A：首启 / `0` 网络配置** | 首次安装或删除最后一个网络配置（`profiles.len() == 0`） | 平静居中 C 端 Onboarding 画布（Desktop `max-w: 480pt`）：顶部 **`56pt`（Phone `68pt`）圆形草绿柔和光晕徽标**（`bg: primary-tint`, 无硬方框, `accent-ink` 网格图标）+ 暖调主标题（`18–20pt semibold`）+ 1 行精炼副文案 + **仅 1 枚 NSH 草绿 `primary` 主 CTA（`新建网络` / Phone `48pt` 胶囊 `新建或加入网络`）** + 桌面至多 1 枚抬升 `default` 次级钮（`导入配置`）+ 1 组 3 行洁净 Inset Grouped `快速开始` 列表（极简 1 行短副标，严禁截断与入口重复） | ❌ 禁止出现空白 Hero 卡片、平直全零吞吐图、`0 B/s` 指标带、空 `活跃节点` 表格，或同屏重复堆砌 3 按钮 + 3 卡片 + 侧栏 `+ 新建` |
| **Scenario B：已有配置但未连接（Idle）** | 选中网络处于 `disconnected` 且无实时遥测 | Hero 保留顶栏右上 `MasterSwitch`（OFF 态随时可拨），将全零速率与平直图替换为冷静的 **配置就绪摘要（Configuration Ready Summary）**（单行发丝线内嵌：`虚拟 IP: DHCP` · `初始节点: N 个` · `加密: AES-256-GCM` · `模式: 常规`）+ 1 行安静引导文案；下方用单张安静预检卡替代空节点表（提供 `测试初始节点` 与 `编辑配置`） | ❌ 禁止绘制 `0.00 MB/s` 死线图表、全 `0` 指标或空节点表格；❌ 禁止把 `MasterSwitch` 隐藏导致找不到启动入口 |
| **Scenario C：子视图 `0` 数据（Active Empty）** | 已连接但尚无对端节点（首台设备孤岛）、`0` 子网路由、VPN 入口未启用或 `0` 客户端、`0` ACL 规则、`0` 事件/日志 | 居中紧凑 `EmptyState` 面板（`40×40pt` `muted` 或 `primary-tint` 矢量图标 + 明确标题 + 1 句业务原因说明 + 1 个直达解决路径的主 CTA，如 `分享配置 / 二维码`、`前往配置子网代理`、`+ 添加首个客户端`、`运行连通性测试`）；已连接 `0` 远端节点时先保留简洁本机虚拟 IP 摘要再展示邀请引导 | ❌ **严禁渲染仅有孤立表头（orphaned table header）的空 `DataTable`**；❌ 禁止只写“暂无数据”却不提供任何下一步操作 |
| **Scenario D：搜索 / 筛选 `0` 匹配** | 节点搜索、状态芯片过滤或日志关键词/级别过滤后结果集为空 | 单行/紧凑居中回收态（`36×36pt` 搜索矢量图标 + `未找到匹配结果` + 活跃筛选条件简述 + **1 键 `清除筛选条件` 按钮**） | ❌ 禁止混同为“无数据”误导用户重新配置；❌ 禁止让用户手动逐个取消筛选芯片 |

##### B. 视觉比例、色彩约束与动作配额

- **徽标规格**：首启大空态统一采用 **圆形柔和光晕徽标**（Desktop/Tablet `56×56pt` · Phone `68×68pt`，`rounded-full`，`bg: primary-tint` 叠轻柔光晕，**严禁带硬边框的生硬方形图标盒**）；子视图空态统一 `40×40pt`（`radius-inset: 8px`），内部线性矢量图标 `20–24pt` 着色 `var(--accent-ink)` 或 `var(--muted-foreground)`——**全站零 Emoji 占位**。
- **动作配额（Max 1 Grass-Green Primary CTA & Zero Duplicate Entries）**：同一空状态视野内**最多仅允许 1 枚 NSH 草绿 `primary` 主按钮**（桌面至多配 1 枚抬升中性 `导入配置`；空态时隐藏侧栏重复 `+ 新建` 按钮），避免同一路径出现 3–4 个重复入口。
- **快捷起点分组列表（Quick-Start Grouped List）**：统一采用 1 组 3 行洁净 Inset Grouped 列表（Desktop 柔微边 `card-border` / Phone **100% 无边框 `20pt` `mobile-card`** + `0.5px` 内缩发丝线），每行仅含 `18pt` `accent-ink` 矢量图标 + 简短标题 + 精炼 1 行副标（确保 `390pt` 窄屏零 `...` 截断）+ 右端微弱 `›` 箭头；剪贴板检测到配置时仅在「导入配置」行内联呈现轻量 `一键导入` 胶囊，绝不另起第 4 个横幅。

##### C. 三端空态布局与动效契约

| 设备形态 | 空态布局规范 | 过渡与保护机制 |
|---|---|---|
| **Desktop (`1360×840`)** | 左侧全高 `232pt` 侧栏保持极简静谧（空态仅展示一行 `暂无网络`，**隐藏重复的侧栏 `+ 新建` 按钮**）；右侧主画布居中 `max-width: 480pt` 平静引导区：**`56pt` 圆形柔和草绿光晕徽标** + 暖调标题 + 1 行副文案 + **仅 1 枚草绿 `新建网络` + 1 枚抬升 `导入配置`** + **1 组 3 行无繁杂边框的 `快速开始` 分组列表**（严禁同时堆砌 3 按钮 + 3 卡片 + 4th 横幅造成入口重复！） | 从 Idle 拨动草绿 `MasterSwitch` 连通后，Hero 柔和浮现 `hero-aura` 与实时速率/波形图（`150ms ease-out`，`reduce_motion()` 降级 `0ms`）；删除最后 1 个网络时无缝回落首启空态 |
| **Tablet / Foldable (`1024×768` / `820×1024`)** | 保持 Pad 简洁的全高 `72pt` 左侧图标轨与宽敞留白；**折叠屏展开且检测到 `reserved_regions()` `Division` 物理折痕时，左右双半栏贴合铰链**——左半区承载徽标 + 标题 + 主/次 CTA，右半区承载 3 行快捷起点，**零折痕压字/压钮** | 与 `pad_shell` 的 `fold_crease_bounds()` 联动；旋转或折叠收起时无缝切入 Phone 形态 |
| **Phone (`390×844`)** | `mobile-background`（`#f2f2f7` / `#0c0e12`）+ `28pt Bold` 原生大标题（`网络` + 右上圆形 `+`）+ **`68pt` 圆形柔和草绿光晕徽标**（严禁带硬边框的方形图标盒！）+ 温暖精炼标题与 1 行说明 + **触感饱满的 `48pt` 胶囊/大圆角（`14–24pt`）草绿主 CTA `新建或加入网络`** + **100% 无边框 `20pt` `快速开始` 分组列表（3 行极简短副标，严禁出现 `...` 文本截断！）** | 零死卡片、零硬边框、零文本截断；点击任意快捷行直接唤起对应预选页签的 Bottom `Sheet` |

#### 2.6.6 NSH C 端桌面外壳、偏好子窗与单侧栏表单解剖规范（v3 C-Side Desktop Architecture）

> **源码依据**：`nsh/examples/gallery/App.tsx:547–662`、`nsh/examples/gallery/demos/WindowsDemo.tsx:148–159`、`nsh-music/src/shell/desktop.rs:78–156, 595–775`、`nsh-music/src/pages/settings.rs:195–315`、`nsh-gallery-ui/look/{surface.tsx,tabs.tsx,field.tsx,listbox.tsx}` 以及 `design-guides.md`。

**核心原则（Native Consumer Desktop — 彻底告别 B 端 Web 后台）**：EasyTier 桌面端（macOS / Windows / Linux / HarmonyOS 2-in-1）严格对齐 `nsh-music` 与 `nsh/examples/gallery` 的 **C 端原生桌面架构**——**禁止全宽 SaaS 顶部通栏、禁止双侧栏嵌套、禁止硬线框 5 列监控 KPI 网格、禁止在窗口内伪造 OS 托盘按钮、禁止裸露浏览器原生下拉箭头**。

##### A. 桌面主窗外壳（1:1 `nsh-music` & `nsh/examples/gallery`）

- **全高左侧栏（`232pt`, `y=0..bottom` 直贴交通灯下方）**：
  - 顶部留 `44pt` 系统窗控区（`title_bar().left + 16pt`），内置应用标志 + 侧栏折叠钮；
  - 紧接侧栏顶部的 **紧凑集成 `⌘K` 搜索触发框**（`28pt`，不再占据窗口顶部居中 `340pt`）；
  - 3 项安静工作区导航（`网络` / `节点与路由` / `诊断与日志`，仅诊断报错时显极简红点）+ 干净网络实例列表（消费级可读名称 + 状态点 + 悬停静音启停图标）；
  - 侧栏底栏（`1px sidebar-border` 顶线）：左 **`设置 (⌘,)`** 触发按钮（唤起独立偏好子窗）+ 右可点安静引擎状态胶囊。
- **右工作区（从 `y=0` 起步，零全宽通栏）**：
  - 顶置 **无边框 `44pt` 拖拽条**（`bg: background`，`border-bottom: transparent`，**仅在页面向下滚动时渐显 `1px surface-line`**），承载极简页面标题/返回与至多 1–2 个上下文动作（总览/节点页放 `+ 新建`，编辑页放 `TOML 预览` + `保存`，**绝不放假 `[托盘]` 按钮**——系统托盘仅存在于 OS 菜单栏）；
  - **C 端首页主舞台**：顶部 `16pt` 柔微边 `Hero` 卡（已连接时右上轻柔 `hero-aura` + **`44×24pt` 草绿 `MasterSwitch`** + 点按复制 IP 胶囊 + 内联速率/节点路由可点摘要 + 无边框实时波形图 + 底部折叠 `连接详情`——**严禁 5 列竖线 B2B 指标网格**）；下方 `SectionHead`（`活跃节点`）位于卡片**外上方**，下接柔微边扁平列表。

##### B. 桌面设置（`设置` — 独立 macOS 偏好子窗，零双侧栏！）

- **窗口形态（1:1 `nsh-music` `settings_window` & `WindowsDemo` `PreferencesWindow`）**：按下 `⌘,` 或点击侧栏底部 `设置` 后，弹出 **独立 `760×560pt` macOS 偏好子窗**（自带独立交通灯与柔和浮层影；原型单帧中以居中浮窗呈现），内部仅含 **单一 `192pt` 分类侧栏（`通用` / `引擎与服务` / `隐私与备份` / `关于`）+ 右侧居中单列柔微边分组卡片**——**彻底消灭主侧栏 + 设置子侧栏并排的双侧栏噩梦！**
- **控件品质**：2–3 项选择用 NSH `SegmentedControl`，4+ 项下拉统一用**自定义 NSH `Select` 触发器**（`160–196pt` 宽、定制双尖或简洁向下矢量箭头，**严禁裸露浏览器原生 `<select>` 控件**），布尔开关用 `28×16pt` NSH 草绿 `Switch`，分组标题位于卡片外上方，组内行间仅用 `1px` 内缩 `surface-line`。

##### C. 桌面连接配置编辑器（`链接设置页` — 单侧栏 + NSH 胶囊 `Tabs`，零双侧栏！）

- **结构解剖（单侧栏 + 单顶栏）**：保持主窗口简洁单侧栏，右工作区顶部置 **无边框 `44pt` 黏性编辑栏**（左 `‹ 返回` + 网络名 + 改动圆点 | 右按需开关的 **`TOML 预览`** 折叠分屏按钮 + `仅保存` + **NSH 草绿 `保存`**），主体居中 **`max-width: 680pt`**：
  - 顶部使用一条精致的 **`30pt` NSH 胶囊 `Tabs`（`nsh-gallery-ui/look/tabs.tsx`：`基础` / `路由` / `传输` / `转发与 ACL` / `TOML`）** 取代多余的第二根垂直侧栏！
  - 表单主体采用柔微边扁平分组卡片（`SectionHead` 在卡片外上方）+ 水平左右对齐行 + **按语义定宽输入框**（端口/MTU **`88pt`**、定制 NSH `Select` **`160–200pt`**、CIDR **`180pt`**、主机/密钥 **`220pt`**、URI **`280pt`**）+ **`16×16pt` NSH 草绿 `Checkbox`**（延迟提交表单零开关混用）+ 紧凑 **`32pt` 内嵌表格**（初始节点、子网代理、端口转发、ACL 规则）。
  - `TOML 预览` 默认收起，按需从右侧展开 `360–400pt` 分屏。

##### D. 桌面 `节点与路由` 与 `诊断与日志` + 产品文案纯净度硬约束

- **平铺数据面**：`节点与路由` 与 `诊断与日志` 采用单行紧凑 `36pt` 工具栏 + 贴边平铺 `DataTable` / `LogViewer`，严禁卡片套卡片。
- **产品文案纯净度（对齐 `design-guides.md` *"Interface language"*）**：全面清除内部规范/重构/AI 评审术语（严禁出现 `替代旧版令人困惑的…`、`正向语义开关·零双重否定`、`v2.7.2 Schema`、`符合 NSH 规范`），所有文案简短、冷静、以人为本（如 `家庭内网`、`工作室主机`、`启用加密`、`保存`、`删除`）。

### 2.7 图标体系与动效规范

- **图标规范**：`nsh` 核心与 `nsh-base` 不内置图标包。本应用统一建立 `src/ui/icons` 矢量图标注册表：
  - 风格：Lucide 风格线性矢量，`24×24` viewBox，桌面 `16pt` / 移动 `20pt`，线宽 `1.75px`，圆端圆角，通过 `currentColor` 响应语义色（Rust 使用 `<Svg>`/`svg(ImageSrc::svg_markup(...))` 或零 IO `Canvas`/`Painter` 绘制；`nsh/mobile` `TabBar` 使用 `TabIcon::svg` + `selected_icon` 实心态）。
  - **严格禁止在任何 UI 按钮、导航栏、状态胶囊或空状态中使用 Emoji 替代矢量图标**；纯图标按钮必须提供 `accessibilityLabel`（桌面补充 `Tooltip`）。
- **动效规范（`nsh 0.11.0` 原生 UI 线程执行）**：
  - 状态色/边框/按钮按压微缩：`150ms` `ease-out`（常规按钮 `active:scale-[0.97]`，纯图标按钮 `active:scale-[0.92]`）；
  - `TitleBar` 窗控让位：`180ms` `ease-out`（`nsh-base` 内置）；
  - `Sheet` 档位吸附：`Spring` `320ms`、`damping_ratio = 0.9`（无多余回弹）；
  - 网络卡片 ↔ Hero 详情切换：利用 `0.11.0` 新增 `SharedResize::Layout` 共享元素布局过渡；
  - `connecting` / `reconnecting` 状态点：柔和呼吸脉冲（`animate-pulse`）或细环旋转（`animate-spin`），稳定态完全静止；
  - **减弱动态效果强制遵从**：所有动画受 `reduce_motion()` / `motion-reduce:` 控制，开启时立即降级为 `0ms` 切换或极短不透明度淡入。
- **声音规范**：默认保持静默（网络工具不打扰用户工作流）；若后续引入可选提示音，仅在连接成功/意外断线完成态触发单次低音量反馈。

---

## 三、EasyTier 全量界面 → `nsh 0.11.0` 组件映射目录

### 3.1 领域界面与 `nsh 0.11.0` 原生能力映射总表

| EasyTier 功能模块 / 界面元素 | 对应 `nsh 0.11.0` 原生基础件 | 层级 / 模块 | 关键 Props 与三端自适应行为 |
|---|---|---|---|
| **多窗口与桌面顶栏** | `desktop::window()` + `TitleBar` | `nsh/desktop` + `nsh/base` | Window Model v2（`id("main")`, `titleBar: { style: "hidden" }`）；`TitleBar` 自动处理 macOS 交通灯、Win 窗控、GTK 及 HarmonyOS `2in1` 窗控避让 |
| **三端主导航外壳** | `SplitView`（宽/中屏）+ `NavStack`/`NavPage`（全端）+ `TabBar`（手机） | `nsh/base` + `nsh/mobile` | `SplitView`（`sidebarWidth: { min: 200, ideal: 232, max: 300 }`，Desktop 全高 `y=0..底` 贴交通灯下方）在 iPadOS 为原生 `UISplitViewController`，其余平台为可调 `DockArea`，`<600pt` 自动折叠且保留页面栈；手机端 `TabBar` 为毛玻璃原生 `UITabBar` / HarmonyOS `NativeTabBar`（无厚重椭圆背景胶囊） |
| **桌面常驻系统托盘** | `desktop::tray()` + `Menu` | `nsh/desktop` | `icon`（随 6 态切换状态点 SVG）、`tooltip`（macOS 注意遵循已知回归策略可降级静态标题）、`menu`（实时网络快切列表 + 显示主窗口 + 退出）；HarmonyOS `2in1` 自动桥接 `HmsTrayProvider` (`@hms.pcService.statusBarManager`) |
| **桌面开机自启** | `LoginItem` | `nsh/desktop` | 与系统 Service/Daemon 模式配合，管理开机自动启动 |
| **全局命令面板 (`Cmd/Ctrl+K`)** | `Command` + `Dialog` | `nsh/base` | 30 个 Props：快速搜索/切换网络、跳转 Peer、执行诊断工具、切换深浅色 |
| **网络总览：实时 RX/TX 吞吐图** | `Plot` + `Area` + `Line` + `Grid` + `PlotAxis` | `nsh/base/plot` (`feature = "plot"`) | Rust 原生绘制零 JS 帧开销；双序列绑定 `traffic-rx` / `traffic-tx`；Desktop/Tablet 嵌入 Hero 底部（`100pt` 无边框波形图）支持悬停十字线；Phone 收纳至推入的 `连接详情` `NavPage` 支持触屏横滑 Scrub，保持首页清爽 |
| **节点与路由：Peer 列表（桌面）** | `DataTable` | `nsh/base` | 37 个 Props：虚拟化支持海量节点、列宽拖拽/排序、固定表头、`32pt` 行高、`tabular-nums` 对齐延迟/丢包/吞吐、键盘上下漫游与右键 `ContextMenu` |
| **节点与路由：Peer 列表（手机/平板）** | `List` + 自定义 `PeerCard` | `nsh-core` + `src/ui/` | 虚拟化 `List`（`ReadonlyListSource`）渲染单列（Phone）或双列（Tablet）卡片，彻底解决官方 GUI 10 列表格在窄屏溢出的痛点 |
| **节点与路由：4 子页签** | `Tabs` + `Tab` | `nsh/base` | `节点 Peers` · `子网路由 Subnet Routes` · `VPN 入口 WireGuard` · `连接器与策略`；内置滑动指示器 `indicatorClass` |
| **Peer 详情 / 路由检查器** | `Sheet`（Phone/Tablet） / `ResizablePanelGroup`（Desktop） | `nsh/base` | Phone 底部多档 `Sheet`（`detents: ["medium", "large"]` + `grabber`）；Tablet 右侧 `360pt` `Sheet`；Desktop 右侧 `380pt` 可调面板 |
| **配置编辑器：5 区块切换** | `Tabs` + `Scroll` + `Accordion` / `Collapsible` | `nsh/base` + `nsh-core` | `基础` / `网络与路由` / `传输与高级` / `端口转发与 ACL` / `TOML 源码`；高级开关组支持 `Collapsible` 渐进披露 |
| **配置编辑器：表单控件** | `Input`、`Checkbox`、`Switch`、`Select`、`Combobox`、`NumberInput`、`RadioGroup`、`ToggleGroup` | `nsh/base` | 桌面/平板延迟保存表单用正向语义 `Checkbox`，手机分组表单可用 `Switch`（顶栏显性草稿态）；`Select` 桌面弹出/手机底部 Sheet（支持搜索，适合加密算法/压缩算法/公共节点选择）；`NumberInput` 用于 MTU/端口/并发数 |
| **配置编辑器：触屏友好 `?` 帮助说明** | `Popover`（点击触发，替代悬停 Tooltip） | `nsh/base` | **修复官方 GUI #2115 痛点**：桌面与触屏均通过点击触发 `Popover` 解释 `use_smoltcp` / `latency_first` / CIDR 映射等专业参数，外点/Esc/返回自动关闭 |
| **配置编辑器：TOML 源码编辑与对比** | `Editor` + `DiffView` | `nsh/base` (`feature = "editor"`) | `ropey` 支撑 + `syntect` 高亮（消费 `theme.json` `syntax` 8 色）、行号、搜索、折叠、只读环境变量提示；`DiffView` 可用于导入覆盖前差异预览 |
| **配置导入 / 导出 / 分享** | `FileDialog` + `Sheet` + `Clipboard` + `nsh-extra` (`camera` / `share`) | `nsh-core` + `nsh/base` + `nsh-extra` | `0.11.0` 统一 `FileDialog` 选择/保存 `.toml`；`Clipboard` 自动嗅探 TOML / `easytier://` URI / CLI 参数；`nsh-extra::share` 调起系统分享；`nsh-extra::camera` 或鸿蒙 ScanKit 扫码 |
| **WireGuard VPN 入口 & 配置分享二维码** | `Canvas` / `Svg` + `Dialog` / `Sheet` | `nsh-core` + `src/ui/` | Rust 端生成二维码矩阵经 `Svg` 或 `Canvas` 矢量渲染（任意 DPI 锐利清晰，高对比白底安全静区） |
| **诊断与日志：事件流 & 统一日志控制台** | `List` + `Input` + `ToggleGroup` + `Collapsible` | `nsh-core` + `nsh/base` | 23 类人性化事件用 `List` + `Collapsible`（默认摘要、按需展开原始 JSON）；统一核心/扩展/应用日志流用虚拟化 `List` + 关键词搜索 + 级别筛选胶囊（`ERROR/WARN/INFO/DEBUG/TRACE`）+ 暂停跟随 + 脱敏导出 |
| **设置：快捷键录制** | `ShortcutInput` (**`0.11.0` 新增**) | `nsh/base` | 捕获全局快捷组合键（`KeyCapture::All`，录制时自动暂停应用 `keymap`，自动格式化为 `⌘⇧E` / `Ctrl+Shift+E`） |
| **通知、反馈与破坏性确认** | `ToastStack` / `ToastManager`、`AlertDialog`、`Dialog`、`Progress` | `nsh/base` | 异步轻提示用 `ToastStack`（去重、支持滑动关闭）；常规通知确认可用 `AlertDialog`；**高危破坏性确认（删除网络/清空日志）优先用自定义 `Dialog`**（见下方 HarmonyOS 约束说明） |
| **应用自更新（桌面）** | `nsh-updater`（`Config` / `Manifest` / `delta` 引擎）+ `nsh-core`（`UpdaterHost`）+ `nsh-base`（`updater_prompt` / `promptForUpdate`，内置 `TextView`） | `nsh-updater` + `nsh-core` + `nsh/base`（TSX：`nsh/updater`） | `0.11.0` 原生增量 Delta 更新引擎 + 桌面 Sparkle 风格内置更新弹窗（`TextView` 渲染 Markdown 更新日志） |

### 3.2 必须优先构建的应用自有 `src/ui/` 组件清单（Layer 3）

`nsh-base` 不包含视觉外观，也不提供纯展示类容器。进入编码阶段后，**必须先在 `src/ui/` 完整落地以下样式化组件库，再拼装 5 个业务页面**：

| 组件名 | 底层基座 | 变体 / 尺寸 / 必选状态 |
|---|---|---|
| `AppButton` | `nsh_base::Button` | 6 变体：`primary` / `default`（抬升中性）/ `outline` / `ghost` / `danger`（柔和红底 + 32% 边框）/ `destructive`（实心红，仅限确认弹层）+ `icon`；桌面尺寸 `xs(22)` / `sm(24)` / `md(28,默认)` / `lg(32–34)` / `icon(28; 工具栏24)`；触屏视觉 `sm(32)` / `md(36)` / `lg(40)` / `icon(32–34)` + `hitSlop` 补足 `>= 44×44pt`；`font-weight: 500`、`active:scale-[0.97]`、禁用 `opacity: 0.4`、完整 9 态含 `busy` 防重复提交 |
| `FormField` | `View` + `Text` + `HelpPopover` | 统一标签、桌面 `?` 点击帮助 `Popover` / 手机分组底部说明（Section Footer Caption）、控件插槽、内联错误提示（`status-error` + 图标）与 `aria-invalid` / `accessibility_described_by` 关联 |
| `AppInput` / `AppNumberInput` | `nsh_core::Input` / `nsh_base::NumberInput` | 桌面高 `28–30pt`、触屏 `36–38pt`；支持前缀/后缀、密钥遮掩切换（配合隐私防窥）、清空按钮、`focus-visible` 柔和 `ring` 外晕与 `aria-invalid:` 红框 |
| `AppSwitch` / `MasterSwitch` / `AppCheckbox` / `AppRadio` / `AppSelect` | `nsh_base::{Switch, Checkbox, RadioGroup, Select}` | `MasterSwitch`（Hero 右上总连接开关：Desktop `44×24pt` / Tablet `48×28pt` / Phone `52×30pt` + 纵向 `hitSlop 7–8pt`，**ON 轨道统一采用 NSH 草绿 `primary` + `primary-border` + 纯白 `knobOn`**，已连接 Hero 叠 `hero-aura`，含 `aria-busy` 过渡态）；`AppSwitch` 桌面 `28×16pt` / 触屏 `38×22pt` & `34×20pt`（7 态含按压圆钮伸展、`opacity: 0.4` 禁用与 `busy` 态，仅用于即时生效设置）；`AppCheckbox` 桌面 `16×16pt` / 平板 `20×20pt`（草绿选中，配置编辑器延迟保存布尔项，全正向语义）；`AppRadio` / 单选 `✓`（Phone/HarmonyOS 单隧道互斥网络选择）；`AppSelect` 桌面定制 NSH 下拉触发器+弹层 / 手机底部 `Sheet` 选择器 |
| `Card` / `InsetPanel` | `View` | Desktop/Pad `Card`：`bg-card border border-(--card-border)`（极轻 `rgba 7%` 柔边，**无阴影**，Hero 用 `radius-hero: 16px`，常规分组用 `radius-card: 12px`，`SectionHead` 置于卡片外上方）；Phone `MobileCard`：**100% 无外边框** `bg-(--mobile-card) rounded-(--radius-mobile-card)`（`20px` 连续圆角，组内仅 `0.5px` 内缩 `surface-line`）；`InsetPanel`：`bg-surface-inset border border-surface-line rounded-(--radius-inset)` |
| `StatusPill` / `StatusDot` / `Badge` | `View` + `Text` | `StatusPill`（图标/圆点 + 文案 + `status-*-tint` 底色 + `status-*` 前景）；普通分类标签默认用中性 `bg-muted text-muted-foreground` |
| `AlertBanner` | `View` + `Text` + `AppButton` | 用于运行态 `stale` / `reconnecting` / `error`、只读 `${ENV}` TOML 提示、HarmonyOS 单隧道提示；左色条或 `status-*-tint` + 清晰恢复按钮 |
| `StatTile` | `View` + `Text` | 紧凑键值指标块（`text-xs text-muted-foreground` 标签 + `font-mono tabular-nums` 数值），用于桌面/平板延迟、丢包、RX/TX、节点数（手机端改用原生分组钻取行） |
| `SegmentedControl` | `nsh_base::ToggleGroup` | 桌面外轨 `28–30pt`（选项 `24–26pt`）、触屏外轨 `34pt`（选项 `30pt` + `hitSlop 7pt`）；共享 `bg-surface-inset p-0.5 rounded-(--radius-inset)` 凹槽轨道与 `bg-surface-raised rounded-(--radius-control)` 抬升滑块，端角共心 |
| `AppSidebar` / `NavRail` / `AppBottomBar` | `View` + `nsh_base::Button` / `nsh_mobile::TabBar` | Desktop 全高 `232pt` 侧栏（`y=0..底`，内置 `⌘K` 与底栏 `设置`）、Pad `72pt` 图标轨、Phone 毛玻璃 `TabBar`（`glass-surface` + `blur(24px)` + `accent-ink` 激活色，严禁笨重椭圆背景胶囊），含状态角标、可折叠动画与安全区适配 |
| `EmptyState` / `Spinner` / `Skeleton` | `View` + `Svg` | `EmptyState` 含图标、单句说明与直接主 CTA；`Spinner` 用边框圆环 + `animate-spin`；`Skeleton` 用 `bg-muted animate-pulse`（仅真实异步等待时显示） |
| `Divider` | `View` | `1 / pixel_ratio()` 细线，`bg-surface-line` |
| `LogViewer` / `QrCodeView` / `NetworkChart` | `List` / `Svg` or `Canvas` / `nsh/base/plot` | EasyTier 领域复合组件：可搜可滤日志流、零模糊矢量二维码、双序列 RX/TX 实时面积折线图 |

### 3.3 HarmonyOS 平台差异对组件与交互的约束（已源码验证）

1. **`AlertDialog` 缺少破坏性红色按钮角色**：`nsh-platform-harmonyos/docs/architecture.md` 明确记录 ArkUI 原生 `showAlertDialog` / `showActionSheet` 不支持红色 destructive 按钮样式且无法由代码主动关闭。**设计决策**：普通确认可用 `AlertDialog`，但**删除网络配置、撤销密钥、重置全部设置等高危破坏性操作统一使用应用自有样式的 `Dialog`**，保证全平台一致的红色警示与焦点/返回键可控。
2. **单一活动 `vpn-tun` 槽位约束**：HarmonyOS 仅允许同时激活一条系统 VPN 隧道（Desktop 可多实例并行）。设计中通过 `platform_name() == "harmonyos"`（及移动端单 TUN 策略）在网络列表显性标注“单隧道槽位”，点击未运行配置启动时触发平滑“停旧启新”切换，绝不抛出底层 `another_runtime_is_active` 错误。
3. **无 Raw/ICMP Socket 权限**：HarmonyOS 沙箱禁止 ICMP `ping` 与 `faketcp`，诊断工具页在 HarmonyOS 下自动默认 TCP / HTTP / Magic DNS 探测，并对 `faketcp` 选项给出明确平台不可用标注。
4. **折叠屏折痕与自由窗口**：`nsh-platform-harmonyos` 通过 `display.getCurrentFoldCreaseRegion()` 与 `foldStatusChange` 实时上报 `reserved_regions()`（`Division` 类型），Tablet/Foldable 布局需读取该区域保证分栏分割线避开物理折痕。

---

## 四、`nsh 0.11.0` 实现验证报告与编码前用户确认清单

### 4.1 本地环境与发布版本核验状态

| 检查项 | 实测结果 | 路径 / 证据 | 行动建议 |
|---|---|---|---|
| **NSH `0.11.0` 官方发布** | **已正式发布**（`nsh 0.11.0 (02c8f4f)`，2026-12，相对 `0.10.1` 含 689 项变更，Rust `edition = "2024"`，MSRV `1.97`） | `crates.io` (`nsh-core`/`nsh-base`/`nsh-extra` `0.11.0`)、`nsh.dev`、`github.com/longbridge/nsh/releases` | 可直接以 `0.11.0` 作为唯一目标基线 |
| **本机 `nsh` CLI** | `$PATH` 中未安装 `nsh`，但 **`0.11.0` macOS arm64 可执行文件已下载就绪** | `../nsh-platform-harmonyos/.nsh/v011/nsh/nsh/bin/nsh` (`nsh 0.11.0 (02c8f4f)`) | 编码前将其软链/安装至 `$PATH` 或运行 `curl -fsSL https://nsh.dev/install.sh \| sh` |
| **本机 Cargo Crate 缓存** | `$CARGO_HOME` 已解包全套 `0.11.0` 核心与移动 Crate（`nsh-core/base/extra/engine/js/gpu/bundler/dev/i18n/macros/package/testing/updater` + `ios/android/apple`） | `$CARGO_HOME/registry/src/.../*nsh*-0.11.0` | Desktop 后端（`macos/linux/windows`）首次构建将自动从 crates.io 拉取 `0.11.0` |
| **旧版 `nsh` 本地分叉** | ⚠️ 历史旧分叉 `v0.4.0`（`feat/ohos-api26-baseline`）已过时 | `../nsh/Cargo.toml` | **切勿参考其 Crate API 或 `nsh.json` 写法**；仅其 `skills/nsh-design-guides/references/design-guides.md` 仍为设计指南参考 |
| **HarmonyOS 后端** | **`nsh-platform-harmonyos` 已升级至 `0.11.0`**（分支 `feat/upgrade-nsh-0.11`，HEAD `a07c502`），在 `2in1` 模拟器与 Mate 60 Pro（API 26）上 19/19 设备测试全通过 | `../nsh-platform-harmonyos`（支持 `phone` / `tablet` / `2in1`，ArkUI C-API + `OH_Drawing_Typography` + `HmsTrayProvider`） | 当前位于开发分支尚未发布 `0.11.0` 至 crates.io；待发布或临时通过本地路径/`NSH_HARMONYOS_SOURCE` 构建 |

### 4.2 `0.11.0` 新增与关键能力速览（源码 diff `0.10.1` → `0.11.0` 实测）

- **性能与体积**：高频表格刷新 CPU 显著下降、静态常驻内存更低、增量 Delta 自更新包更小（非常适合常驻后台的网络托盘/状态应用）。
- **新增控件与 API**：`ShortcutInput`（`nsh-base`，全局快捷键录制）、统一跨端 `FileDialog`（Rust/TSX 一致 API）、`MediaSession`、`bg-clip-text` 渐变文字、`SharedResize::Layout` 共享元素布局动画、`fold.rs` Unicode 大小写折叠搜索、无单位 `text-<step>--line-height` 比例行高 Token。
- **关键架构契约**：Window Model v2（纯 Rust 桌面根组件须显式包裹 `desktop::window().id("main")`）、`nsh.json` `"harmonyos"` 元数据自动合并 `permissions` / `backgroundModes` / `abilities` / **`extensionAbilities`** / `dependencies` / `strings` 与 `--runtime-os harmonyos|openharmony` 开关。

### 4.3 `nsh.json` 参考集成片段（含 HarmonyOS `VpnExtensionAbility` 声明）

以下结构已对照 `nsh-platform-harmonyos/src/module_meta.rs`、`nsh-music/nsh.json` 与 `nsh 0.11.0` 规范核验（仅供进入编码阶段参考，当前设计阶段不创建代码文件）：

```json
{
  "name": "EasyTier",
  "id": "com.eazytier.eazytier",
  "version": "0.1.0",
  "build": 1,
  "appearance": "system",
  "theme": "design/theme.json",
  "rust": ".",
  "root": "App",
  "schemes": ["easytier"],
  "application": {
    "quitMode": "explicit"
  },
  "capabilities": {
    "windows": true,
    "application": true,
    "statusBar": true,
    "clipboard": true,
    "picker": true,
    "share": true,
    "notifications": true,
    "openUrl": true,
    "fs": {
      "read": ["${dataDir}"],
      "write": ["${dataDir}"]
    },
    "network": {
      "hosts": ["*"]
    }
  },
  "dependencies": {
    "nsh-platform-harmonyos": "0.11"
  },
  "harmonyos": {
    "querySchemes": ["https", "http", "easytier"],
    "backgroundModes": ["dataTransfer"],
    "permissions": [
      {
        "name": "ohos.permission.INTERNET",
        "reason": "连接 EasyTier 对等节点与中继服务器。",
        "when": "inuse"
      },
      {
        "name": "ohos.permission.GET_NETWORK_INFO",
        "reason": "监听 Wi-Fi 与蜂窝网络切换以自动重连隧道。",
        "when": "always"
      },
      {
        "name": "ohos.permission.KEEP_BACKGROUND_RUNNING",
        "reason": "在后台保持 EasyTier 虚拟组网隧道稳定运行。",
        "when": "always"
      }
    ],
    "extensionAbilities": [
      {
        "name": "EasyTierVpnAbility",
        "srcEntry": "./ets/vpn/EasyTierVpnAbility.ets",
        "type": "vpn",
        "exported": false
      }
    ]
  }
}
```

### 4.4 编码前必须由用户确认的 5 项关键决策（Implementation Confirmation Checklist）

在从设计阶段转入 `nsh 0.11.0` 工程实现前，请逐项确认以下 5 个决策点：

1. **开发栈模式选择（Authoring Mode）**：
   - **推荐选项 A — 纯 Rust 模式（`rust` + `root`，无 QuickJS VM）**：对齐 `nsh-music` / `nsh-idea`，可直接零序列化调用 Rust `easytier-core` 与状态机，内存占用最低、单二进制交付最干净。
   - **备选 B — Rust 核心 + TSX 视图混合模式（`--template mixed`）**：保留 `nsh dev` 毫秒级 TSX 热重载与 Tailwind 类写法，通过 `#[native_module]` 桥接 Rust `easytier-core`；适合高频 UI 调优但需携带 QuickJS 运行时。
   - **备选 C — Rust-First + JS 动态插槽（`aien` 模式）**：核心 UI 仍用纯 Rust，同时保留 TSX 扩展入口。

2. **目标平台范围与 EasyTier 核心托管架构**：
   - 明确首期必达平台组合（如：**HarmonyOS Phone / Tablet / Foldable / 2-in-1 + macOS / Windows / Linux**，是否同步覆盖 Android / iOS / Web / TUI）。
   - 明确各端引擎托管方式：
     - **HarmonyOS**：统一以独立进程 `VpnExtensionAbility` 作为默认隧道宿主（遵循 `h-openconnect`/`h-strongswan` 规范），通过本地 IPC 与 NSH UI 通信，并配合 `NetworkChangeWatchdog` 软重启保活 TUN；
     - **Desktop**：是否优先内置**特权系统服务（Service / Daemon）模式**（彻底解决官方 GUI 每次启动弹 `sudo`/UAC 的顽疾），并保留 `Normal`（直跑）与 `Remote RPC`（连接 `easytier-web` / 远端节点）模式？

3. **本地 `nsh 0.11.0` 工具链与 `nsh-platform-harmonyos 0.11.0` 依赖锁定策略**：
   - 是否立即将 `nsh 0.11.0 (02c8f4f)` 安装到全局 `$PATH`（使用 `nsh.dev/install.sh` 或复用 `.nsh/v011/nsh/nsh/bin/nsh`），并核对本机 `rustc >= 1.97`（`nsh 0.11.0` MSRV）与 `rustup target add aarch64-unknown-linux-ohos`？
   - 在 `nsh-platform-harmonyos v0.11.0` 正式发布至 crates.io 前，确认使用相对本地路径 `../nsh-platform-harmonyos`（`feat/upgrade-nsh-0.11`）还是 Git 依赖锁定，以及是否同时要求 `--runtime-os openharmony` 无 `@hms.*` 构建兼容。

4. **视觉品牌色与图标管线定稿**：
   - **已确认为默认主题**：[`design/theme.json`](./theme.json) 采用 **NSH 标志性草绿主题（NSH Grass-Green v3：`primary #c6ef6a` 浅 / `#c4ec6a` 深，前景 `#13160c`，浅/深校准 `accent-ink #3f7306` / `#c6ef6a`，桌面 Porcelain `#f6f6f9` / 深邃 Graphite `#14161b` + 柔微边 `card-border: rgba 7%`，Phone 无边框 `#f2f2f7 → #ffffff` / `#0c0e12 → #1a1d24` 与毛玻璃 `glass-surface`，草绿统一掌控 `MasterSwitch`/交互 + `hero-aura` 柔光，语义翡翠绿 `status-connected #0d734a` / `#45d49a` 专职遥测微圆点与 `P2P` 徽标，128/128 组全量通过 WCAG AA `4.50:1 – 18.60:1`）**；NSH Neutral 单色石墨预设保留为可选对照切换项。
   - 确认图标管线采用 **内嵌 Lucide SVG（`nsh-core` `svg` feature + `resvg`）** 还是 **纯 Rust `Canvas`/`Painter` 零依赖矢量集**（参考 `nsh-music/src/ui/icons.rs`）。

5. **中屏（Tablet / Foldable）导航形态与高危确认弹窗策略**：
   - 确认 `600..900pt` 中屏优先采用 **可收起 `72pt` 左侧图标轨 + `200pt` 展开侧栏（`SplitView`）**，并在折叠屏展开态启用 `reserved_regions()` 折痕避让；
   - 确认删除配置 / 清除全部日志等破坏性操作在全平台统一使用**应用样式化 `Dialog`（含醒目 `destructive` 按钮）**以规避 HarmonyOS 原生 `showAlertDialog` 无红色警示按钮的问题，而纯信息提示/非破坏性选择继续使用平台原生 `AlertDialog`。
