# EasyTier GUI 信息架构、全屏清单与三端自适应布局规范

> **文档角色**：本项目三端（Phone / Tablet·Foldable / Desktop·2in1）产品信息架构（IA）、页面清单、字段映射与空间布局的权威设计规范。  
> **技术与设计基线**：`EasyTier v2.7.2`（`EasyTier/EasyTier@08f0c3f8`）· `EasyTier-ArkTS v2.6.4` · `etohos v1.0.9` · `nsh 0.11.0`（含 `nsh-platform-harmonyos 0.11.0`）。  
> **关联文档**：
> - 视觉令牌与组件规范：[design/theme.json](./theme.json) · [design/01-design-system-and-nsh-spec.md](./01-design-system-and-nsh-spec.md)
> - 交互状态机与微交互规范：[design/03-interaction-flows-and-states.md](./03-interaction-flows-and-states.md)
> - 交互式三端高保真原型：[design/prototype/index.html](./prototype/index.html)

---

## 1. 设计契约速览

所有页面、布局与交互严格遵循共享设计契约：

| 维度 | 规范定义 |
|---|---|
| **3 种设备形态与断点** | **Phone (`Compact`, `< 600pt`, 参考 `390×844`)** · **Tablet / Foldable (`Medium`, `600..900pt` 或 `Idiom::Pad`, 参考 `820×1024` / 折叠展开 `1024×768`)** · **Desktop / PC / HarmonyOS 2-in-1 (`Expanded`, `>= 900pt` 或 `is_desktop()`, 参考 `1360×840`)** |
| **4 大一级导航目标** | `网络 (Networks)` · `节点与路由 (Peers & Routes)` · `诊断与日志 (Diagnostics & Logs)` · `设置 (Settings)` |
| **上下文核心工作流** | `配置编辑器 (Config Editor)`（5 分组：`基础 / 网络与路由 / 传输与高级 / 端口转发与 ACL / TOML 源码`）· `新建与导入 Sheet` · `分享 Sheet` · `节点详情 Inspector` · `WireGuard VPN 入口` |
| **6 态运行状态机** | `disconnected` → `authorizing` → `connecting` → `connected`（健康子态：`healthy` / `degraded` / `reconnecting` / `stale`）→ `disconnecting` → `error` |
| **视觉与语义 Token（C 端 NSH 草绿默认）** | **轻盈 C 端明度分层**：Desktop/Pad 卡片摒弃生硬 `#cacbcd` 线框，采用极轻 `card-border`（`rgba(16,19,25,0.07)` 浅 / `rgba(255,255,255,0.07)` 深）、`surface-line`（`rgba(16,19,25,0.07)` / `rgba(255,255,255,0.08)`）与 `radius-hero: 16px` 圆角（Dark 底色 `#14161b` / 卡片 `#1d2027` / 侧栏 `#101217`），分组标题 `SectionHead` 置于卡片外部；Phone 采用 **100% 无外框 `radius-mobile-card: 20px` 连续圆角卡片**（`mobile-background` `#f2f2f7`/`#0c0e12` → `mobile-card` `#ffffff`/`#1a1d24`，`glass-surface` 毛玻璃 `TabBar`，仅组内行间用 `0.5px` 内缩细线）。仅浮层（`Popover`/`Sheet`/`Dialog`/`Command`/`Tray`/`Toast`/独立偏好窗）带投影。**统一 NSH 草绿主色（`EasyTier NSH Grass-Green`）**：`primary` Light `#c6ef6a` / Dark `#c4ec6a`、`primary-foreground: #13160c`、`primary-border`（`#9cc43a`/`#8db536`）、`primary-tint`（`rgba(140,192,29,0.14)` / `rgba(196,236,106,0.14)`）、**`hero-aura`**（`rgba(198,239,106,0.18)` 浅 / `rgba(196,236,106,0.10)` 深）、浅底高对比文字/图标 `accent-ink`（Light `#3f7306` >= 4.5:1 / Dark `#c6ef6a`）——统一驱动 **Hero `MasterSwitch` ON（配白描边 `knobOn` 与连接态柔和右上 `hero-aura` 光晕）、普通 `Switch` ON、`Checkbox` ON 与局部主 CTA**；**严禁在白/浅底绘制 `#c6ef6a` 文字或图标**。翡翠绿 `status-connected`（`#0d734a` / `#45d49a`）专用于**遥测状态点、P2P/延迟胶囊与 TUN 生效标记**，彻底消除双绿冲突。其余语义色：`status-relay`/`status-warn`（琥珀）、`status-error`/`destructive`（绯红）、`status-info`（静谧蓝）、`traffic-rx`/`traffic-tx`（矿石青/薰衣紫）；数值一律 `font-mono tabular-nums`。 |
| **产品文案与 NSH 0.11.0 原则** | 清晰优先于个性 · 组合优先于发明 · 令牌优先于字面值 · 平台习惯优先于 Web 习惯 · 状态必须可见 · 同心几何解释层级 · 反馈忠实于底层运行态。**产品文案纯净红线**：界面内仅呈现克制、自然的原生用户文案，严禁混入研发/规格自白（如「正向语义开关·零双重否定」「替代旧版令人困惑的…」「已同步 EasyTier v2.7.2 Schema」）。 |

---

## 2. 参考产品综合对比与缺口解决矩阵

本节综合前期源码与实测调研（`EasyTier 官方 GUI v2.7.2` + `easytier-web` 控制台、`EasyTier-ArkTS v2.6.4`、`etohos v1.0.9`），将三者的结构优势与全部核心痛点映射到我们的统一 NSH 三端设计中。

| 能力域 | EasyTier 官方 GUI (`v2.7.2`) | EasyTier-ArkTS (`v2.6.4`) | etohos (`v1.0.9`) | **统一 NSH 三端设计（目标方案）** |
|---|---|---|---|---|
| **导航与信息架构** | 单页 `<RemoteManagement>` + 底部 `<Menubar breakpoint="795px">`，无侧栏/无标签栏，功能藏在底部菜单 | 首页为 5 卡片 Bento 网格，空载显得稀疏；状态页需二次点击底栏胶囊进入；PC/2in1 沿用手机悬浮栏和 `Swiper` 编辑器 | 单页上下堆叠状态卡与配置列表（横屏 50/50 分栏），缺二级侧栏与桌面适配 | **真三端原生壳**：Phone 毛玻璃 4-Tab `TabBar` + `NavStack` + `28pt` 大标题；Tablet `SplitView`（通顶 `72pt` 图标轨 + 折痕避让）；Desktop/2in1 全高通顶 `232pt` 侧栏 (`y=0`) + 无框 `44pt` 拖拽顶栏 + 独立 `760×560pt` 偏好子窗 + 右侧 `380pt` Inspector + `Cmd/Ctrl+K` 命令面板 |
| **多网络并发与单隧道清晰度** | 后端支持多网络并发（Android 甚至支持单 TUN 复用），但前端只有**单选下拉 `<Select>`**，无法一眼看到所有活跃网络 | 支持多配置列表与收藏卡，但单隧道约束仅在报错 `another_runtime_is_active` 或 README 中提及 | 点选未激活卡自动断旧连新（`sleep 1s`），缺单隧道槽位显式提示 | **平台感知的多网络模型**：Desktop/Android 支持多网络并行列表 + 独立行内开关 + 聚合速率；HarmonyOS 显式标注**「单隧道槽位」**徽章，点击其他配置自动执行安全 stop-then-start 切换（出口节点/VPN 入口活跃时二次确认） |
| **配置新建、复用与防脏数据** | 点 `+` **立即落盘**空白 `"easytier"` 实例；**无复制/克隆**；导入直接覆盖当前草稿 | 支持复制/重命名/收藏；旧版 v1 需「点击 Chip 点亮生效」易误解 | 仅支持表单编辑，无复制，无原始 TOML 导入 | **Draft-before-Save**：新建仅在用户点击保存/连接后落盘；支持一键**复制/克隆**、置顶收藏；所有选项采用明确开关/复选框，杜绝隐式选中 |
| **配置 Schema 完整性与开关语义** | 31 个布尔开关平铺且混杂 `enable_*` / `disable_*` 双重否定（#1837）；ToggleButton 标签反转（`:on-label="off_text"`）；漏掉 `encryption_algorithm`、`data_compress_algo`、`socket_mark`、IPv6/DHCPv6、自定义 DNS、CIDR 映射、Peer 公钥固定、`stun_servers` | `IGNORED_CONFIG_FIELDS` 隐藏 `mtu`/`dev_name`/`acl`/`public_server_url`；部分 DNS/路由拆到全局设置 | 仅暴露 9 个高级开关，缺端口转发/ACL/VPN 入口/DNS/TOML 编辑 | **100% 覆盖 v2.7.2 全部核心字段**，按 5 分组呈现；**全部开关改为正面语义**（零双重否定）；原生支持 `encryption_algorithm`、`data_compress_algo`、IPv6/DHCPv6、自定义 DNS、`real -> mapped` CIDR 映射、Peer Pubkey 固定、`socket_mark`、STUN、意图式 ACL + 专家链模式 |
| **导入、分享与零门槛上手** | 仅支持 `.toml` 文件导入导出与 DERP Map；无 `easytier://` URI（#1352）、无配置 QR、无 CLI 导入导出、无共享节点库 | 支持剪贴板、系统分享、AppLinking、碰一碰、隔空抓、QR、TOML；v2 移除了 v1 的社区共享节点选择器 | 支持 QR（自动剥离本机 `hostname`/`ipv4`/`dhcp`！）与近场 KVStore；无 TOML/URI | **统一导入与分享流**：7 入口导入（空白、**社区共享节点选择器**、剪贴板自动识别 TOML/URI/CLI/DERP、扫码、`.toml` 文件、临时凭证、Config Server）；4 形态分享（`easytier://` URI / QR / `.toml` / CLI）+ **默认开启「剥离本机专有字段」** |
| **节点遥测与子网路由可视化** | 10 列 `DataTable` 无移动端适配；**完全缺失 `proxy_cidrs` 子网路由展示**；`NetworkChart` 双重触发且字符串往返转换（KiB→KB） | `WaterFlow` 卡片美观，有健康度横幅；但中继节点隐藏延迟/丢包（`cost === 1`），无独立子网路由表 | 顶部常驻 `fl_chart` 折线图；但路由表仅弹窗展示且**未写入 OS `VpnConfig.routes`** | **统一「节点与路由」4 子页**：同时展示 P2P 与 Relay 的延迟/丢包/协议/速率；Desktop `DataTable` ↔ Tablet/Phone 卡片 + Peer Inspector；独立**子网路由页**标注 OS TUN 生效状态（`Active`/`Skipped`/`Manual Override`）；原生 `nsh/base/plot` 数值实时图表 |
| **VPN 入口、连接器与诊断日志** | `VpnPortalDialog` 已有 QR/下载，但未显示客户端实时 `endpoint`/`tunnel_ip`；`HumanEvent` 直接 `<pre>` 吐 JSON；日志菜单漏掉 `error` 级且无内置查看器 | 有 `LogCenterSheet` 但缺搜索与级别过滤；支持内核日志与诊断包分享 | `LogViewer` 支持搜索与级别过滤 + 内置 DNS/HTTP/MyIP 工具，但仅采 Dart 日志不采 Rust 内核日志 | **一体化诊断中心**：23 种人话事件流（按需展开 JSON）+ **Core/Extension/App 统一实时日志**（搜索 + 全 5 级含 `ERROR` 过滤 + 脱敏导出）+ 网络工具（Magic DNS / HTTP·TCP 探测含鸿蒙 ICMP 提示 / STUN / 有效 TOML）+ 完整 VPN 入口实时端点与 ACL 命中统计 |
| **桌面系统集成与托盘** | 每次启动 Normal 模式都弹 macOS/Windows 提权密码框（#994）；无主题切换；Autostart 仅跳转 Service 模式；`setTrayRunState` 为死代码且图标逻辑反转；无关闭行为/Dock 偏好 | 2in1 支持 Close-to-Tray 与状态栏入口，但缺全局快捷键与桌面侧栏 | 支持 2in1 最小化到托盘，无系统服务与 RPC 远程模式 | **一等桌面公民**：首次启动友好引导至 **System Service** 消除重复提权；动态 6 态 `Tray`（带快速配置启停与一键复制 IP）；可选 `LoginItem` / Close-to-Tray / macOS Dock 偏好；完整 `System/Light/Dark` 主题切换；`Cmd/Ctrl+K` 命令面板与全套 `keymap` |
| **触屏、鸿蒙平台与隐私** | `v-tooltip` 悬停帮助在触屏失效（#2115）；PROD 禁用 `contextmenu` 导致安卓无法复制文本（#2115）；无防窥模式 | 暴露 `数据传输`/`静音音频`/`子进程` 三种保活给用户过于底层；支持 `dlpAntiPeep` 隐私防窥与实况窗 | 依赖 `LOCATION` 后台保活耗电且弹定位权限；缺实况窗与单隧道保护 | **平台无感化**：所有帮助 `?` 使用点击式 `Popover`；允许自由选择与一键复制文本；HarmonyOS 默认标准化为 `VpnExtensionAbility` + `NetworkChangeWatchdog` 无感切网 + `Live View` 实况窗 + `Form Widget` + `dlpAntiPeep` 隐私防窥 + `reserved_regions()` 折叠折痕避让 |

### 核心继承清单（刻意保留的优秀设计）
1. **继承自 `easytier-web` 新版控制台 (`console.css` / `MainPage.vue` / `NetworkDetail.vue`)**：扁平中性灰卡片体系、左侧固定导航 + 右侧滑出节点详情抽屉、本地网卡网段一键探测芯片、意图式 `AclPolicyTab`、临时凭证（TTL + Join Command）、3 态主题切换、Table/Card 视图切换。
2. **继承自 `EasyTier-ArkTS` (`v2.6.4`)**：诚实的运行时健康度/陈旧度横幅（`>5s` 提示而非假装已连接）、大号等宽虚拟 IP 点击复制、NAT 徽章、2in1 关窗藏托盘、HarmonyOS 实况窗与桌面卡片、隐私防窥模式、社区共享节点快选（来自 v1）、`NetworkChangeWatchdog` TUN 保活软重启。
3. **继承自 `etohos` (`v1.0.9`)**：首页常驻实时 RX/TX 折线图、导入配置自动剥离本机 `hostname`/`ipv4`/`dhcp` 避免 IP 冲突、内置轻量网络诊断工具、关键词 + 严重级别日志筛选。

---

## 3. 统一信息架构与导航层级

### 3.1 全局站点地图

```mermaid
flowchart TD
    Root["EasyTier GUI Root Shell (Adaptive: Phone / Tablet / Desktop)"]

    Root --> Nav1["1. 网络 (Networks)"]
    Root --> Nav2["2. 节点与路由 (Peers & Routes)"]
    Root --> Nav3["3. 诊断与日志 (Diagnostics & Logs)"]
    Root --> Nav4["4. 设置 (Settings)"]
    Root --> OS["系统级原生入口 (OS Surfaces)"]

    Nav1 --> N1Hero["连接主卡 (顶右 Master Switch + 单行关键指标 + 无框图表 + 折叠连接详情)"]
    Nav1 --> N1List["配置列表 (Desktop侧栏 / Tablet左栏 / Phone单选Radio)"]
    Nav1 --> N1Import["新建与导入 (Desktop/Tablet Dialog 480-520pt / Phone Bottom Sheet)"]
    Nav1 --> N1Share["分享配置 (Desktop/Tablet Dialog 480-520pt / Phone Bottom Sheet)"]
    Nav1 --> Editor["上下文工作流: 配置编辑器 (Config Editor)"]

    Editor --> Ed1["Tab 1: 基础 (Basic)"]
    Editor --> Ed2["Tab 2: 网络与路由 (Routing)"]
    Editor --> Ed3["Tab 3: 传输与高级 (Transport)"]
    Editor --> Ed4["Tab 4: 端口转发、VPN入口与ACL"]
    Editor --> Ed5["Tab 5: TOML 源码 (Raw TOML)"]

    Nav2 --> P1["Tab 1: 节点 (Peers) -> Peer Detail Inspector"]
    Nav2 --> P2["Tab 2: 子网路由 (Subnet Routes) -> OS TUN 生效状态"]
    Nav2 --> P3["Tab 3: VPN 入口 (WireGuard Portal) -> 新增设备/QR/.conf"]
    Nav2 --> P4["Tab 4: 连接器与策略 (Connectors & ACL Stats)"]

    Nav3 --> D1["Tab 1: 事件流 (Humanized Events + JSON按需展开)"]
    Nav3 --> D2["Tab 2: 运行日志 (统一 Core+Ext+App 搜索/过滤/导出)"]
    Nav3 --> D3["Tab 3: 网络工具 (Magic DNS / HTTP·TCP / STUN / 有效TOML)"]

    Nav4 --> S1["外观与语言 (Theme / Language / Density)"]
    Nav4 --> S2["运行引擎与桌面集成 (Normal/Service/Remote / ConfigServer / Tray)"]
    Nav4 --> S3["鸿蒙运行时与分流 (VpnExtensionAbility / 实况窗 / 分流 / 排障)"]
    Nav4 --> S4["隐私与数据备份 (防窥模式 / 加密库 / 全量导入导出)"]
    Nav4 --> S5["关于与更新 (Core+GUI+NSH版本 / Delta Updater)"]

    OS --> OS1["Desktop & 2-in-1 System Tray (实时状态图标 + 快捷启停)"]
    OS --> OS2["Command Palette (Cmd/Ctrl+K)"]
    OS --> OS3["HarmonyOS Live View (实况窗) & Form Widget (1x2 / 2x2)"]
    OS --> OS4["Android Quick Settings Tile"]
```

### 3.2 路由与三端呈现容器映射表

| 逻辑路由 ID | 中文标题 | 英文标识符 | Phone (`Compact` · 原生移动端) 呈现方式 | Tablet / Foldable (`Medium`) 呈现方式 | Desktop / 2-in-1 (`Expanded`) 呈现方式 |
|---|---|---|---|---|---|
| `networks` | 网络 | `Networks` | Tab 1 根页（`28pt Bold` 原生大标题 + **无外框 `20pt` 轻盈连接卡** [右上柔和草绿光晕 + `52×30pt` 草绿 `MasterSwitch` + IP 胶囊 + 简洁 `↓/↑` 速率行，**折线图移入推入式 `连接详情`**] + 纯净 `56pt` `我的网络` 无外框单选列表 [零浑浊绿底、单 `✓`]） | `SplitView`（保留通顶 `72pt` 左侧 Rail + 左栏纯净配置列表；右栏轻盈草绿主开关连接卡 + 紧凑 3 行 `活跃节点`，折痕避让） | **全高通顶 `232pt` 侧栏 (`y=0`)** + 右侧无框 `44pt` 拖拽顶栏（仅滚动显现发丝线）+ 轻盈 C 端草绿连接主卡（`16pt` 柔和发丝线、柔和草绿光晕、草绿 `MasterSwitch`、IP 胶囊 + 内联速率 + 无框波形图 + 折叠 `连接详情`，**零 5 列 B2B KPI 网格**）+ 卡外 `SectionHead` 引领的 `活跃节点` 列表 |
| `detail:connection` | 连接详情 | `Connection Details` | **`NavStack` Push 全屏 `NavPage`**（由 Hero 底部 `连接详情 · 6 节点 · 2 路由 ›` 推入，隐藏 `TabBar`；**承载实时吞吐折线图** + IPv6/NAT/STUN/加密/ZSTD/Noise/TUN） | Hero 底部**默认折叠 `连接详情 ▾`** 就地展开披露区（按需展示技术元信息） | Hero 底部**默认折叠 `连接详情 ▾`** 就地展开披露区（不占首屏噪音） |
| `peers` | 节点与路由 | `Peers & Routes` | Tab 2 根页（`28pt Bold` 大标题 + 3 段分段器 `节点 \| 路由 \| 入口` + 无外框 Inset Grouped 列表；底部钻取「连接器与 ACL」） | `SplitView` Detail 主区（4 子 `Tabs`）+ 右侧 `360pt` Inspector `Sheet` | 主工作区（无框 `44pt` 顶栏 + 贴边 **`36pt` 集成工具栏** + 4 子 `Tabs` + 贴边精简 **6 列** `DataTable`，零双层嵌套卡）+ 右侧 `380pt` Inspector |
| `detail:connectors` | 连接器与 ACL | `Connectors & ACL` | **`NavStack` Push 全屏 `NavPage`**（从 Phone `节点与路由` 分组行钻入，避免 4-Tab 拥挤换行） | `节点与路由` 第 4 子 Tab | `节点与路由` 第 4 子 Tab |
| `diagnostics` | 诊断与日志 | `Diagnostics & Logs` | Tab 3 根页（`28pt Bold` 大标题 + 3 段分段器 `事件 \| 日志 \| 工具` + 无外框 Inset Grouped 行与虚拟化日志流） | `SplitView` Detail 主区 | 主工作区（无框 `44pt` 顶栏 + 贴边 **`36pt` 集成工具栏** + 全宽贴边虚拟化日志与事件面板，零双层嵌套卡） |
| `settings` | 设置 | `Settings` | Tab 4 根页（`28pt Bold` 大标题 + 纯原生**无外框 Inset Grouped Settings List**；选择器弹 Bottom `Sheet`，复杂项 Push 子页） | `SplitView` Detail 主区（单栏分组或折痕分列设置组） | **独立 macOS 风格偏好设置子窗口（`760×560pt`, `id="settings"`, 对齐 `nsh-music` `settings_window`）**：自带红绿灯、单一 **`192pt` 分类侧栏**（`通用` / `引擎与服务` / `隐私与备份` / `关于`）+ 居中轻盈水平分组行（**彻底消灭双侧栏嵌套！**） |
| `editor/:id?` | 配置编辑器 | `Config Editor` | **`NavStack` Push 原生分组表单页**（顶部 `取消` / `保存`，隐藏 `TabBar`；基础字段 + 5 个钻取子页：`初始节点 ›` / `路由与入口 ›` / `传输与加密 ›` / `转发与策略 ›` / `TOML 源码 ›`） | Detail 主区或 `Sheet(large)`（单栏 + NSH 胶囊 `Tabs` + 水平分组表单） | **单一主侧栏工作区（绝不生成第二侧栏！）**：右侧无框 `44pt` 吸顶栏（`‹ 家庭内网` + `未保存`点 \| 按需 **`TOML 预览`** 开关 + `仅保存` + 草绿 **`保存`** + `⋯`）+ 居中 **`680pt` NSH 胶囊 `Tabs`**（`基础` / `路由` / `传输` / `转发与 ACL` / `TOML`）+ 卡外 `SectionHead` + 轻盈水平分组行（定制 NSH `Select`、内容定宽输入、`16×16` 草绿 `Checkbox`、`32pt` 内嵌表） |
| `modal:actions/:id` | 网络操作表 | `Network Actions` | **原生 Bottom Action `Sheet`**（无冗余 `×` 顶栏，`46pt` 分组行 + 红色删除项 + 底部独立全宽 `取消` 行） | 锚定 Hero `⋯` 下方的紧凑 NSH **`Menu` Popover**（`p-1`, `26–28pt` 行, `6pt` 圆角, 视口防裁切） | 锚定 Hero `⋯` 的紧凑 NSH **`Menu` Popover** + Sidebar 右键 `ContextMenu` |
| `modal:import` | 新建与导入 | `New & Import` | **Bottom `Sheet`**（`16pt` 顶圆角 + `36×4pt` 居中 grabber + `var(--scrim)`） | 紧凑 NSH **`Dialog`**（`480–520pt` 宽，3 段解剖） | 紧凑 NSH **`Dialog`**（`480–520pt` 宽，3 段解剖） |
| `modal:share/:id` | 分享配置 | `Share Profile` | **Bottom `Sheet`**（`16pt` 顶圆角 + `36×4pt` grabber + 白底 SVG QR） | 紧凑 NSH **`Dialog`**（`480–520pt` 宽，3 段解剖） | 紧凑 NSH **`Dialog`**（`480–520pt` 宽，3 段解剖） |
| `inspector:peer/:id` | 节点详情 | `Peer Inspector` | **`NavStack` Push 全屏 `NavPage`**（`‹ 节点` 返回，隐藏 `TabBar`） | 右侧滑出 `Sheet(side="right", w=360pt)` | 右侧可调停靠面板 `ResizablePanel(w=380pt)` |
| `modal:vpn-client` | 添加 WG 设备 | `Add WireGuard Client` | **Bottom `Sheet`**（含 grabber 与键盘顶升） | 紧凑 NSH **`Dialog`**（`380–400pt` 宽） | 紧凑 NSH **`Dialog`**（`380–400pt` 宽） |
| `modal:confirm` | 切网/删除确认 | `Confirm / AlertDialog` | **Bottom Action `Sheet`**（红字破坏项 + 独立 `取消` 行；或鸿蒙安全紧凑 NSH 自定义 `Dialog`） | 紧凑 NSH **`AlertDialog` / `Dialog`**（`380–400pt` 宽，Footer `取消` 左 / 提交右） | 紧凑 NSH **`AlertDialog` / `Dialog`**（`380–400pt` 宽，Footer `取消` 左 / 提交右） |
| `modal:command` | 命令面板 | `Command Palette` | 不启用（由各页内原生搜索框替代） | 外接键盘 `Cmd/Ctrl+K` 触发居中上三分之一 **`Command` (`520pt`)** | 全局 `Cmd/Ctrl+K` 触发居中上三分之一 **`Command` (`520pt`)** |

---

## 4. 三端自适应壳层与断点规范

### 4.1 NSH `0.11.0` 环境判定规则

壳层形态由 `nsh_core` 响应式环境信号实时派生，严禁硬编码设备型号判断：

```text
FormFactor 判定优先级（窗口尺寸或折叠态变化时自动重算）：
1. if window().width < 600.0 || horizontal_size_class() == SizeClass::Compact
     -> FormFactor::Phone        // Compact：单栏 + 底部 TabBar + Bottom Sheet
2. else if (window().width < 900.0 && !is_desktop()) || (idiom() == Idiom::Pad && window().width < 900.0)
     -> FormFactor::Tablet       // Medium：SplitView(72pt Rail / 200pt Sidebar) + 2列网格 + 折痕避让
3. else
     -> FormFactor::Desktop      // Expanded：Window v2 + 全高 232pt Sidebar (y=0) + 独立偏好子窗 + DataTable + 380pt Inspector

平台能力开关（独立于视觉断点，二者正交）：
- is_harmonyos          = platform_name() == "harmonyos"
- is_single_tun_os      = is_harmonyos || os() == Os::Ios
- supports_multi_tun    = is_desktop() || (os() == Os::Android && !is_harmonyos)
- supports_desktop_tray = is_desktop()   // 包含 macOS / Windows / Linux / HarmonyOS 2-in-1
- fold_divisions        = reserved_regions().filter(|r| r.kind == ReservedRegionKind::Division)
```

> **自由多窗与动态缩放保证**：当用户在 HarmonyOS 2-in-1、macOS、Windows 或 iPad 上将窗口拖拽缩小至 `< 600pt` 时，壳层平滑降级为 `Phone (Compact)` 布局（侧栏收起，出现底部紧凑导航），并且 **保持现有导航栈与正在编辑的表单状态不丢失**；放大回 `>= 900pt` 时自动恢复侧栏与双栏视图。

### 4.2 Phone (`Compact`, `< 600pt`, 参考 `390×844` · 真 C 端原生移动端)

> **核心红线（Platform before web convention）**：Phone 端必须呈现 **iOS 26 / HarmonyOS Next / `nsh-music` 级别的消费级原生手感**，**严禁绘制桌面灰框 (`1px solid #cacbcd`/`#31343a`)、挤压式仪表盘、浑浊绿底重复行或笨重 Material-3 椭圆形 Tab 胶囊**。

- **壳层、滚动折叠大标题与毛玻璃原生 `TabBar` (`NavStack` + `NavPage` + `nsh/mobile::TabBar`)**：
  - **4 个根 Tab 页**（`网络` / `节点` / `诊断` / `设置`）：采用原生 **`28pt Bold` Large Title (`headerLargeTitle`)**（静止于页面顶部时透明无底线，配右侧柔和圆形 `34pt` `+` 按钮 [`44pt` `hitSlop`]；随滚动平滑收拢为 `44pt` 毛玻璃顶栏并浮现发丝线，对齐 `nsh-music/src/shell/phone.rs`）；
  - **毛玻璃原生底部 `TabBar`**：`backdrop-filter: blur(24px)`（Light `rgba(255,255,255,0.82)` / Dark `rgba(18,20,26,0.84)` + 极轻 `0.5px` 顶发丝线，`48–50pt` + `safe_area().bottom`），**彻底移除激活图标背后的笨重椭圆形底块**——仅以利落的 `22pt` 填充/着色图标 + `10.5pt` 标签（`accent-ink`）标示当前页；
  - **二级推入页（`NavStack` Push）**：如 `连接详情`（**承载实时吞吐折线图** + 技术元信息）、`节点详情`、`配置编辑器` 及各高级子页、`连接器与 ACL`、`应用分流` 等，顶部切换为标准二级导航条（左 `‹ 返回`/`取消`，中 `17pt semibold` 标题，右上下文提交动作如 `保存`），且**推入期间自动隐藏底部 `TabBar`**。
- **100% 无外框连续圆角分组卡片（Borderless Mobile Surface Craft）**：
  - **彻底取消移动端卡片的 `1px` 灰色线框！** 仅凭纯净的底面/卡片明度落差建立空间层次：**Light 模式** `#f2f2f7` 画布 → 无框 `#ffffff` **`18–20pt` 连续圆角 (`BorderCurve::Continuous`)** 卡片；**Dark 模式** 深邃 OLED `#0c0e12` 画布 → 无框 `#1a1d24` `18–20pt` 卡片；
  - 仅在分组容器**内部相邻行之间**绘制极细 **`0.5px` 内缩发丝线**（纯文字行 `margin-left: 16pt`，带前导图标行 `margin-left: 52–56pt` 与文字左缘对齐）；
  - 标准列表行高 `56pt`：`我的网络` 选中行仅使用**状态点 + 清晰主副标题 + 行尾单枚利落 `✓`**，**严禁给整行刷浑浊淡绿底色或叠加 4 重绿色标记**；说明文字精炼简短，杜绝截断省略号 `...`。
- **浮层策略（100% 原生 Bottom `Sheet`，零桌面居中弹窗）**：
  - 网络操作表（`⋯`）、选项选择器（主题、语言、日志级别、加密算法）、新建与导入、分享二维码、添加 WireGuard 客户端与切网/删除确认，一律采用贴底滑出的原生 NSH **Bottom `Sheet`**（`16pt` 顶圆角、居中 `36×4pt` grabber、`var(--scrim)` 遮罩、`280–300ms cubic-bezier(0.22, 1, 0.36, 1)` 弹性滑入且尊重 `prefers-reduced-motion`、消费 `safe_area().bottom` 与键盘顶升、支持下滑/遮罩/`Esc` 关闭与焦点恢复）；
  - `⋯` Action Sheet **去除冗余 `×` 关闭顶栏**，采用 `46pt` 分组行 + `0.5px` 内缩分隔线 + 红字破坏项 + 底部独立全宽 `取消` 行。
  - **精确 NSH 移动端控件尺度与 `hitSlop`（同步 `01-*` §2.6.1 / §2.6.3）**：
    - **Hero Master Connection Switch（顶右主控开关）**：Phone 端 **`52×30pt`**（`knob 26pt`, 垂直 `hitSlop 7pt` 达 `44pt` 热区），锚定在无框 `20pt` Hero 卡片右上角；ON 态采用**统一 NSH 草绿 `var(--primary)`（`#c6ef6a`/`#c4ec6a` + `primary-border` + 白色 `knobOn`）**，并在连接态于 Hero 右上角漫开极轻的 `primary-tint` 径向光晕；异步过渡期锁定 `aria-busy="true"` + 微旋；
    - **空态主 CTA**：仅在零数据首启屏允许采用 **`48pt` 胶囊/圆角草绿主按钮**（`radius: 14–24pt`），其余常规按钮保持精致视觉（`Button xs/sm/md/lg: 28 / 32 / 36 / 40pt` + `hitSlop` 至 `>= 44×44pt`）；
    - `IconButton`：圆形/柔和 `34pt` + `hitSlop 5pt`；`Segmented / Sub-Tabs`：轨道 `34pt` / Tab `30pt` + `hitSlop 7pt`；`FilterChip`：`28–30pt` + `hitSlop 7–8pt`；普通设置 `Switch`：`38×22pt`（ON 态草绿 + 白拇指，`>= 44pt` 整行设置项内不叠加 `hitSlop`）；`Input / Select`：`36–38pt`。
- **安全区与返回手势**：根壳消费 `safe_area()` 4 边安全区与 `keyboard_height()` 键盘顶升；严格接入 `on_back_press`（Android 预测性返回 / HarmonyOS 侧滑返回），按 `关闭浮层 → 编辑器未保存拦截 → Pop 页面` 顺序响应。

### 4.3 Tablet / Foldable (`Medium`, `600..900pt` 或 `Idiom::Pad`, 参考 `820×1024` 竖屏 & `1024×768` 折叠展开)

- **壳层原语（保留 Pad 优秀骨架并统一 C 端草绿质感）**：`SplitView`（iPadOS 自动映射原生 `UISplitViewController`，HarmonyOS/Android/Desktop 使用 NSH 原生双栏容器）：
  - **通顶边缘左轨 (`72pt NavRail`, `y=0..bottom`)**：无跨屏 SaaS 顶条、单层清晰导航；竖屏可展开为 `200pt` 浮层侧栏，横屏/折叠展开态直接衔接双栏内容区；
  - **横屏平板 / 折叠屏展开 (`1024×768`, `Idiom::Pad`)**：左栏仅放纯净配置列表 + `+ 新建`；右栏放轻盈发丝线 **连接主卡**（顶右 **`48×28pt` 统一 NSH 草绿 `MasterSwitch`** + 柔和连接光晕 + IP 胶囊 + 内联速率 + 无框折线图 + 折叠 `连接详情 ▾` + `⋯` NSH Menu）+ 卡外 `SectionHead` 引领的紧凑 3 行 **`活跃节点`** 速览；节点详情以右侧 `360pt` 滑出 `Sheet` 覆盖显示，不挤压主内容。
- **双列网格、表单与浮层**：表单使用定制 NSH `Select` 与 `20pt` 草绿 `Checkbox`；弹窗严格遵循 §4.6 NSH Overlay 规范。
- **折叠屏折痕避让规范 (`reserved_regions()`)**：
  - 实时读取 `reserved_regions()` 中 `kind == ReservedRegionKind::Division` 的折痕矩形 `bounds { x, y, width, height }`（在 HarmonyOS 对应 `display.getCurrentFoldCreaseRegion()`）：
  - **垂直折痕（左右折叠机展开态，如 Mate X / Pocket 展开）**：`SplitView` 分割线与双列间距严格吸附折痕区间 `[bounds.x, bounds.x + bounds.width]`，严禁 Hero 主开关、图表、QR 码或按钮跨越折痕；
  - **水平折痕（上下折叠悬停态 / Tabletop）**：上半屏固定只读实时状态（虚拟 IP + 实时 RX/TX `Plot` 曲线），下半屏放置可滚动交互区。

### 4.4 Desktop / PC / HarmonyOS 2-in-1 (`Expanded`, `>= 900pt` 或 `is_desktop()`, 参考 `1360×840` · 真 `nsh-music` / macOS C 端桌面壳)

- **窗口模型、通顶侧栏与无框拖拽顶栏（彻底废除跨屏 SaaS 顶条与伪造窗内「托盘」键！）**：
  - 采用 NSH Window Model v2（主窗 `desktop::window().id("main").min_size(760, 540).default_size(1360, 840)` + **独立设置子窗 `id("settings")` `760×560pt`**，对齐 `nsh-music/src/shell/desktop.rs`）；
  - **彻底取消横贯窗口顶部的 SaaS 导航条与 340pt 居中搜索框！** 左侧 **`232pt` 全高侧栏 (`y=0..bottom`)** 直接延伸至 macOS 红绿灯下方（`top_clearance: 44pt`），右侧内容区同样从 **`y=0`** 起步，自带一条**无底线 `44pt` 透明拖拽顶栏**（`bg = background`，**仅在正文向下滚动时显现极轻发丝线**），仅展示当前页面上下文标题/返回键 + `1–2` 个必要动作（如总览 `+ 新建`、编辑器 `TOML 预览` + `保存`；在偏好窗与编辑器中绝不塞入无关 `+ 新建/导入` 按钮）；
  - **系统托盘只存在于操作系统菜单栏**（`nsh/desktop::tray`），**窗内严禁放置伪造的 `[托盘]` 按钮**；隐私防窥收归偏好设置与 `Cmd/Ctrl+K`，仅在实际开启时于右顶栏显现一枚极简琥珀提示胶囊。
- **清爽二段式主工作区（零双侧栏嵌套！）**：
  1. **左侧全高可折叠 `Sidebar`（默认 `232pt`，`y=0..bottom`，可折叠为 `56pt` 纯图标轨）**：
     - **顶部**：品牌标识 + 侧栏折叠开关 + **侧栏内嵌紧凑 `⌘K` 搜索条**（精确对齐 `nsh-music` 模式）；
     - **3 个主工作区导航**：`网络` · `节点与路由` · `诊断与日志`（无圆形数字气泡，仅诊断有活跃错误时点亮 `6pt` 红点）；
     - **分割线 + 纯净「我的网络」列表**：使用消费级可读名称（如 `家庭内网`、`工作室主机`、`游戏加速网`），每行带状态点 + 悬停同步 `24×24pt` `▶/■` 图标与右键 `ContextMenu`；**当 `0` 个配置时隐藏侧栏冗余 `+ 新建` 按钮**，把首启焦点完整留给中央引导画布；
     - **底部静默脚栏**：**`设置 (⌘,)`** 入口（打开独立 `760×560pt` macOS 偏好子窗）+ 简洁可点状态胶囊（`EasyTier · 已就绪` / `Service 运行中`）。
  2. **中央弹性主工作区 (`flex-1 min-w-0`, `y=0..bottom`)**：
     - **网络总览**：无框 `44pt` 拖拽顶栏 + 轻盈 C 端草绿连接主卡（`16pt` 圆角 + `rgba(16,19,25,0.07)` 极轻发丝线，连接态配柔和右上草绿光晕，**彻底废除 5 列 B2B KPI 网格**）+ 卡外 `SectionHead`（`活跃节点`）引领的洁净节点列表；零配置时呈现居中 `480pt` 克制 Onboarding 画布（零重复按钮/卡片堆砌）；
     - **配置编辑器（单一主侧栏，绝不生成第二侧栏！）**：无框 `44pt` 吸顶栏（`‹ 家庭内网` + `未保存`点 | 按需折叠 `TOML 预览` + `仅保存` + 草绿 `保存` + `⋯`）+ 居中 `680pt` **NSH 胶囊 `Tabs`**（`基础` / `路由` / `传输` / `转发与 ACL` / `TOML`）+ 卡外 `SectionHead` + 轻盈水平分组行与 `32pt` 内嵌清单表；
     - **偏好设置（独立子窗口 `760×560pt`，绝不嵌套进主侧栏！）**：自带窗口红绿灯、单一 `192pt` 左侧分类栏（`通用` / `引擎与服务` / `隐私与备份` / `关于`）+ 右侧居中轻盈分组表单；
     - **节点与路由 / 诊断与日志**：无框 `44pt` 顶栏 + 贴边 `36pt` 集成过滤工具栏 + 全宽贴边 `DataTable` / `LogViewer`（滚动条紧贴右缘，零双层卡片边距）。
  3. **右侧按需 `Inspector`（`ResizablePanel`, 默认 `380pt`, 可调 `320..480pt`）**：在「节点与路由」页展示选中节点深度遥测；在「配置编辑器」页默认折叠，仅点亮顶栏 `TOML 预览` 时按需展开（`360pt`）。
- **桌面键鼠、统一草绿交互与精确控件尺度（同步 `01-*` §2.6.1 / §2.6.3 / §2.6.4 / §2.6.6）**：
  - **Hero Master Connection Switch（顶右主控开关）**：Desktop 端 **`44×24pt`**（`knob 20pt`, `travel 20pt`），锚定于 Hero Header 右上角；ON 态采用**统一 NSH 草绿 `var(--primary)`（`#c6ef6a`/`#c4ec6a` + `primary-border` `#9cc43a`/`#8db536` + 白色 `knobOn`）**，配合 Hero 右上极轻 `primary-tint` 连接光晕，让 NSH 草绿在运行态首屏鲜明可感；OFF 态为沉稳中性凹槽；异步过渡锁定 `aria-busy="true"`；
  - 指针控件视觉高度：`Button xs/sm/md/lg` **`22 / 24 / 28 / 32–34pt`**（`font-weight: 500`、`radius-control: 6pt`），`IconButton` **`28×28pt`**（工具栏 `24×24pt`），`Segmented` / 编辑器胶囊 `Tabs` 轨道 **`28–30pt`**（项 `24–26pt`），普通设置 `Switch` **`28×16pt`**（ON 态草绿 + 白描边 `knobOn`），`Checkbox` **`16×16pt`**（草绿底 + `#13160c` 勾号），`Input` / **定制 NSH `Select`（绝不使用丑陋的原生浏览器下拉箭头！）** **`28–30pt`**（按内容定宽：端口/MTU `88pt`、紧凑 `Select` `160–200pt`、CIDR `180pt`、IP/主机名 `220pt`、URL `280pt`），`FilterChip` **`24pt`**，`DataTable` 虚拟化行高 **`32pt`**；
  - **NSH 草绿 Primary 克制与对比度红线**：每屏仅唯一主提交/首启 CTA 使用 NSH 草绿实色 `primary`（`#c6ef6a`/`#c4ec6a` + `#13160c` 深墨字 + `primary-border`）；浅底强调文字/图标一律用 `accent-ink`（`#3f7306` Light / `#c6ef6a` Dark），**严禁白底画 `#c6ef6a` 字**；翡翠绿 `status-connected`（`#0d734a` / `#45d49a`）专职遥测圆点与 P2P 徽章；次级按钮用 Raised `default` 或 `ghost`；
  - 交互物理与键鼠：按钮保持 `cursor: default`（仅外链 `cursor: pointer`），按压 `150ms ease-out` + `scale(0.97)`（图标 `0.92`，受 `reduceMotion` 保护），右键 `ContextMenu`，全局 `keymap`（`Cmd/Ctrl+K`, `Cmd/Ctrl+,`, `Cmd/Ctrl+N`, `Cmd/Ctrl+1..3`, `Cmd/Ctrl+S`），OS 菜单栏 `Tray`（macOS 遵循 #2918 不设悬停 tooltip），`LoginItem` 开机自启。

### 4.5 三端壳层横向对照表

| 特性 | Phone (`Compact < 600pt` · 真 C 端原生移动) | Tablet / Foldable (`Medium 600..900pt`) | Desktop / 2-in-1 (`Expanded >= 900pt` · `nsh-music` 壳) |
|---|---|---|---|
| **主导航** | **毛玻璃原生 `TabBar`**（`blur(24px)`，无椭圆底块，二级 Push 页自动隐藏） | **通顶边缘 `72pt` `NavRail`**（`y=0..bottom`，单层导航） | **全高通顶 `232pt` `Sidebar`**（`y=0..bottom` 于红绿灯下，顶含 `⌘K` 搜索，3 工作区 + 网络列表 + 底 `设置 ⌘,`） |
| **顶部栏** | **`28pt Bold` 原生大标题**（静止透明无底线，滚动收拢毛玻璃 + 圆形 `+`） | 无跨屏 SaaS 顶栏，Detail 顶部简洁上下文栏 | 右侧 `y=0` **无框 `44pt` 拖拽顶栏**（仅滚动显现发丝线；无居中大搜索框，无伪造窗内 `[托盘]` 键） |
| **表面与边框** | **100% 无外框 `18–20pt` 连续卡片**（Light `#f2f2f7`→`#fff` / Dark `#0c0e12`→`#1a1d24`，仅组内 `0.5px` 内缩线） | 柔和明度分层 + 极轻发丝线卡片（`SectionHead` 在卡外） | 柔和明度分层 + 极轻发丝线 `16pt` 卡片（`rgba(16,19,25,0.07)` L / `rgba(255,255,255,0.08)` D，`SectionHead` 在卡外） |
| **主连接控制** | 无框 Hero 顶右 **`52×30pt` 草绿 `MasterSwitch`** + 柔和右上草绿光晕 | 轻盈 Hero 顶右 **`48×28pt` 草绿 `MasterSwitch`** + `⋯` NSH Menu | 轻盈 Hero 顶右 **`44×24pt` 草绿 `MasterSwitch`** + 柔和连接光晕 + `编辑` + `⋯` |
| **首页信息密度** | 无框 Hero（IP 胶囊 + `↓/↑` 速率行，**图表移入推入式 `连接详情`**）+ 纯净 `56pt` `我的网络`（零绿底、单 `✓`） | 左栏纯净配置列表；右栏连接卡 + 卡外 `SectionHead` 紧凑 3 行 `活跃节点`（折痕避让） | 轻盈 C 端 Hero（IP 胶囊 + 内联速率 + 无框波形图 + 折叠 `连接详情`，**零 5 列 KPI 网格**）+ 卡外 `SectionHead` `活跃节点` |
| **设置页** | 原生无框 Inset Grouped Settings + Bottom `Sheet` / Push 子页 | 单栏或折痕分列设置组 | **独立 `760×560pt` macOS 偏好子窗**（单一 `192pt` 分类侧栏 + 居中分组行，**零双侧栏**） |
| **配置编辑器** | `NavStack` Push 原生分组表单（顶 `取消`/`保存` + 隐藏 `TabBar` + 5 钻取子页） | 单栏 NSH 胶囊 `Tabs` + 水平分组行（`Checkbox 20pt`） | **单一主侧栏** + 无框 `44pt` 吸顶栏（按需 `TOML 预览`）+ 居中 `680pt` **NSH 胶囊 `Tabs`** + 水平分组行（定制 `Select` / `Checkbox 16pt` / `32pt` 表） |
| **节点/路由展示** | 3 段分段器 + 无框 Inset Grouped 两行列表 Push 详情 | 4 子 Tab + 2 列卡片网格（折痕避让） | 无框 `44pt` 顶栏 + 贴边 `36pt` 集成工具栏 + 贴边 6 列 `DataTable` + `380pt` Inspector |
| **浮层与弹窗** | 100% 原生 Bottom `Sheet`（`16pt` 顶圆角 + `36×4pt` grabber，详见 §4.6） | 紧凑 NSH `Dialog` / 锚定 `Menu`·`Popover` / 右侧 `360pt` `Sheet` | 独立偏好子窗 / 紧凑 NSH `Dialog` / 锚定 `Menu`·`Popover` / `520pt` `Command` / OS 菜单栏 `Tray` |

### 4.6 NSH `0.11.0` 浮层与弹窗统一规范（同步 `01-*` §2.6.4）

所有弹窗、菜单、抽屉与提示条共享同一 NSH 浮层材质（`var(--popover)` + `1px solid var(--border)` + 分层浮层投影 + `var(--scrim)` 遮罩，绝不使用卡片阴影或散乱自造圆角），并严格遵守键盘可访问性（`Esc` / 遮罩关闭、关闭后焦点返回触发控件、`Command` 与 `Menu` 支持 `↑`/`↓`/`Enter` 导航）：

| 浮层类型 | 适用场景 | Desktop / Tablet 精确几何与解剖 | Phone (`< 600pt`) 形态 | 动效与交互契约 |
|---|---|---|---|---|
| **`Dialog` / `AlertDialog`** | 切网/删除确认、添加 WG 客户端（`380–400pt`）；新建/导入、分享 QR（`480–520pt`） | **严格 3 段解剖**：`Header`（`12×16pt` pad，`15pt semibold` 标题 + 可选 `12.5pt` 副标题 + 右上 `24×24pt` ghost `×`）、`Body`（`16pt` 内边距，`12pt` 间距，`max-height` 内独立滚动）、`Footer`（`10×16pt` pad，`1px` 顶细线，右对齐：`取消` raised neutral 在左、唯一 `Primary`/`Destructive` 提交键在右，桌面 `28pt` 按钮，用简洁动词如 `删除`/`切换隧道`）；圆角 `12pt`；`aria-modal="true"` + `aria-labelledby` | **禁止桌面居中大盒弹窗！** 一律降级为原生 Bottom `Sheet`（破坏性确认用带红字项的 Bottom Action `Sheet`，或在规避鸿蒙 `showAlertDialog` 无红键限制时用紧凑自定义 `Dialog`） | `150ms cubic-bezier(0.16, 1, 0.3, 1)` `scale(0.96→1)` 缩放淡入（`prefers-reduced-motion` 回退 `0ms`）；`Esc`/遮罩关闭 + 焦点恢复 |
| **`Menu` / `ContextMenu`** | Hero `⋯` 溢出菜单、Sidebar 右键菜单 | `10pt` 外圆角 + **`4pt` (`p-1`) 内边距** + 同心 **`6pt` 行圆角**；行高 **`26–28pt`**（`px 8pt`, `gap 8pt`, `13pt` 字号，`14pt` 静默图标，右对齐 `11.5pt text-faint` 快捷键提示，`1px` 水平分隔线 `my-1 mx-1`，破坏项 `var(--status-error)`）；自动视口边界防裁切（viewport clamping）；打开期间触发按钮保持 `selected` 视觉反馈 | 原生 **Bottom Action `Sheet`**（**无冗余 `×` 关闭顶栏**）：分组行高 **`46pt`** + `1px` 内缩分隔线 + 红字破坏项 + 底部独立全宽 `取消` 行 | 桌面 `150ms` `PopIn` 锚定浮出 + `↑`/`↓`/`Enter`/`Esc` 键盘导航；Phone `280–300ms` 底部弹性滑出 |
| **`Popover` / `?` 帮助 / `Tray Popover`** | 表单 `?` 帮助说明、Desktop 托盘浮窗 | `?` 帮助 Popover：`max-width 260pt`、`10pt` 圆角、`10×12pt` 内边距、`12.5pt` 正文、视口防裁切；`Tray` 浮窗：**`268pt` 宽**、`10pt` 圆角、`p-1` 框、`26×15pt` 紧凑开关、`28pt` 操作行、`1px` 分隔线 | `?` 帮助说明不以桌面按钮墙呈现（优先 `12pt` 节尾注释，复杂项点击打开 Bottom `Sheet`） | `150ms` `PopIn`；点击外部或 `Esc` 关闭；触发按钮在打开态保持 `selected`/`open` 视觉反馈 |
| **`Sheet` (Bottom / Side)** | Phone 全量浮层；Tablet 右侧 `360pt` Peer Inspector | Tablet 侧抽屉：`360pt` 宽，内侧 `16pt` 圆角，全高 `var(--card)`/`var(--popover)` + `1px` 边框与浮层投影 | Phone 底部贴边 `Sheet`：**`16pt` 顶圆角**、居中 **`36×4pt` grabber**、`var(--scrim)` 遮罩、底部自动避让 `max(16pt, safe_area().bottom)` 与 `keyboard_height()` | `280–300ms cubic-bezier(0.22, 1, 0.36, 1)` 弹性入场（`prefers-reduced-motion` 无位移淡入）；下滑/遮罩/系统返回手势关闭 |
| **`Command` 命令面板** | Desktop / Tablet 外接键盘 `Cmd/Ctrl+K` | 居中偏上三分之一处，宽 **`520pt`**、`12pt` 圆角；顶部无框 **`42pt` 搜索栏** + `ESC` 键帽、`1px` 分隔线、`4pt` 列表内边距 + `11pt semibold text-faint` 分组标题（`网络`/`节点`/`操作`）、**`30pt` 分组行**（`6pt` 圆角，实时 `↑`/`↓`/`Enter` 选中高亮 + 自动滚入视口）、底部 **`28pt` 快捷键提示条**（`↑↓ 选择 · ↵ 执行 · Esc 关闭`） | 不启用（由各页内搜索框承担） | `150ms` 缩放淡入；回车执行后关闭并恢复焦点 |
| **`ToastStack`** | 复制成功、连接异常、保存/导出反馈 | 紧凑胶囊条：**`min-height 34pt`、`max-width 320pt`、`7×12pt` 内边距、`8pt` 圆角**、`var(--popover)` + `1px solid var(--border)` + `14pt` 语义状态图标 + 浮层投影、`role="status" aria-live="polite"`；安全避让 Desktop `TitleBar` | 同款紧凑规格，安全悬浮于 Phone `TabBar` 与 `safe_area().bottom` 之上（不遮挡导航与主控） | 非阻塞自动消隐（错误态延长或支持手动 `×` 关闭） |

---

## 5. 逐屏布局规范与三端空间线框图

> **线框图阅读约定**：以下所有 ASCII 线框图严格对应各端参考分辨率（Phone `390×844`、Tablet 竖屏 `820×1024` / 折叠展开 `1024×768`、Desktop `1360×840`），并标注对应的 `nsh 0.11.0` 组件与 `theme.json` 语义 Token。

---

### Screen 1 — 网络总览与运行态 (`Networks & Overview`)

#### 1.1 C 端视觉层次、统一草绿主开关与极简总览规范
彻底贯彻 NSH 第一原则（*清晰优先于个性*），全端摒弃 B 端监控大盘（5 列 KPI 竖格、生硬线框、双绿割裂），落地 **「统一 NSH 草绿 Hero 主开关 + 轻盈明度分层 + 消费级呼吸感」**：

- **全端统一焦点 — Hero 顶右 NSH 草绿 `MasterSwitch` + 柔和连接光晕**：
  - 视觉规格：**`44×24pt`**（Desktop）/ **`48×28pt`**（Pad）/ **`52×30pt`**（Phone），置顶于 Hero 右上角，0.2 秒第一眼定位；
  - **统一品牌绿**：ON 态轨道使用 **NSH 草绿 `var(--primary)`（`#c6ef6a` / `#c4ec6a` + `primary-border` + 白色 `knobOn`）**，并在已连接态于 Hero 右上角漫开柔和的 `primary-tint` 径向光晕；翡翠绿 `status-connected`（`#0d734a` / `#45d49a`）专职遥测状态点与 `P2P` 胶囊，零双绿冲突；异步过渡态锁定 `aria-busy="true"` + 微旋；
  - 技术元信息（IPv6、NAT、STUN、加密算法、ZSTD、Noise、TUN）默认折叠在 `连接详情 ▾`（Desktop/Pad）或推入式 `连接详情 ›`（Phone）中，零首屏 6 徽章墙。
- **Desktop (`Expanded · 1360×840` · 真 `nsh-music` C 端桌面)**：
  1. **通顶 `232pt` 左侧栏 (`y=0..bottom`) + 右侧无框 `44pt` 拖拽顶栏**：零跨屏 SaaS 导航条、零居中大搜索框、零窗内伪造 `[托盘]` 按钮；`⌘K` 搜索内嵌于侧栏顶部，`设置 (⌘,)` 位于侧栏底部并打开独立偏好子窗；
  2. **卡片 1 — 轻盈 C 端连接主卡**（`16pt` 连续圆角、极轻发丝线 `rgba(16,19,25,0.07)`、连接态柔和右上草绿光晕、**彻底移除 5 列 B2B KPI 竖格**）：
     - **顶栏**：左 `家庭内网`（`● 已连接 · 04:28`） | 右 **草绿 `MasterSwitch` (`44×24pt`)** + 静默 `编辑` + `⋯` NSH `Menu`；
     - **主态信息行**：左侧清晰可点复制 **虚拟 IP 胶囊**（`10.126.126.14/24 [⧉]`） | 右侧洁净内联实时速率（`↓ 4.82 MB/s  ↑ 1.36 MB/s`）与可点跳转 `6 节点 · 2 路由 →`；
     - **纤细无框波形图**（`100pt` 高，直接融入主卡）+ 底部默认折叠 `连接详情 ▾`。
  3. **区块 2 — 卡外 `SectionHead`（`活跃节点` + `查看全部 →`）+ 轻盈列表卡**（仅展示 Top 4 行，单枚简洁路径标签，绝不把标题锁死在生硬边框盒子里）。
- **Tablet / Foldable (`Medium · 1024×768` / `820×1024`)**：
  - 保留 Pad 广受好评的 **通顶 `72pt` 左侧 `NavRail` (`y=0..bottom`) + 折痕避让双栏**；左栏仅放纯净配置列表 + `+ 新建`，右栏采用同款草绿主开关连接主卡 + 卡外 `SectionHead` 引领的紧凑 3 行 `活跃节点`。
- **Phone (`Compact · 390×844` · 真 iOS 26 / HarmonyOS Next C 端移动)**：
  1. **`28pt Bold` 原生大标题顶栏**：透明无底线，`网络` + 右侧圆形 `34pt` 柔和 `+` 按钮（`44pt` `hitSlop`），滚动平滑收拢毛玻璃顶栏；
  2. **无外框 `20pt` 轻盈连接主卡**（Light `#f2f2f7`→`#ffffff` / Dark `#0c0e12`→`#1a1d24`，连接态右上柔和草绿径向光晕）：
     - **顶行**：左 `家庭内网`（`20pt bold` + `● 已连接 · 04:28`） | 右 **触感草绿 `MasterSwitch` (`52×30pt`)**；
     - **中行**：可轻触复制的大号虚拟 IP 胶囊（`10.126.126.14/24 [⧉]`）+ 简洁两列实时速率（`↓ 4.82 MB/s` | `↑ 1.36 MB/s`）；**将折线图移入推入式 `连接详情` `NavPage`**，让手机首屏从容透气；
     - **底行（`0.5px` 极轻发丝线）**：左 `连接详情 · 6 节点 · 2 路由 ›`（Push 全屏页含实时折线图）| 右 `⋯`（Bottom Action `Sheet`）；
  3. **卡外节头 `我的网络` + 无外框 `20pt` 单选分组列表**：`56pt` 舒展行高，**零浑浊绿底色、零 4 重绿标堆砌**，每行仅保留状态点 + 清晰主副标题 + 行尾单枚 `✓`；底部采用**毛玻璃原生 `TabBar`**（无椭圆形底块）。
- **状态同步与 `${ENV}` 权限边界**：`${ENV}` 只读配置仍允许通过顶右 Master Switch / Sidebar 图标 / OS 菜单栏 Tray 启停，仅锁定配置编辑器内表单字段。

#### 1.2 三端空间线框图

```text
┌───────── Phone (Compact · 390×844 · 无外框 C 端移动) ─────────┐
│ [Safe Area Top / Cutout]                                      │
│ 网络                                                  ( + )   │  <- 28pt Bold 原生大标题 (无底线 · 滚动毛玻璃)
│                                                               │     右侧 34pt 圆形柔和按钮 (44pt hitSlop)
│   ╭───────────────────────────────────────────────────────╮   │  <- 100% 无外框 20pt 连续圆角卡片 (零 1px 灰框!)
│   │ 家庭内网                                  [═══●]      │   │     连接态右上漫开柔和草绿光晕 + 52×30pt 草绿开关
│   │ ● 已连接 · 04:28                           (草绿)     │   │
│   │                                                       │   │
│   │ [ 10.126.126.14 /24  ⧉ ]                              │   │  <- 轻触即复制虚拟 IP 胶囊
│   │ ↓ 4.82 MB/s            ↑ 1.36 MB/s                    │   │  <- 舒展 2 列速率 (折线图移入推入式「连接详情」!)
│   │ ───────────────────────────────────────────────────── │   │     0.5px 内缩发丝线
│   │ 连接详情 · 6 节点 · 2 路由 ›                   [ ⋯ ]  │   │  <- Push 连接详情页 | Bottom Action Sheet
│   ╰───────────────────────────────────────────────────────╯   │
│                                                               │
│   我的网络                                                    │  <- 卡外 SectionHead
│   ╭───────────────────────────────────────────────────────╮   │  <- 100% 无外框 20pt 分组卡片 (零浑浊绿底!)
│   │ ● 家庭内网                                        ✓   │   │     56pt 行高 · 仅状态点 + 标题 + 单枚 ✓
│   │   10.126.126.14 · 6 节点                              │   │
│   │   ─────────────────────────────────────────────────── │   │     0.5px 内缩线 (left: 16/52pt)
│   │ ○ 工作室主机                                          │   │
│   │   自动 DHCP · 延迟优先                                │   │
│   │   ─────────────────────────────────────────────────── │   │
│   │ ○ 游戏加速网                                          │   │
│   │   临时凭证 · 剩余 18 小时                             │   │
│   ╰───────────────────────────────────────────────────────╯   │
│                                                               │
│                       (充裕留白呼吸空间)                      │
├╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┤  <- 毛玻璃原生 TabBar (blur 24px · 0.5px 顶发丝线
│     网络●           节点            诊断            设置      │     无椭圆底块 · 22pt 图标 + 10.5pt accent-ink)
│ [Safe Area Bottom Home Indicator]                             │
└───────────────────────────────────────────────────────────────┘

┌─────────────────── Tablet / Foldable Unfolded (Medium · 1024×768 · 保留通顶 Rail + 折痕避让) ───────────────────┐
│ ┌──────────┐ ┌────────────────────────────────────┐┆┌──────────────────────────────────────────────────────────┐│
│ │ [Logo]   │ │ 我的网络 (3)               [+ 新建]│┆│   ╭──────────────────────────────────────────────────╮   ││
│ │          │ │ ╭────────────────────────────────╮ │┆│   │ 家庭内网                         已连接 [═══●][⋯]│   ││
│ │ [● 网络] │ │ │ ● 家庭内网                 ✓   │ │┆│   │ ● 04:28 · 柔和草绿光晕                   (草绿)  │   ││
│ │ [  节点] │ │ │   10.126.126.14 · 6 节点       │ │┆│   │ [ 10.126.126.14/24 ⧉ ]  ↓ 4.82  ↑ 1.36 MB/s      │   ││
│ │ [  诊断] │ │ │ ────────────────────────────── │ │┆│   │ ▁▂▃▅▆▅▃▂▄▆▇▅▃▂▁▃▄▆▅▄ (无框 92pt 波形图)          │   ││
│ │ [  设置] │ │ │ ○ 工作室主机                   │ │┆│   │ ──────────────────────────────────────────────── │   ││
│ │          │ │ │   DHCP · 延迟优先              │ │┆│   │ 连接详情 ▾                 Full Cone · AES-256   │   ││
│ │          │ │ │ ────────────────────────────── │ │┆│   ╰──────────────────────────────────────────────────╯   ││
│ │          │ │ │ ○ 游戏加速网                   │ │┆│                                                          ││
│ │          │ │ │   临时凭证 · 剩余 18h          │ │┆│   活跃节点 (6)                                查看全部 → ││
│ │          │ │ ╰────────────────────────────────╯ │┆│   ╭──────────────────────────────────────────────────╮   ││
│ │          │ │                                    │┆│   │ ● nas-home     10.126.126.1    P2P      11.4 ms  │   ││
│ │ ──────── │ │ (通顶 72pt Rail · 无 SaaS 顶条)    │┆│   │ ● office-pc    10.126.126.8    Relay(2) 48.2 ms  │   ││
│ │ [⚙ 服务] │ │ (左半屏对齐折痕左缘 bounds.x)      │┆│   │ ● mate70-pro   10.126.126.22   P2P      19.0 ms  │   ││
│ └──────────┘ └────────────────────────────────────┘┆│   ╰──────────────────────────────────────────────────╯   ││
│  72pt Rail             左内容列                    ^ 折痕区 reserved_regions(Division) 不放跨栏控件             │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘

┌────────────────────────── Desktop / PC / 2-in-1 (Expanded · 1360×840 · 全高侧栏 C 端壳) ──────────────────────────┐
│ [● ● ●]            [◧] │  网络                                                                        [+ 新建]    │ <- y=0 无框 44pt 拖拽栏
│                        │                                                                                          │    (仅滚动显现发丝线 ·
│ EasyTier               │    ╭────────────────────────────────────────────────────────────────────────────────╮    │     零 SaaS 顶栏与伪托盘)
│ [ 🔍 快速搜索     ⌘K ] │    │ 家庭内网                                     已连接 [═══●]   [编辑]    [ ⋯ ]   │    │ <- 16pt 轻发丝线 Hero
│                        │    │ ● 运行中 · 04:28:15                                  (草绿 + 柔和右上光晕)     │    │    零 5 列 B2B KPI 网格!
│ ▸ 网络                 │    │                                                                                │    │
│   节点与路由           │    │ [ 10.126.126.14 /24  ⧉ ]            ↓ 4.82 MB/s · ↑ 1.36 MB/s   6 节点 · 2 路由→│    │
│   诊断与日志           │    │                                                                                │    │
│                        │    │    ▁▂▃▄▅▆▅▄▃▂▃▄▅▆▇▆▅▄▃▂▁▂▃▄▅▆▅▄▃▂▃▄▅▆▇▆▅▄▃▂  (无框 100pt 实时吞吐波形图)       │    │
│ ─────────────────────  │    │ ────────────────────────────────────────────────────────────────────────────── │    │
│ 我的网络               │    │ 连接详情 ▾                IPv6 · Full Cone · AES-256-GCM · ZSTD · Noise · utun4│    │
│▸● 家庭内网        [■]  │    ╰────────────────────────────────────────────────────────────────────────────────╯    │
│   10.126.126.14        │                                                                                          │
│ ● 工作室主机      [■]  │    活跃节点 (6)                                                              查看全部 →  │ <- SectionHead 在卡外!
│   10.144.0.8           │    ╭────────────────────────────────────────────────────────────────────────────────╮    │
│ ○ 游戏加速网      [▶]  │    │ ● nas-home                 10.126.126.1            P2P                11.4 ms  │    │
│                        │    │ ────────────────────────────────────────────────────────────────────────────── │    │
│                        │    │ ● office-pc                10.126.126.8            Relay(2)           48.2 ms  │    │
│                        │    │ ────────────────────────────────────────────────────────────────────────────── │    │
│                        │    │ ● mate70-pro               10.126.126.22           P2P                19.0 ms  │    │
│                        │    │ ────────────────────────────────────────────────────────────────────────────── │    │
│ ─────────────────────  │    │ ● hk-relay                 公网中继节点            Server             31.0 ms  │    │
│ ⚙ 设置            ⌘,   │    ╰────────────────────────────────────────────────────────────────────────────────╯    │ <- 点击「设置」打开独立
│ ● EasyTier · Service   │                                                                                          │    760×560pt 偏好子窗!
└────────────────────────┴──────────────────────────────────────────────────────────────────────────────────────────┘
  232pt 全高 Sidebar (y=0)                       Expanded C-Side Workspace (flex-1, y=0)
```

#### 1.3 组件、Token 绑定与状态矩阵
- **核心 NSH 组件**：`Scroll`, `Card` (`src/ui/`, 柔和明度 + 极轻发丝线 / Phone 无外框), `SectionHead`（卡外分组标题）, `EmptyState` (`src/ui/`), `Switch`（Hero 顶右草绿 `MasterSwitch` `44×24`/`48×28`/`52×30pt`，异步 `aria-busy` 锁定）, `Collapsible`（Desktop/Tablet `连接详情 ▾`）, `Plot` + `Area` + `Line`（Desktop/Tablet 融入主卡；Phone 收纳于推入式 `连接详情`）, `Radio` / Checkmark 行（Phone / HarmonyOS 单隧道 `我的网络`）, `Menu`, `Sheet`, `ContextMenu`, `Toast`。
- **Token 绑定**：Desktop/Pad 卡片 `bg-card` + 极轻 `card-border`（`rgba(16,19,25,0.07)` / `rgba(255,255,255,0.07)`，零重线框、零阴影，Hero 圆角 `radius-hero: 16px`）；Phone 卡片 **100% 无外框** `bg-mobile-card` + `radius-mobile-card: 20px` + `glass-surface` 底部栏；**NSH 草绿统一交互主色**（`primary: #c6ef6a`/`#c4ec6a`、`primary-foreground: #13160c`、`primary-border: #9cc43a`/`#8db536`、`primary-tint`、`hero-aura`、`accent-ink: #3f7306`/`#c6ef6a`）统一赋予 **Hero `MasterSwitch` ON + 连接态右上柔和 `hero-aura` 光晕、普通 `Switch` ON、`Checkbox` ON 与局部唯一主 CTA**（**严禁白/浅底画 `#c6ef6a` 字**）；翡翠绿 `status-connected`（`#0d734a`/`#45d49a`）专用于遥测状态点、P2P 徽章与 TUN `Active`；中继/重连 `status-relay`；错误 `status-error`；双线 `traffic-rx`/`traffic-tx`。
- **关键状态矩阵**：
  - *Empty（零配置 · Scenario A）*：不渲染任何空图表、空节点表或 `0/0` 指标条，进入专属轻盈 C 端 Onboarding 画布（详见 **§1.4 Scenario A**），不注入演示脏配置。
  - *Idle（已配置未连接 · Scenario B）*：Hero 保留顶右 `MasterSwitch`（OFF 态），**移除死平直折线图与 `0.00 MB/s` 指标**，替换为简洁的 **配置就绪摘要** + 桌面/平板预检卡（详见 **§1.4 Scenario B**）。
  - *Transitional（`authorizing` / `connecting` / `disconnecting`）*：Hero 顶右 `MasterSwitch` 与同步入口（Sidebar 图标 / OS Tray）同时进入 **`aria-busy="true"` + `disabled`** 锁定态并显示微旋 + 实时态文案，绝不 0ms 假装瞬切。
  - *Active-Healthy*：草绿 `MasterSwitch` + 右上柔和草绿连接光晕 + 翡翠状态点 `● 已连接` + 实时速率与节点速览。
  - *Degraded / Reconnecting / Stale*：Hero 顶部呈现一条克制琥珀色横幅（例：`统计心跳已超过 8 秒未刷新，内核可能受系统后台限制` + `软重连`；`当前所有节点均经中继转发` + `查看节点`）。
  - *Error*：红色告警条展示结构化错误原因（如 `VPN 权限被拒绝`、`DHCP 地址冲突`、`端口 11010 被占用`）+ 精准修复 CTA（`重新授权` / `编辑配置` / `查看日志`）。

#### 1.4 零数据与空闲态三端布局规范（Zero-Data / Empty & Idle States）

> **全局零数据硬红线**：无配置或未连接时，**严禁渲染任何全零折线图、平直火花线、`0.00 MB/s`、`0/0` 指标带或孤立空白表头**；严禁在同一首启屏重复堆砌 3 按钮 + 3 卡片 + 4 条横幅的冗余 CTA；遵循 NSH 草绿高对比红线（主 CTA `#c6ef6a`/`#c4ec6a` 配 `#13160c` 深墨字，浅底徽标/强调文字用 `primary-tint` + `accent-ink #3f7306`）。

##### Scenario A — 首次启动 / `0` 个配置网络（克制 C 端首启画布）

- **Desktop (`Expanded · 1360×840`)**：
  - 全高左侧 `232pt` Sidebar：3 个主导航保持静谧；`我的网络` 下仅留极简提示 `暂无网络`（**不放重复的 `+ 新建` 按钮**，把首启焦点完整交给中央画布）；
  - 中央画布（无框 `44pt` 拖拽顶栏下方，垂直居中 **`max-width: 480pt`**）：
    1. **`56×56pt` 圆形柔和草绿光晕徽标**：无硬边方框，`primary-tint` 柔和圆底 + `24pt` `accent-ink` 矢量组网 SVG；
    2. **温暖简洁标题与单行说明**：`开始使用 EasyTier`（`22pt semibold`）+ `随时随地安全互联你的所有设备。`（`13.5pt muted-foreground`）；
    3. **精炼双动作行（绝不堆 3 按钮！）**：唯一 **NSH 草绿主 CTA `新建网络`**（`lg 34pt`）+ 1 个静默 Raised 次按钮 **`导入配置`**（`md 30pt`）；
    4. **单一 3 行 Inset Grouped `快速开始` 列表**（柔和发丝线单卡内 3 行，无重复 3 卡片与第 4 条横幅）：① `使用社区共享节点 ›`（免费公益节点，开箱即用）· ② `从剪贴板或 TOML 导入 ›`（支持链接、TOML 与 CLI）· ③ `使用临时凭证或控制台 ›`（托管控制台或临时凭证）。
- **Tablet / Foldable (`Medium · 1024×768` 折叠展开折痕避让 / `820×1024` 竖屏)**：
  - 保留 Pad 优秀的通顶 `72pt` 左侧 `NavRail` + `reserved_regions(Division)` 折痕左右均衡分列：**左半屏**放 `56pt` 圆形光晕徽标 + 标题 + `新建网络`（草绿）& `导入配置`（Raised）；**右半屏**放 `快速开始` 3 行轻盈卡片（严禁跨折痕）。
- **Phone (`Compact · 390×844` · 真 C 端移动首启)**：
  - 深邃 OLED `#0c0e12`（Dark）或清爽 `#f2f2f7`（Light）画布 + `28pt Bold` 原生大标题 `网络` 与圆形 `+`；
  - 居中 **`68pt` 圆形柔和草绿光晕徽标**（无硬框！）+ 温暖短标题（`开始使用 EasyTier`）+ 1 行副标题（`随时随地安全互联你的所有设备`）；
  - 触感 **`48pt` 圆角胶囊草绿主 CTA（`新建或加入网络`，`radius: 14–24pt`）**；
  - 卡外节头 `快速开始` + **无外框 `20pt` 分组卡片**（3 行 `56pt`，**极短单行说明，绝不发生 `...` 截断！**）：`社区共享节点`（`免费公益节点，开箱即用`）/ `扫码或导入配置`（`支持链接、TOML 与扫码`）/ `控制台与临时凭证`（`托管控制台或临时凭证`）；底部毛玻璃原生 `TabBar`。

```text
┌───────── Phone (Compact · 390×844 · 零配置) ─────────┐   ┌───────────── Tablet / Foldable (1024×768 · 折痕避让零配置) ─────────────┐
│ [Safe Area Top]                                      │   │ ┌───────┐ ┌───────────────────────────┐┆┌────────────────────────────────┐ │
│ 网络                                         ( + )   │   │ │[●网络]│ │                           │┆│ 快速开始                       │ │
│                                                      │   │ │[ 节点]│ │      ╭────╮               │┆│ ╭────────────────────────────╮ │ │
│                    ╭──────╮                          │   │ │[ 诊断]│ │     (  ⬡  ) (56pt 光晕)   │┆│ │ ⬡ 社区共享节点           › │ │ │
│                   (   ⬡   )  (68pt 圆形草绿光晕)     │   │ │[ 设置]│ │      ╰────╯               │┆│ │   免费公益节点，开箱即用   │ │ │
│                    ╰──────╯                          │   │ │       │ │     开始使用 EasyTier     │┆│ │ ────────────────────────── │ │ │
│                开始使用 EasyTier                     │   │ │       │ │ 随时随地安全互联你的设备  │┆│ │ ⧉ 剪贴板或 TOML 导入     › │ │ │
│          随时随地安全互联你的所有设备                │   │ │       │ │                           │┆│ │   支持链接、TOML 与 CLI    │ │ │
│                                                      │   │ │       │ │ [ ▓▓ 新建网络 (草绿) ▓▓ ] │┆│ │ ────────────────────────── │ │ │
│   ╭──────────────────────────────────────────────╮   │   │ │       │ │      [ 导入配置 ]         │┆│ │ ☁ 控制台或临时凭证       › │ │ │
│   │         ▓▓▓ 新建或加入网络 (48pt 胶囊) ▓▓▓   │   │   │ │       │ │                           │┆│ │   托管控制台或临时凭证     │ │ │
│   ╰──────────────────────────────────────────────╯   │   │ │       │ │ (左半屏对齐折痕左缘)      │┆│ ╰────────────────────────────╯ │ │
│                                                      │   │ └───────┘ └───────────────────────────┘┆└────────────────────────────────┘ │
│   快速开始                                           │   │ 72pt Rail         左半屏主引导         ^ 折痕区       右半屏快速入口       │
│   ╭──────────────────────────────────────────────╮   │   └─────────────────────────────────────────────────────────────────────────┘
│   │ ⬡ 社区共享节点                             › │   │
│   │   免费公益节点，开箱即用                     │   │   ┌──────────────── Desktop / PC / 2-in-1 (1360×840 · 克制零配置) ────────────────┐
│   │   ────────────────────────────────────────── │   │   │ [● ● ●]         [◧] │  网络                                                    │
│   │ ⧉ 扫码或导入配置                           › │   │   │                     │                                                          │
│   │   支持链接、TOML 与扫码                      │   │   │ EasyTier            │                        ╭────╮                            │
│   │   ────────────────────────────────────────── │   │   │ [ 🔍 搜索      ⌘K ] │                       (  ⬡  )  (56pt 圆形草绿光晕)     │
│   │ ☁ 控制台与临时凭证                         › │   │   │                     │                        ╰────╯                            │
│   │   托管控制台或临时凭证                       │   │   │ ▸ 网络              │                   开始使用 EasyTier                        │
│   ╰──────────────────────────────────────────────╯   │   │   节点与路由        │            随时随地安全互联你的所有设备。                │
│     (100% 无外框 · 零截断短文案 · 零 0.00 MB/s)      │   │   │   诊断与日志        │                                                          │
├╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┤   │                     │             [ ▓▓ 新建网络 ▓▓ ]   [ 导入配置 ]            │
│    网络●        节点         诊断         设置       │   │   │ ─────────────────   │                                                          │
│ [Safe Area Bottom]                                   │   │   │ 我的网络            │            快速开始                                      │
└──────────────────────────────────────────────────────┘   │   │ 暂无网络            │            ╭────────────────────────────────────╮        │
                                                           │   │ (无重复 +新建键!)   │            │ ⬡ 社区共享节点  · 免费公益节点开箱即用 › │        │
                                                           │   │                     │            │ ──────────────────────────────────────── │        │
                                                           │   │                     │            │ ⧉ 剪贴板 / TOML · 识别链接与配置       › │        │
                                                           │   │                     │            │ ──────────────────────────────────────── │        │
                                                           │   │ ─────────────────   │            │ ☁ 控制台 / 凭证 · 集中托管或临时凭证   › │        │
                                                           │   │ ⚙ 设置          ⌘,  │            ╰────────────────────────────────────────╯        │
                                                           │   │ ● EasyTier · 就绪   │                  (Centered max-w 480pt · 零重复 CTA)         │
                                                           │   └─────────────────────┴──────────────────────────────────────────────────────────┘
```

##### Scenario B — 已配置网络 · 未连接 / 空闲态（Configured Idle, Zero Live Telemetry）

- **核心改造（彻底消除死图表与 `0.00 MB/s` 噪音）**：
  - **Hero Header**：保持顶右 **`MasterSwitch`（OFF 态）** + 安静状态文案 `已断开`（一触即启）+ `编辑` + `⋯` NSH `Menu`（Phone 为 Bottom Action `Sheet`）；
  - **Hero Body — 配置就绪摘要（Configuration Ready Summary）**：替换原实时速率与死折线图，清晰呈现 4 项就绪参数（`虚拟 IP: 自动 DHCP`、`初始节点: 2 个`、`加密: AES-256-GCM`、`策略: 延迟优先 · 2 路由`）+ 单行引导（`开启右上角开关即刻建立连接`）；
  - **Desktop / Tablet 主卡下方 — 轻盈预检卡（Pre-Flight Readiness）**：卡外 `SectionHead`（`连接预检`）+ 轻盈卡片提示 `未连接 · 开启开关后将实时展示对等节点、P2P 延迟与吞吐率` + 2 个 Raised `default` 按钮（`测试初始节点`、`编辑配置`）；
  - **Phone (`390×844`)**：无外框 `20pt` 空闲 Hero（`52×30pt` 开关 OFF + 紧凑配置就绪摘要 + `编辑配置 · 测试节点 ›` & `⋯`）+ 无外框 `我的网络` 单选列表 + 毛玻璃原生 `TabBar`。

```text
┌───────── Phone (Compact · 390×844 · 空闲态) ─────────┐   ┌────────────── Tablet / Foldable (1024×768 · 空闲态) ──────────────┐
│ 网络                                         ( + )   │   │ ┌─────┐ ┌────────────────────────┐┆┌──────────────────────────────┐ │
│   ╭──────────────────────────────────────────────╮   │   │ │[●网]│ │ 我的网络 (3)    [+新建]│┆│ ╭──────────────────────────╮ │ │
│   │ 工作室主机                         [●═══]    │   │   │ │[ 节]│ │ ╭────────────────────╮ │┆│ │ 工作室主机   已断开 [●═══]│ │ │
│   │ ○ 已断开 · 配置就绪                          │   │   │ │[ 诊]│ │ │ ○ 工作室主机     ✓ │ │┆│ │ 配置就绪              [⋯] │ │ │
│   │                                              │   │   │ │[ 设]│ │ │   DHCP · 延迟优先  │ │┆│ │ ──────────────────────── │ │ │
│   │ 虚拟 IP  自动 DHCP        初始节点  2 个     │   │   │ │     │ │ │ ────────────────── │ │┆│ │ 虚拟 IP: 自动 DHCP       │ │ │
│   │ 加密     AES-256-GCM      策略      延迟优先 │   │   │ │     │ │ │ ○ 家庭内网         │ │┆│ │ 初始节点: 2 个 · AES-256 │ │ │
│   │ ──────────────────────────────────────────── │   │   │ │     │ │ │   静态 IP · 2 子网 │ │┆│ │ 开启右上角开关即刻连接   │ │ │
│   │ 编辑配置 · 测试初始节点 ›             [ ⋯ ]  │   │   │ │     │ │ │ ────────────────── │ │┆│ ╰──────────────────────────╯ │ │
│   ╰──────────────────────────────────────────────╯   │   │ │     │ │ │ ○ 游戏加速网       │ │┆│ ╭──────────────────────────╮ │ │
│                                                      │   │ │     │ │ │   临时凭证         │ │┆│ │ ○ 未连接 · 实时遥测待命  │ │ │
│   我的网络                                           │   │ │     │ │ ╰────────────────────╯ │┆│ │ [测试初始节点] [编辑配置]│ │ │
│   ╭──────────────────────────────────────────────╮   │   │ └─────┘ └────────────────────────┘┆╰──────────────────────────╯ │ │
│   │ ○ 工作室主机                             ✓   │   │   │  Rail           左配置列          ^ 折痕     右空闲主卡 + 预检卡      │
│   │   DHCP · 2 节点 · 延迟优先                   │   │   └───────────────────────────────────────────────────────────────────┘
│   │   ────────────────────────────────────────── │   │
│   │ ○ 家庭内网                                   │   │   ┌────────────── Desktop / PC / 2-in-1 (1360×840 · 空闲态) ──────────────┐
│   │   10.126.126.14 · 2 条子网路由               │   │   │ [● ● ●]         [◧] │  网络                                 [+ 新建]  │
│   ╰──────────────────────────────────────────────╯   │   │ EasyTier            │  ╭────────────────────────────────────────────╮ │
│     (100% 无外框 · 零死火花线 · 零 0.00 MB/s)        │   │   │ [ 🔍 搜索      ⌘K ] │  │ 工作室主机           已断开 [●═══] [编辑][⋯]│ │
├╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┤   │ ▸ 网络              │  │ 自动 DHCP · 2 个初始节点 · AES-256-GCM    │ │
│    网络●        节点         诊断         设置       │   │   │   节点与路由        │  │ 延迟优先 · 开启右上角开关即刻建立连接     │ │
└──────────────────────────────────────────────────────┘   │   │   诊断与日志        │  ╰────────────────────────────────────────────╯ │
                                                           │   │ ─────────────────   │                                                 │
                                                           │   │ 我的网络            │  连接预检                                       │
                                                           │   │▸○ 工作室主机   [▶]  │  ╭────────────────────────────────────────────╮ │
                                                           │   │ ○ 家庭内网     [▶]  │  │ 未连接 · 开启开关后实时展示节点与吞吐率   │ │
                                                           │   │ ○ 游戏加速网   [▶]  │  │       [ 测试初始节点 ]    [ 编辑配置 ]      │ │
                                                           │   │ ─────────────────   │  ╰────────────────────────────────────────────╯ │
                                                           │   │ ⚙ 设置          ⌘,  │    (全高侧栏 · 无框顶栏 · 零全零折线图)         │
                                                           │   │ ● EasyTier · Service│                                                 │
                                                           │   └─────────────────────┴─────────────────────────────────────────────────┘
```

---

### Screen 2 — 节点与路由 (`Peers & Routes`)

#### 2.1 信息层级与 4 子标签设计
顶部提供**当前观察网络选择器**（当运行 >= 2 个网络时可见，带运行色点与在线数）+ 4 个分段子页 `Tabs`：

1. **Tab 1: `节点 (Peers)`**
   - 工具栏：搜索框（匹配 Hostname / Virtual IP / Peer ID / 版本）+ 过滤胶囊（`全部` / `P2P 直连` / `中继 Relay` / `公网节点 Server` / `Overlay`）+ 排序（延迟 / 流量 / 名称）。
   - **克制 6 列默认主表 + Inspector 完整遥测（同时覆盖 P2P 与 Relay 双向延迟）**：
     - **Desktop `DataTable` 默认精简为 6 列**（留白从容、一眼扫读）：**`主机名`**（带 `本机` / `Server` / `Relay` / `临时凭证` 标签）· **`虚拟 IP`**（`font-mono` 点击复制）· **`路径`**（`Local` 灰 / `P2P` 绿 `status-connected` / `Relay(2)` 琥珀 `status-relay` / `Overlay(N)` 蓝）· **`协议`**（`wg`/`quic`/`tcp`/`udp`/`ws`/`wss`/`faketcp`/`derp`，IPv6 自动带 `6` 后缀如 `wg6`）· **`延迟`**（`ms`, `tabular-nums`，**中继节点同样显示路径延迟 `path_latency`!**）· **`下行`**（瞬时/累计下行流量 `↓ RX`）；
     - **深度遥测收敛至 `Peer Detail Inspector`**：`丢包率`（`>= 5%` 琥珀、`>= 15%` 红）、`累计上行 ↑ TX`、`NAT 类型`（10 态 `NatType`）、`核心版本`（`v2.7.2`）、`IPv6` 地址等在点击任意行/卡后于右侧 `380pt` Inspector（Phone Push 全屏详情页）完整呈现，避免桌面主表堆成 10 列拥挤墙！
   - **Peer Detail Inspector（点击任意行/卡触发）**：
     - 节点身份卡（Hostname、Peer ID、Virtual IPv4/IPv6、NAT、版本、安全认证等级 `secure_auth_level`）；
     - **连接明细表（多条 `PeerConnInfo`）**：连接类型（Client/Server）、协议、本地端点 `local_addr` → 远端端点 `remote_addr`（含 `resolved_remote_addr`）、延迟、丢包、收发包数与字节数；
     - **FEC 与路径扩展**：若开启 UDP FEC 展示 `PeerConnFecStats`（恢复包数/修复包率）；若开启 `latency_first` 展示备选下一跳与延迟对比；
     - **该节点广播的子网 (`proxy_cidrs`)**：可一键复制 CIDR 或在网络工具中探测。
2. **Tab 2: `子网路由 (Subnet Routes)`**
   - 统一卡片/表格展示所有路由条目：目标网段（支持 **`192.168.10.0/24 → 10.20.10.0/24` CIDR 映射双段渲染**）、方向（`本机广播 Advertised` / `远端接收 Accepted` / `出口节点 Exit Node (0.0.0.0/0)`）、来源节点（Hostname + Virtual IP）、跳数与路径延迟、以及 **OS TUN 生效状态胶囊**：
     - `已生效 (Active)`（绿）：已写入操作系统路由表 / HarmonyOS `VpnConfig.routes`；
     - `被手动路由覆盖 (Manual Override)`（琥珀）：因本机开启 `manual_routes` 而未生效；
     - `已跳过 / 冲突 (Skipped / Conflict)`（红）：与本地局域网段冲突或 `no_tun` 模式，点击提示解决建议。
3. **Tab 3: `VPN 入口 (WireGuard Portal)`**
   - 未启用态：清晰说明卡片 + 一键跳转编辑器启用 WireGuard Portal；
   - 已启用态：监听地址与公网端点摘要（支持**自定义外部连接端点覆写**，如 DDNS 域名 + 转发端口）+ 上限提示（`已配置 3 / 64 台设备`）+ `+ 添加设备` 按钮；
   - 客户端列表：设备名、分配的虚拟 IP CIDR、状态胶囊（`在线 Online` / `连接中 Connecting` / `离线 Offline` / `错误 Error`）、**补齐官方 GUI 未渲染的实时客户端 `endpoint`、`tunnel_ip` 与 `peer_id`**、绑定 ACL 组标签；操作按钮：`连接配置 & 二维码`、`删除`（带内联或 Dialog 确认）；
   - 添加设备 Sheet/Dialog：设备名（默认 `device-<8hex>`）、自动建议未冲突虚拟 IP（排除本机/所有 Peer/已有 WG 客户端）、前缀长度、ACL 组多选；
   - 分发面板：原生矢量 **SVG QR 码**（`240×240pt` 白色安全底框，保证暗色模式同样可扫！）、`下载 .conf`、`复制配置`、折叠展开完整 WireGuard `.conf` 文本。
4. **Tab 4: `连接器与策略 (Connectors & ACL Stats)`**
   - **Connectors 表**：初始/手动 Peer 连接器 URI + 状态胶囊（`CONNECTED` 绿 / `CONNECTING` 琥珀 / `DISCONNECTED` 红）；
   - **Mapped Listeners**：对外声明的映射监听地址列表；
   - **活跃代理会话 (`ListTcpProxyEntry`)**：TCP / KCP / QUIC 代理源地址 → 目标地址、传输类型、状态（`Connected`/`ConnectingDst` 等）；
   - **ACL 规则命中统计 (`GetAclStats`)**：规则名、命中数据包数、命中字节数（`tabular-nums`）。

#### 2.2 三端空间线框图

> **Phone 移动端专项差异**：不使用 4-Tab 换行栏或多徽章堆叠卡；改用 **3 段原生分段器 (`节点 | 路由 | 入口`, `34pt` 轨道 / `30pt` Tab + `hitSlop`)** + **原生 Inset Grouped 精简两行列表**（左：色点 + 节点名 + `IP · 协议 · P2P/Relay`；右：`11.4 ms ›`），并将「连接器与 ACL」收为下方分组钻取行；点击任意节点 Push 全屏 **`NavPage` 节点详情**（`‹ 节点` 返回，隐藏底部 `TabBar`）。

```text
┌───────── Phone (Compact · 390×844 · 节点列表) ─────────┐  ┌─────── Phone · NavStack Push: 节点详情 ────────┐
│ [Safe Area Top]                                        │  │ [Safe Area Top]                                  │
│ 节点与路由                           [家庭内网 ▾]      │  │ ‹ 节点             nas-home                [⧉]   │
│ ┌────────────────────────────────────────────────────┐ │  ├────────────────────────────────────────────────┤
│ │    节点 (6)     │    路由 (3)    │    入口 (2)     │ │  │ ┌──────────────────────────────────────────────┐ │
│ └────────────────────────────────────────────────────┘ │  │ │ ● P2P 直连                     11.4 ms · 0%  │ │
│ [ 🔍 搜索节点或虚拟 IP...                            ] │  │ │ 10.126.126.1 /24               点击复制 IP   │ │
│ [全部 6] [P2P 4] [中继 1] [Server 1]                   │  │ └──────────────────────────────────────────────┘ │
│                                                        │  │                                                  │
│ 在线节点                                               │  │ 基本信息                                         │
│ ┌────────────────────────────────────────────────────┐ │  │ ┌──────────────────────────────────────────────┐ │
│ │ ● mate70-pro-ohos (本机)                      本机 │ │  │ │ Peer ID                              #4821   │ │
│ │   10.126.126.14 · Full Cone                        │ │  │ │ ──────────────────────────────────────────── │ │
│ │   ──────────────────────────────────────────────── │ │  │ │ UDP NAT                           Full Cone  │ │
│ │ ● nas-home                                11.4 ms ›│ │  │ │ ──────────────────────────────────────────── │ │
│ │   10.126.126.1 · WG6 · P2P                         │ │  │ │ 核心版本                             v2.7.2    │ │
│ │   ──────────────────────────────────────────────── │ │  │ │ ──────────────────────────────────────────── │ │
│ │ ● office-pc                               48.2 ms ›│ │  │ │ 累计流量                     ↑ 1.2G  ↓ 4.8G   │ │
│ │   10.126.126.8 · QUIC · Relay(2)                   │ │  │ └──────────────────────────────────────────────┘ │
│ │   ──────────────────────────────────────────────── │ │  │                                                  │
│ │ ● hk-relay                                31.0 ms ›│ │  │ 底层隧道连接 (2)                                 │
│ │   公网中继 · TCP · Server                          │ │  │ ┌──────────────────────────────────────────────┐ │
│ └────────────────────────────────────────────────────┘ │  │ │ WG6 · 主连接                        11.4 ms  │ │
│                                                        │  │ │ [240e::1]:11011 · 0.0% 丢包 · FEC 已开启       │ │
│ 更多网络信息                                           │  │ │ ──────────────────────────────────────────── │ │
│ ┌────────────────────────────────────────────────────┐ │  │ │ TCP · 备用连接                      24.0 ms  │ │
│ │ 连接器与访问策略 (ACL)            3 在线 · 12 规则 ›│ │  │ │ 203.0.113.8:11010 · 0.0% 丢包                  │ │
│ │ ────────────────────────────────────────────────── │ │  │ └──────────────────────────────────────────────┘ │
│ │ Overlay 节点                                  1 个 ›│ │  │                                                  │
│ └────────────────────────────────────────────────────┘ │  │ 广播子网 (1)                                     │
├────────────────────────────────────────────────────────┤  │ ┌──────────────────────────────────────────────┐ │
│    [网络]       [节点●]        [诊断]        [设置]    │  │ │ 192.168.10.0/24 → 10.20.10.0/24      已生效  │ │
│ [Safe Area Bottom]                                     │  │ └──────────────────────────────────────────────┘ │
└────────────────────────────────────────────────────────┘  │ (二级 Push 页隐藏底部 TabBar · 支持右滑返回)     │
                                                            └────────────────────────────────────────────────┘

┌─────────────────── Tablet (Medium · 820×1024 竖屏 · 2列卡片 + 右滑 Inspector) ───────────────────┐
│ ┌───────┐ ┌───────────────────────────────────────────────────────────────────────────────────┐ │
│ │[网络 ]│ │ 节点与路由 · 家庭内网 Mesh                      [🔍 搜索节点/IP...]               │ │
│ │[●节点]│ │ [ 节点 (6) | 子网路由 (3) | VPN 入口 (2) | 连接器与 ACL ]                         │ │
│ │[诊断 ]│ ├───────────────────────────────────┬───────────────────────────────────────────────┤ │
│ │[设置 ]│ │ ┌───────────────────────────────┐ │ ┌───────────────────────────────────────────┐ │ │
│ │       │ │ │ ● macbook-pro  [本机]         │ │ │ 节点详情 · nas-home                   [×] │ │ │
│ │       │ │ │ 10.126.126.14 · Full Cone     │ │ ├───────────────────────────────────────────┤ │ │
│ │       │ │ └───────────────────────────────┘ │ │ 路径: [P2P]  延迟: 12 ms   丢包: 0.0%     │ │ │
│ │       │ │ ┌───────────────────────────────┐ │ │ 虚拟 IP: 10.126.126.1/24 (点击复制)       │ │ │
│ │       │ │ │ ● nas-home     [P2P]  ★选中   │ │ │ ───────────────────────────────────────── │ │ │
│ │       │ │ │ 10.126.126.1 · wg6 · 12ms     │ │ │ 底层连接 (2)                              │ │ │
│ │       │ │ │ ↑820K ↓3.4M · 代理 1 条       │ │ │ • wg6  [::]:11011 -> [240e::1]:11011 12ms │ │ │
│ │       │ │ └───────────────────────────────┘ │ │ • tcp  192.168.1.5 -> 203.0.113.8     24ms│ │ │
│ │       │ │ ┌───────────────────────────────┐ │ │ ───────────────────────────────────────── │ │ │
│ │       │ │ │ ● office-pc    [Relay(2)]     │ │ │ 广播子网 (1)                              │ │ │
│ │       │ │ │ 10.126.126.8 · quic · 48ms    │ │ │ 192.168.10.0/24 -> 10.20.10.0/24 [已生效] │ │ │
│ │       │ │ └───────────────────────────────┘ │ │ ───────────────────────────────────────── │ │ │
│ │       │ │ (关闭 Inspector 时自动恢复 2 列)  │ │ │ FEC: 已启用 · 修复 14 包 (0.1%)           │ │ │
│ └───────┘ └───────────────────────────────────┴───────────────────────────────────────────────┘ │
│  72pt Rail         节点网格 (2列)                       360pt Right Inspector Sheet             │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘

┌──────────────────────── Desktop / PC / 2-in-1 (Expanded · 1360×840 · 全高侧栏 + 贴边工作区) ────────────────────────┐
│ [● ● ●]        [◧] │  节点与路由 · 家庭内网                                                  [导出]  [+ 新建]       │ <- 无框 44pt 顶栏
│ EasyTier           ├──────────────────────────────────────────────────────┬─────────────────────────────────────────┤
│ [ 🔍 搜索     ⌘K ] │ [ 节点(6) | 子网路由(3) | VPN入口(2) | 连接器与ACL ] │ 节点详情 (380pt)                    [×] │ <- 36pt 集成工具栏
│ ▸ 节点与路由       │ [🔍 搜索名称/IP...]     [全部][P2P][中继][Server]    │ nas-home · Peer #4821                   │
│   网络             ├──────────────────────────────────────────────────────┤ ● P2P · 12ms · 0.0%                     │
│   诊断与日志       │ 主机名        虚拟 IP        路径    协议  延迟 下行 │ 虚拟 IPv4: 10.126.126.1                 │
│ ────────────────── │ ──────────────────────────────────────────────────── │ NAT: Full Cone                          │
│ 我的网络           │ macbook-pro   10.126.126.14  Local   —       —    —  │ 核心版本: v2.7.2                        │
│▸● 家庭内网    [■]  │▸nas-home      10.126.126.1   P2P     wg6   12ms 3.4M │ 认证: Noise 已验证                      │
│ ● 工作室主机  [■]  │ office-pc     10.126.126.8   Relay2  quic  48ms 450K │ ─────────────────────────────────────── │
│ ○ 游戏加速网  [▶]  │ mate70-pro    10.126.126.22  P2P     udp   19ms 1.2M │ 底层隧道连接 (2)                        │
│                    │ hk-relay      —              Server  tcp   31ms 890K │ [wg6] 12ms · 主连接                     │
│                    │                                                      │ 远端 [240e::1]:11011 · ↑1.2G ↓4.8G      │
│                    │ (全高侧栏 + 贴边 36pt 工具栏 + 贴边 6 列 DataTable)  │ [tcp] 24ms · 备用                       │
│ ────────────────── │ ▸ Overlay 节点 (1): Peer #9012 · Owner #4821         │ ─────────────────────────────────────── │
│ ⚙ 设置        ⌘,   │                                                      │ 广播子网: 192.168.10.0/24 [已生效]      │
└────────────────────┴──────────────────────────────────────────────────────┴─────────────────────────────────────────┘
```

#### 2.3 组件、Token 绑定与子视图空态矩阵（Scenario C · 零孤立表头）
- **核心 NSH 组件**：`Tabs`, `DataTable`（Desktop 全宽贴边呈现，顶部集成 `36pt` 单条工具栏，零卡片套卡片双边距；37 个原生能力含虚拟化、列宽拖拽、排序、行选）, `List`（Phone/Tablet 列表与卡片）, `Input`, `ToggleGroup`, `Sheet` / `ResizablePanel`, `Svg`（QR 码）, `Collapsible`（Overlay 节点）, `EmptyState`（统一空态容器）。
- **Token 绑定**：`P2P` 胶囊使用 `status-connected` / `status-connected-tint`；`Relay(N)` 使用 `status-relay` / `status-relay-tint`；`Active` TUN 路由用 `status-connected`、`Manual Override` 用 `status-warn`、`Skipped` 用 `status-error`；空态唯一主 CTA 使用 NSH 草绿 `primary`（`#c6ef6a`/`#c4ec6a` + `#13160c`），空态徽标使用 `primary-tint` + `accent-ink`（`#3f7306` / `#c6ef6a`）；所有 IP/端口/延迟/丢包/字节强制 `font-mono tabular-nums`。
- **零孤立表头硬红线（Scenario C）**：当任一子标签或搜索/筛选结果为 `0` 条时，**严禁在空白上方残留孤立列头栏（如 `主机名 | 虚拟 IP | 路径 | 协议 | 延迟 | 下行`）**！必须以统一 `EmptyState`（`40–44pt` `primary-tint`/`muted` 图标 + 标题 + 1 行原生说明 + 明确 CTA）完整替换整个表格区域：

| 子视图与场景 | 保留上下文（顶部） | 空态主标题与简洁说明 | 主 / 次动作按钮 |
|---|---|---|---|
| **节点 — 当前网络未连接** | 观察网络选择器 + 4 子 Tab（Phone 3 段） | **当前网络未连接**<br>`连接「<网络名>」后，将在此实时显示对等节点、P2P/中继路径与延迟。` *(若尚无任何配置，提示 `暂无网络配置` + 主 CTA `新建网络`)* | 草绿主 CTA **`连接 <网络名>`** · Raised `编辑配置` |
| **节点 — 已连接但 `0` 远端节点（Standalone / 首台上线）** | 紧凑 **本机节点摘要条**（本机名 · 虚拟 IP `[⧉]` · NAT · `● 本机在线`，绝不隐藏本机 IP） | **暂无其他在线节点**<br>`本机已接入网络，将配置或二维码分享给其他设备即可自动组建隧道。` | 草绿主 CTA **`分享配置 / 二维码`** · Raised `编辑初始节点` |
| **子网路由 — `0` 条路由** | 顶部子 Tab 栏 | **未配置或未收到子网代理路由**<br>`在配置中添加本地网段以向网络广播，或等待其他节点宣布子网与出口路由。` | 草绿主 CTA **`前往配置子网代理`** *(直达编辑器「路由与入口」)* |
| **VPN 入口 — 未启用** | 顶部子 Tab 栏 | **WireGuard VPN 入口未启用**<br>`启用后，手机或路由器可通过标准 WireGuard 客户端扫码接入本网。` | 草绿主 CTA **`在配置中启用 VPN 入口`** *(直达编辑器「路由与入口」)* |
| **VPN 入口 — 已启用但 `0` 台客户端** | 紧凑监听摘要条（`监听 0.0.0.0:22022 · 0 / 64 台设备`） | **尚未添加 WireGuard 客户端**<br>`为需要接入的设备分配虚拟 IP 与密钥，支持导出 .conf 与二维码扫码。` | 草绿主 CTA **`+ 添加首个客户端`** |
| **连接器与策略 — `0` 条 ACL 规则** | 若存在活跃连接器保留连接器列表，策略区无空表头 | **未启用访问控制策略（默认放行）**<br>`当前允许所有已认证节点互通；可按端口、节点或速率限制配置访问策略。` | 草绿主 CTA **`配置 ACL 规则`** *(直达编辑器「转发与策略」)* |
| **节点搜索 / 筛选 `0` 匹配** | 保留上方搜索框与已激活筛选胶囊（不丢失筛选上下文），隐藏表格列头 | **未找到匹配结果**<br>`当前搜索关键词或筛选条件下没有符合的节点。` | Raised / 草绿 CTA **`清除筛选条件`** *(一键重置搜索与筛选)* |

---

### Screen 3 — 配置编辑器、新建导入与分享 (`Config Editor, Onboarding & Share`)

#### 3.1 完整 EasyTier `v2.7.2` 配置字段映射总表与原生 NSH 桌面表单解剖

所有配置项完整覆盖 EasyTier `v2.7.2` 协议能力，并在三端按原生 NSH 控件与表单解剖组织（彻底消除 Web 后台多列大表单盒与撑满宽度的输入控件）：

- **Desktop (`Expanded` · 单一主侧栏 + NSH 胶囊 `Tabs` 链接配置编辑器，彻底消灭双侧栏嵌套！)**:
  1. **顶栏 — 无框 `44pt` 吸顶编辑条（`y=0`，仅滚动显现发丝线，零无关全局按钮）**：
     - 左侧：`‹ 返回`（ghost）+ 网络显示名（`15pt semibold`）+ 有修改时显现安静的 `未保存` 提示点；
     - 右侧：**按需折叠的 `TOML 预览` 分栏切换开关（默认收起，绝不永久挤压表单宽度！）** + `仅保存`（Raised `default`，仅运行中实例修改时可见）+ **NSH 草绿主按钮 `保存` / `保存并重连`**（`primary: #c6ef6a`/`#c4ec6a` + `#13160c`）+ `⋯` NSH `Menu`（收纳 `导入 TOML` / `分享配置` / `删除配置`）。
  2. **零第二侧栏 — 居中 `680pt` 单一 NSH 胶囊 `Tabs`（`30pt` 轨道，对齐 `nsh-gallery-ui/look/tabs.tsx`）**：
     - `基础` · `路由` · `传输` · `转发与 ACL` · `TOML`；
     - 保持左侧仅有唯一的 `232pt` 主应用侧栏，**绝不出现双垂直侧栏并排**；右侧 `TOML 预览` 分栏（`360pt`）仅在用户主动点亮顶栏开关时展开。
  3. **居中 `max-width: 680pt` 单列水平分组行（`SectionHead` 在卡外 + 轻盈发丝线卡片）**：
     - 分组标题浮于卡片外部，分组容器使用 `bg-card` + 极轻 `surface-line` 发丝线（`14–16pt` 圆角），内部行以 `1px` 内缩发丝线分隔，严格采用 **`[左：标签 + 至多 1 行简洁说明] | [右：右对齐紧凑 28pt 控件]`**；
     - **内容自适应控件宽度 & 定制 NSH `Select`**：端口 / MTU / 线程数 **`88pt`**、**定制 NSH `Select` 触发器（绝不使用原生浏览器箭头！）`160–200pt`**、CIDR **`180pt`**、虚拟 IP / 主机名 / 名称 **`220pt`**、节点 URI / URL / 密钥 **`280pt`**；2–3 项互斥选项一律用 NSH **`SegmentedControl`**；延迟保存布尔项统一使用 **`16×16pt` 草绿 `Checkbox`**（Tablet `20×20pt`）；
     - **紧凑 `32pt` 内嵌清单表**：初始节点、子网代理、端口转发、ACL 规则以 **`32pt` 紧凑内嵌表**（悬停行尾删除 + 表底内联 `+ 添加` 与快捷入口）呈现，零堆叠 Web 卡片。
  4. **产品文案纯净红线**：所有界面标签与副标题仅表达清晰的产品意图，**严禁把研发/规格元注释写入 UI**。
- **Tablet (`Medium`)**：保持通顶 `72pt` 左侧 `NavRail`，右主区采用居中 NSH 胶囊 `Tabs` + 单列水平分组行与内容定宽控件（延迟保存用 `Checkbox 20pt`，零双侧栏）。
- **Phone (`Compact`)**：使用 `NavStack` Push 原生分组设置表单（顶部左 `取消` / 右 `保存`，隐藏底部 `TabBar`）：首屏仅呈现 `网络身份`、`虚拟地址`、`初始节点 (N 个 ›)` 与 **`高级配置` 4 条钻取行**（`路由与入口 ›` / `传输与加密 ›` / `转发与策略 ›` / `TOML 源码 ›`），每条钻取行 Push 对应聚焦子页；Phone 分组表单行按 iOS/HarmonyOS 惯例保留原生 `Switch`（整行可点，无冗余 `hitSlop`），顶栏明确展示 `未保存` 提示并由右上 `保存` 提交；说明文字使用分组下方的 **`12pt muted-foreground` 节尾注释**。
- **联动禁用与 `${ENV}` 只读边界**：
  - 依赖联动（三端一致）：`dhcp` 开启禁用静态 IPv4/掩码；`enable_ipv6` 关闭禁用 `dhcpv6`/静态 IPv6；`enable_encryption` 关闭禁用/弱化 `encryption_algorithm` 选择行；`vpn_portal`/`socks5`/`acl` 关闭时禁用或折叠对应子项；
  - `${ENV}` 只读权限：依据 `ConfigFilePermission` 锁定编辑器内全部输入框、`Checkbox` 与 `Switch`（`disabled`, `aria-disabled="true"`, `opacity: 0.4`）并在顶部提供 `复制为本地可编辑配置`，同时**保持 Hero / Sidebar / Tray 的连接启停能力可用**。

| 分组 | UI 控件标签、类型与桌面推荐宽度 *(表内 `Bool` = 桌面·平板 `Checkbox` / 手机 `Switch`)* | 对应 EasyTier `v2.7.2` 字段（Proto / TOML） | 默认值与工程映射 / 特殊规则 *(仅供工程实现参考，非界面文案)* |
|---|---|---|---|
| **1. 基础连接 (`Basic`)** | 配置显示名 (`Input 220pt`) | 元数据 `display_name` / `instance_name` | 仅本地显示，不改变 `network_name`；新建时留空自动跟随网络名 |
| | 网络名称 (`Input 220pt`, 必填) | `network_identity.network_name` | 默认空，不静默落盘 `"easytier"` |
| | 身份认证 (`SegmentedControl`) | `共享密钥` \| `临时凭证` | 切换「临时凭证」时显示 `credential_secret` (`Input 280pt` 密码遮罩)，底层编译为 `network_secret = None` + `secure_mode = { enabled: true, local_private_key }` |
| | 网络密钥 (`Input 280pt` 遮罩 + 眼标 + 生成) | `network_identity.network_secret` | 共享密钥模式展示；支持一键生成随机密钥 |
| | 安全模式 (`Bool`) | `secure_mode.enabled` (+ 展开 `local_private_key` / `local_public_key`) | 默认 `false`；通过 Noise 协议验证节点身份并加密握手 |
| | 虚拟 IPv4 (`SegmentedControl` + 条件输入) | `dhcp` (`自动 DHCP` \| `静态 IP`) | 自动 DHCP 时可展开 `dhcp_ipv4_cidr` (`Input 180pt`)；静态 IP 时填写 `virtual_ipv4` (`Input 160pt`) + `/` + `network_length` (`Input 64pt`, `1..32`, 默认 `24`) |
| | 初始节点 (`32pt` 内嵌表) | `peer[]` (`uri` + 可选 `peer_public_key`) | 支持 `tcp/udp/wg/ws/wss/quic/faketcp/derp/http/https/txt/srv`；`ws/wss/http/https` 显示 `path`；支持每条固定 `peer_public_key`；表底附 **`+ 添加节点`**、**`社区共享节点`** 与 **`导入 DERP Map`**；留空即独立等待（Standalone） |
| **2. 路由与入口 (`Routing & Portal`)** | 本机主机名 (`Input 220pt`) | `hostname` | 留空默认使用 OS 主机名（最长 32 字符） |
| | 子网代理 (`32pt` 内嵌表) | `proxy_network[]` (`cidr 180pt`, `mapped_cidr 180pt`, `allow`) | 表底提供 **`探测本地网段`** 一键芯片与 **`+ 添加子网`**；支持 `real -> mapped` CIDR 映射与访问白名单 |
| | 启用 IPv6 (`Bool` + 折叠子项) | `flags.enable_ipv6`（兼容 `!disable_ipv6`） | 默认开启；关闭时禁用静态 `ipv6` (`220pt`) 与 `dhcpv6`；展开支持 `dhcp_ipv6_cidr`、`ipv6_public_addr_auto`、`ipv6_public_addr_provider` 与 `ipv6_public_addr_prefix` |
| | 手动路由 (`Bool` + `32pt` 内嵌 CIDR 表) | `routes[]` | 开启时在分组下方显示琥珀提示：`开启手动路由将忽略远端自动广播的子网与 WireGuard 路由。` |
| | 出口节点 (`Bool` + 优先级列表) | `flags.enable_exit_node` + `exit_nodes[]` | 明确区分「允许本机作为出口节点」与「转发本机流量至指定出口节点（支持调序）」 |
| | Magic DNS 与自定义记录 (`Bool` + 内嵌表) | `flags.accept_dns` + `[dns]` (`domain 180pt`, `zone[]`) | 开启 Magic DNS 可配置域名后缀与 20 种 RR 自定义记录（`tld_dns_zone` 已废弃） |
| | WireGuard VPN 入口 (`Bool` + 条件行) | `vpn_portal_config` (`enabled`, `wireguard_listen 220pt`, `wireguard_private_key`, `clients[]`) | 开启即自动生成 X25519 私钥，默认监听 `0.0.0.0:22022`；关闭时折叠隐藏子项；运行态可在「节点与路由 → VPN 入口」实时增删客户端与扫码 |
| **3. 传输与加密 (`Transport & Crypto`)** | **① 安全与压缩**：流量加密 (`Bool`) + 加密算法 (`Select 180pt`) + 私有模式 (`Bool`) + 数据压缩 (`Select 160pt`) | `flags.enable_encryption`（默认 `true`）· `flags.encryption_algorithm` (`aes-gcm`/`aes-256-gcm`/`chacha20`/`xor`) · `flags.private_mode` · `flags.data_compress_algo` (`None`/`Zstd`/`Lzo`) | 关闭加密时在三端统一禁用算法选择并提示明文风险 |
| | **② P2P 与 NAT 穿透**：P2P 策略 (`SegmentedControl`) + 主动打洞 (`Bool`) + UDP/TCP/对称 NAT 打洞 (`Bool`×3) + UPnP 映射 (`Bool`) + 自定义 STUN (`32pt` 内嵌表) | `disable_p2p` / `lazy_p2p` / `p2p_only`（互斥四态：自动/按需/仅P2P/禁用）· `need_p2p` · `!disable_udp_hole_punching` · `!disable_tcp_hole_punching` · `!disable_sym_hole_punching` · `!disable_upnp` · `stun_servers` / `tcp_stun_servers` / `stun_servers_v6` | 正向布尔映射至底层 proto 字段，STUN 行输入宽 `280pt` |
| | **③ 中继与路径**：延迟优先 (`Bool`) + 允许转发中继流量 (`Bool`) + 优先凭证节点中继 (`Bool`) + 中继信令 (`Bool`) + 中继白名单 (`Bool` + 芯片) + 外部中继限速 (`Input 88pt`) + 本地/外部 KCP·QUIC 中继 (`Bool`×4) | `latency_first` · `!disable_relay_data` · `prefer_peer_relay` · `relay_all_peer_rpc` · `relay_network_whitelist` · `foreign_relay_bps_limit` · `!disable_relay_kcp` / `!disable_relay_quic` / `enable_relay_foreign_network_kcp` / `enable_relay_foreign_network_quic` | 白名单关闭/留空行为以简明副标题明确区分 |
| | **④ 协议加速与 FEC**：默认协议 (`Select 160pt`) + KCP 代理/入站 (`Bool`×2) + QUIC 代理/入站 (`Bool`×2) + UDP FEC (`Bool`×3) | `default_protocol` (`tcp`/`udp`/`wg`/`ws`/`wss`/`quic`) · `enable_kcp_proxy` · `!disable_kcp_input` · `enable_quic_proxy` · `!disable_quic_input` · `enable_udp_fec` / `enable_udp_fec_kcp` / `enable_udp_fec_quic` | 收纳于默认折叠的「传输加速与前向纠错」披露组 |
| | **⑤ 监听、接口与运行时**：监听地址 (`32pt` 内嵌表) + 映射监听 (`32pt` 内嵌表) + RPC 白名单 (`CidrList 180pt`) + 启用 TUN (`Bool`) + 接口名 (`160pt`) / MTU (`88pt`) / 用户态栈 / 内核转发 / 绑定物理网卡 + Linux `socket_mark` (`88pt`)/`netns` (`160pt`) + 内置 SOCKS5 (`280pt`) + 接收限速 (`88pt`) + 多线程与线程数 (`88pt`) + Windows 广播中继 | `listeners[]` · `mapped_listeners[]` · `rpc_portal_whitelist[]` · `!no_tun` · `dev_name` · `mtu (400..1380)` · `use_smoltcp` · `proxy_forward_by_system` · `bind_device` (默认开) · `socket_mark` / `netns` (仅 Linux) · `socks5_proxy` · `instance_recv_bps_limit` · `multi_thread` + `multi_thread_count` (默认 `2`) · `enable_udp_broadcast_relay` (仅 Windows) | 平台专属项按 `os()` 条件展示，不污染移动端界面 |
| **4. 转发与策略 (`Forwards & ACL`)** | 端口转发 (`32pt` 内嵌表) | `port_forward[]` (`proto 88pt`, `bind_ip:port 180pt`, `dst_ip:port 180pt`, `comment`) | Desktop 表内紧凑行 + `+ 添加转发`；Phone 列表项 + 底部 Sheet 编辑 |
| | 访问控制策略 (`AclEditor` + `32pt` 内嵌规则表) | `acl` (`acl_v1.chains[]`, `acl_v1.group`) + `tcp_whitelist` / `udp_whitelist` | 默认「简明策略」（默认放行/拒绝 + 规则排序 + 常用端口快选），可切换「专家链/组」编辑 `Inbound/Outbound/Forward`、限速与 `group_secret` |
| **5. TOML 源码 (`Raw TOML`)** | 全宽语法高亮代码编辑器 (`nsh/base::Editor`) | 完整 `TomlConfigLoader` 文档 | 基于 `syntect` 与 `theme.json` 8 键 `syntax` 配色；实时校验；底层使用 `merge_config` 双向合并，保留未编辑键；支持导入/导出 `.toml` 与复制 |

#### 3.2 新建与导入 (`Onboarding & Import`) 与分享 (`Share`) 浮层
> 两类浮层严格遵循 §4.6 NSH Overlay 规范：Desktop / Tablet 使用紧凑 3 段式 **`Dialog`（`480–520pt` 宽）**，Phone 使用贴底原生 **Bottom `Sheet`（`16pt` 顶圆角 + `36×4pt` 居中 grabber + `var(--scrim)`）**。
- **新建与导入**（点击 `+` 触发，7 个清晰入口卡片）：
  1. **快速新建（推荐）**：填写网络名/密钥 + 一键选公共节点，30 秒入网；
  2. **社区共享节点库**：列出公共节点（协议、地区、负载进度条、`可转发`/`仅打洞` 标签、版本），点击即填入 `peer_urls`；
  3. **从剪贴板智能导入**：自动嗅探剪贴板中的 `easytier://` URI、原始 TOML 文本、`easytier-core` CLI 命令行参数或 DERP Map JSON，识别后在顶部高亮预览卡片一键导入；
  4. **扫描二维码**：Phone/Tablet 调用 `nsh-extra` `camera` 扫描 `easytier://` 或 JSON 配置二维码；
  5. **导入 `.toml` 文件**：调用 `nsh-core` 统一 `FileDialog`；
  6. **使用临时凭证加入**：输入网络名 + 管理员签发的 `credential_secret` + 节点地址；
  7. **接入 Web 控制台 (Config Server)**：快捷填入 `udp://host:22020/username` 或用户名直连集中管理端。
- **分享 Sheet**（任一配置行/Hero Card 点击 `分享` 触发）：
  - 顶部安全开关（**默认开启**）：`☑ 剥离本机专有字段（不导出 hostname 与静态虚拟 IP，接收端自动使用 DHCP 防冲突）`；
  - 4 个切换标签：`二维码 QR`（白底高清 SVG，支持保存图片） · `直达链接 (easytier://)`（gzip+base64 压缩 URI + 一键复制） · `TOML 文件`（导出 `.toml` / 系统分享） · `CLI 命令`（生成等效 `easytier-core ...` 命令一键复制）；
  - HarmonyOS 额外挂载系统 `Share` / 碰一碰 (`knockShare`) 快捷行。

#### 3.3 三端空间线框图（配置编辑器）

```text
┌───────── Phone (Compact · 390×844 · 原生分组表单) ─────────┐  ┌─────── Phone · Push 子页: 传输与加密 ──────────┐
│ [Safe Area Top]                                            │  │ [Safe Area Top]                                │
│ 取消                 编辑配置                       保存   │  │ ‹ 编辑配置           传输与加密                │
├────────────────────────────────────────────────────────────┤  ├────────────────────────────────────────────────┤
│ 网络身份                                                   │  │ 安全与压缩                                     │
│ ┌────────────────────────────────────────────────────────┐ │  │ ┌────────────────────────────────────────────┐ │
│ │ 显示名称                              家庭内网 Mesh    │ │  │ │ 启用流量加密                        [══●]  │ │
│ │ ────────────────────────────────────────────────────── │ │  │ │ ────────────────────────────────────────── │ │
│ │ 网络名称 *                                home-mesh    │ │  │ │ 加密算法                    AES-256-GCM  › │ │
│ │ ────────────────────────────────────────────────────── │ │  │ │ ────────────────────────────────────────── │ │
│ │ 认证方式                     [ 共享密钥● | 临时凭证 ]  │ │  │ │ 数据压缩                           Zstd  › │ │
│ │ ────────────────────────────────────────────────────── │ │  │ │ ────────────────────────────────────────── │ │
│ │ 网络密钥                         ••••••••••••••  [👁]  │ │  │ │ 私有模式 (禁止外部握手/中继)        [●══]  │ │
│ │ ────────────────────────────────────────────────────── │ │  │ └────────────────────────────────────────────┘ │
│ │ 安全模式 (Noise 加密握手)                       [══●]  │ │  │ 加密算法与数据压缩需与网络内其他节点保持一致。 │
│ └────────────────────────────────────────────────────────┘ │  │                                                │
│ 启用安全模式后，节点间通过 Noise 协议验证身份并加密握手。  │  │ P2P 与 NAT 穿透                                │
│                                                            │  │ ┌────────────────────────────────────────────┐ │
│ 虚拟地址                                                   │  │ │ P2P 策略                       自动打洞  › │ │
│ ┌────────────────────────────────────────────────────────┐ │  │ │ ────────────────────────────────────────── │ │
│ │ 自动分配 IP (DHCP)                              [══●]  │ │  │ │ 启用 UDP 打洞                       [══●]  │ │
│ └────────────────────────────────────────────────────────┘ │  │ │ ────────────────────────────────────────── │ │
│ 关闭 DHCP 后可手动指定静态 IPv4 地址与掩码长度 (/24)。     │  │ │ 启用 TCP / 对称 NAT 打洞            [══●]  │ │
│                                                            │  │ │ ────────────────────────────────────────── │ │
│ 初始节点                                                   │  │ │ 启用 UPnP / NAT-PMP 自动映射        [══●]  │ │
│ ┌────────────────────────────────────────────────────────┐ │  │ └────────────────────────────────────────────┘ │
│ │ 初始节点与社区共享节点                      2 个节点 › │ │  │ (点击 › 选项行弹出 Bottom Sheet 选择器)        │
│ └────────────────────────────────────────────────────────┘ │  │                                                │
│                                                            │  │ 协议加速与运行时                               │
│ 高级配置                                                   │  │ ┌────────────────────────────────────────────┐ │
│ ┌────────────────────────────────────────────────────────┐ │  │ │ 延迟优先模式                        [●══]  │ │
│ │ 网络与子网路由                     2 条子网 · IPv6 开 ›│ │  │ │ ────────────────────────────────────────── │ │
│ │ ────────────────────────────────────────────────────── │ │  │ │ KCP / QUIC 代理与 FEC             已关闭 › │ │
│ │ 传输与加密                     AES-256 · Zstd · 自动 › │ │  │ │ ────────────────────────────────────────── │ │
│ │ ────────────────────────────────────────────────────── │ │  │ │ 监听地址与 TUN 接口      MTU 1360 · 3 监听 ›│ │
│ │ 端口转发、VPN 入口与 ACL            WireGuard · 3 转发 ›│ │  │ └────────────────────────────────────────────┘ │
│ │ ────────────────────────────────────────────────────── │ │  │ 鸿蒙沙盒不支持 FakeTCP 与原始 ICMP 套接字。    │
│ │ TOML 源码                                   实时同步 › │ │  └────────────────────────────────────────────────┘
│ └────────────────────────────────────────────────────────┘ │
│ ┌────────────────────────────────────────────────────────┐ │
│ │                   删除此网络配置                       │ │  <- 独立危险分组 (红字触发破坏性 Action Sheet)
│ └────────────────────────────────────────────────────────┘ │
│ (隐藏底部 TabBar · 顶部保存 · 运行中点击弹保存/重连 Sheet) │
└────────────────────────────────────────────────────────────┘

┌────────────────── Desktop / PC / 2-in-1 (Expanded · 1360×840 · 单一主侧栏 + NSH 胶囊 Tabs) ──────────────────┐
│ [● ● ●]        [◧] │ ‹ 家庭内网  ● 未保存                        [ ◧ TOML 预览 ]  [仅保存] [▓▓ 保存 ▓▓] [⋯] │ <- y=0 无框 44pt 栏
│ EasyTier           │                                                                                         │    (零第二侧栏!)
│ [ 🔍 搜索     ⌘K ] │              ╭───────────────────────────────────────────────────────────╮              │
│                    │              │   基础●   │   路由   │   传输   │  转发与 ACL  │   TOML   │              │ <- 30pt NSH 胶囊 Tabs
│ ▸ 网络             │              ╰───────────────────────────────────────────────────────────╯              │    (居中于 680pt 表单)
│   节点与路由       │                                                                                         │
│   诊断与日志       │         基础身份                                                                        │ <- SectionHead 在卡外
│                    │         ╭─────────────────────────────────────────────────────────────────────╮         │
│ ─────────────────  │         │ 显示名称                                     [ 家庭内网           ] │         │ <- 220pt 内容定宽
│ 我的网络           │         │ 仅用于本机列表展示                                                  │         │
│▸● 家庭内网    [■]  │         │ ─────────────────────────────────────────────────────────────────── │         │
│ ● 工作室主机  [■]  │         │ 网络名称 *                                   [ home-mesh          ] │         │
│ ○ 游戏加速网  [▶]  │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ 认证方式                                    [ 共享密钥● | 临时凭证 ]│         │ <- Segmented 28pt
│                    │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ 网络密钥                             [ ••••••••••••••••  👁   ↻  ] │         │ <- 280pt
│                    │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ 安全模式 (Noise 握手)                                          [✓]  │         │ <- 16×16 草绿 Checkbox
│                    │         ╰─────────────────────────────────────────────────────────────────────╯         │
│                    │                                                                                         │
│                    │         虚拟地址                                                                        │
│                    │         ╭─────────────────────────────────────────────────────────────────────╮         │
│                    │         │ IPv4 分配方式                                [ 自动 DHCP● | 静态 IP ]│         │
│                    │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ 引导网段 (可选)                                   [ 10.126.126.0/24 ]│         │ <- 180pt CIDR
│                    │         ╰─────────────────────────────────────────────────────────────────────╯         │
│                    │                                                                                         │
│                    │         初始节点                                           [社区共享节点] [DERP]        │
│                    │         ╭─────────────────────────────────────────────────────────────────────╮         │
│                    │         │ tcp://public.easytier.cn:11010                             [🔑] [×] │         │ <- 32pt 紧凑内嵌表
│                    │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ wg://home.example.com:11011                         🔑✓    [🔑] [×] │         │
│                    │         │ ─────────────────────────────────────────────────────────────────── │         │
│                    │         │ + 添加初始节点                                                      │         │
│ ─────────────────  │         ╰─────────────────────────────────────────────────────────────────────╯         │
│ ⚙ 设置        ⌘,   │            (居中 max-w 680pt · 零双侧栏 · 定制 NSH Select · TOML 预览按需展开)          │
│ ● EasyTier · Service│                                                                                        │
└────────────────────┴─────────────────────────────────────────────────────────────────────────────────────────┘
```

---

### Screen 4 — 诊断与日志 (`Diagnostics & Logs`)

#### 4.1 信息层级与 3 子标签设计
解决官方 GUI（原始 JSON 事件、漏掉 `error` 级日志、无内置查看器）、`EasyTier-ArkTS`（日志缺搜索与级别过滤）与 `etohos`（日志不采 Rust 内核）的各自短板：

1. **Tab 1: `事件流 (Events)`**：
   - 将 EasyTier 全部 23 种 `EventType` 翻译为人类可读标题 + 关键参数摘要（如 `DHCP IPv4 已分配：10.126.126.14/24`、`节点 nas-home 通过 wg6 建立 P2P 连接`、`监听失败：udp://0.0.0.0:11010 (端口占用)`）；
   - 按严重级别渲染语义色点（`status-connected` / `status-info` / `status-warn` / `status-error`）+ 绝对与相对时间；
   - 点击任意事件行就地展开原始结构化 JSON（`Collapsible` + `font-mono`），支持一键复制单条或全部事件。
2. **Tab 2: `运行日志 (Live Logs)`**：
   - 统一聚合 **Rust Core + VPN Extension / Service + App UI** 三层日志流；
   - 工具栏：实时关键词搜索框 + **来源过滤**（全部 / Core / Tunnel / App）+ **5 级过滤胶囊**（`ERROR` / `WARN` / `INFO` / `DEBUG` / `TRACE`，含各级别计数）+ **内核日志采集级别下拉**（`关闭 Off / Error / Warn / Info / Debug / Trace`，补齐官方缺失的 `Error` 级！）+ 暂停/跟随底部开关 + 清空 + **导出脱敏诊断包**（自动脱敏密钥/公网 IP，导出日志 + 有效 TOML + 路由快照）；
   - 主体采用 `nsh-core` 虚拟化 `List`（万行日志零卡顿，`font-mono text-xs`，支持点击展开超长行与文本自由选择复制）。
3. **Tab 3: `网络工具 (Network Tools)`**：
   - 卡片网格（Phone 1 列 / Tablet 2 列 / Desktop 2×2 网格）：
     1. **Magic DNS 查询**：输入 `<hostname>.et.net` 解析虚拟 IP 并显示耗时；
     2. **节点连通性探测 (HTTP / TCP)**：输入目标虚拟 IP/端口或 URL 测试真实连通与 RTT（在 HarmonyOS 上明确提示：`受 HarmonyOS 沙盒限制不支持原始 ICMP ping，本工具使用 TCP/HTTP 握手探测`）；
     3. **STUN / NAT 实时检测**：触发 UDP/TCP NAT 类型、公网映射地址与端口范围检测；
     4. **有效运行态 TOML 查看器**：只读展示当前实例最终生效的 `TomlConfigLoader` 脱敏配置（等效 `easytier-cli node config`），支持复制与导出。

#### 4.2 三端空间线框图

> **Phone 移动端专项**：顶部原生 `NavPage`（标题 `诊断与日志` + 右极简导出图标按钮 `32pt + hitSlop`）+ 原生 `34pt` 3 段分段器（`事件` | `日志` | `工具`）。`事件` 与 `工具` 使用原生 Inset Grouped 列表行（点击工具项 Push 聚焦工具页或内联执行，不堆砌桌面卡片网格）；`日志` 使用 `28pt + hitSlop` 精简级别胶囊 + 采集级别点击弹 Bottom `Sheet` 选择器 + 虚拟化等宽 `List`。

```text
┌───────── Phone (Compact · 390×844 · 运行日志) ─────────┐   ┌──────────── Desktop / 2-in-1 (Expanded · 1360×840 · 全高侧栏 + 贴边日志) ────────────┐
│ 诊断与日志                       [家庭内网▾]  [导出]   │   │ [● ● ●]       [◧] │  诊断与日志 · 家庭内网                           [导出脱敏诊断包]  │
│ ┌────────────────────────────────────────────────────┐ │   │ EasyTier          ├──────────────────────────────────────────────────────────────────┤
│ │     事件 (18)    │    日志 (Live)   │     工具     │ │   │ [ 🔍 搜索    ⌘K ] │ [ 事件流(18) | 运行日志 | 网络工具 ]  [🔍 搜索...] [全部▾] [INFO▾]│ <- 36pt 工具栏
│ └────────────────────────────────────────────────────┘ │   │   网络            │ [● ERR 1] [● WARN 3] [● INFO 42] [○ DBG] [○ TRC]      [⏸ 跟随]    │
│ [ 🔍 搜索日志关键词...                               ] │   │   节点与路由      ├──────────────────────────────────────────────────────────────────┤
│ [ERR 1] [WARN 3] [INFO 42] [DBG]     [级别: INFO ▾]    │   │ ▸ 诊断与日志      │ 19:21:01.102  INFO   [Core]  TUN device utun4 ready 10.126.126.14 │
│   ╭────────────────────────────────────────────────╮   │   │ ───────────────── │ 19:21:02.418  INFO   [Core]  DHCP IPv4 assigned 10.126.126.14/24  │
│   │ 19:21:04  INFO  [Core]                         │   │   │ 我的网络          │ 19:21:04.009  INFO   [Core]  Peer #4821 wg6 P2P connected 12ms    │
│   │ Peer #4821 wg6 direct tunnel established 12ms  │   │   │ ● 家庭内网        │ 19:21:06.890  WARN   [Ext]   Net changed -> soft restart          │
│   │ ────────────────────────────────────────────── │   │   │ ● 工作室主机      │ 19:21:08.120  ERROR  [Core]  Connect tcp://1.2.3.4:11010 timeout  │
│   │ 19:21:06  WARN  [Ext]                          │   │   │                   │                                                                  │
│   │ Network change Wi-Fi -> 5G, soft-restarting    │   │   │                   │ (全高侧栏 + 无框 44pt 顶栏 + 全宽贴边虚拟化 LogViewer)           │
│   │ ────────────────────────────────────────────── │   │   │                   │                                                                  │
│   │ 19:21:08  ERROR [Core]                         │   │   │ ───────────────── ├──────────────────────────────────────────────────────────────────┤
│   │ Connect tcp://1.2.3.4:11010 timeout            │   │   │ ⚙ 设置       ⌘,   │ 共 46 条匹配 · 日志目录: ~/Library/Logs/EasyTier         [打开]   │
│   ╰────────────────────────────────────────────────╯   │   └───────────────────┴──────────────────────────────────────────────────────────────────┘
│                          [ ⏸ 暂停 ]  [ ↓ 底部 ]        │
├╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┤
│     网络         节点         诊断●         设置       │
└────────────────────────────────────────────────────────┘
```
*(Tablet `Medium` 复用 Desktop 贴边单栏日志流布局，网络工具页自动排布为 2 列卡片网格，折痕态工具卡片严格分置折痕两侧。)*

#### 4.3 诊断与日志空态与零匹配筛选规范（Scenario C · 零孤立表头）

| 场景 | 保留上下文 | 空态主标题与简洁说明 | 主 / 次动作按钮 |
|---|---|---|---|
| **事件流 — `0` 条事件** | 顶部分段器（`事件流 \| 运行日志 \| 网络工具`） | **暂无运行事件**<br>`启动网络后将自动记录隧道握手、IP 分配与路由变化事件；当前可直接进行连通性检测。` | 草绿主 CTA **`运行连通性测试`** *(跳转「网络工具」)* · 若未连接附 Raised `连接网络` |
| **运行日志 — `0` 条日志** | 顶部 `36pt` 集成工具栏（来源/采集级别选择器） | **暂无运行日志**<br>`尚未采集到内核或服务日志。连接网络或调高日志采集级别后将在此实时输出。` | 草绿主 CTA **`运行连通性测试`** · Raised `采集级别：Info` *(当为 Off 时)* |
| **日志搜索 / 筛选 `0` 匹配** | 保留上方搜索框与已激活来源/级别筛选胶囊，不留空表头 | **未找到匹配日志**<br>`当前关键词、来源或日志级别筛选条件下没有符合的日志条目。` | Raised / 草绿 CTA **`清除筛选条件`** *(一键复位搜索词与全部过滤条件)* |

---

### Screen 5 — 设置 (`Settings`)

#### 5.1 三端布局架构（Desktop 独立 macOS 偏好设置子窗口 + Phone 无外框 Inset Grouped）
- **Desktop (`Expanded` · 独立 macOS 偏好设置子窗口 `760×560pt`，彻底消灭双侧栏嵌套！)**：
  - 对齐 `nsh-music/src/shell/desktop.rs` `settings_window`：点击主侧栏底部 `设置` 或按 `Cmd/Ctrl+,` 打开**独立浮动偏好设置窗口（`760×560pt`, `id="settings"`，自带红绿灯与柔和浮层投影，绝不嵌套进主应用侧栏！）**；
  - **窗口内唯一 2 栏结构**：左侧 **`192pt` 分类侧栏**（`通用` · `引擎与服务` · `隐私与备份` · `关于`）+ 右侧居中单列分组设置（`SectionHead` 浮于轻盈发丝线卡片外部，行间 `1px` 内缩发丝线，**严禁双列管理卡片与拉满整行的原生浏览器 `<select>`**）；
  - 每行严格对齐：**左 `标签 (13pt medium)` + 至多 1 行简洁说明 (`12pt muted-foreground`)** | **右对齐紧凑 `28pt` 控件**：2–3 项枚举用 NSH `SegmentedControl`，长枚举用**定制 NSH `Select` 触发器（`160–190pt` 宽）**，即时开关用 **`28×16pt` 草绿 `Switch`**，工具操作用 `28pt` Raised 按钮；关闭窗口或按 `Esc` 无缝返回主窗。
- **Phone (`Compact`)**：`28pt Bold` 原生大标题 `设置` + **100% 无外框 `20pt` Inset Grouped Settings List**（`0.5px` 内缩分割线 + 简短节尾注释）；点击单项选择器弹出 Bottom `Sheet`，复杂设置 Push 二级 `NavPage`；底部毛玻璃原生 `TabBar`。
- **Tablet (`Medium`)**：保持单层导航（通顶 `72pt` 左侧 `NavRail`），右侧单栏分组或折痕分列设置组（零双侧栏）。

```text
┌───────── Phone (Compact · 390×844 · 无外框原生设置) ─────────┐  ┌─────── Desktop 独立 macOS 偏好设置子窗 (760×560pt · 零双侧栏!) ───────┐
│ [Safe Area Top]                                              │  │ ┌───────────────────────────────────────────────────────────────────┐ │
│ 设置                                                         │  │ │ [● ● ●]                  偏好设置                                 │ │
│                                                              │  │ ├───────────────────┬───────────────────────────────────────────────┤ │
│   外观与语言                                                 │  │ │ 分类 (192pt)      │  外观与语言  (SectionHead 在卡外)             │ │
│   ╭──────────────────────────────────────────────────────╮   │  │ │                   │  ╭─────────────────────────────────────────╮  │ │
│   │ 外观主题                                 跟随系统  › │   │  │ │ ▸ 通用            │  │ 外观主题          [ 跟随系统● | 浅 | 深 ]│  │ │
│   │ ──────────────────────────────────────────────────── │   │  │ │   引擎与服务      │  │ 跟随系统自动切换浅色与深色外观           │  │ │
│   │ 界面语言                                 简体中文  › │   │  │ │   隐私与备份      │  │ ─────────────────────────────────────── │  │ │
│   ╰──────────────────────────────────────────────────────╯   │  │ │   关于            │  │ 界面语言                 [ 简体中文  ⌄ ] │  │ │ <- 定制 NSH Select
│                                                              │  │ │                   │  │ ─────────────────────────────────────── │  │ │    (160-190pt)
│   鸿蒙运行时与分流                                           │  │ │ (独立子窗 ·       │  │ 信息密度             [ 紧凑 | 标准● | 舒 ]│  │ │
│   ╭──────────────────────────────────────────────────────╮   │  │ │  唯一分类侧栏 ·   │  ╰─────────────────────────────────────────╯  │ │
│   │ VPN 托管引擎              VpnExtensionAbility 运行中 │   │  │ │  绝不与主侧栏     │                                               │ │
│   │ ──────────────────────────────────────────────────── │   │  │ │  并排嵌套!)       │  启动与托盘                                   │ │
│   │ 实况窗 (Live View)                            [══●]  │   │  │ │                   │  ╭─────────────────────────────────────────╮  │ │
│   │ ──────────────────────────────────────────────────── │   │  │ │                   │  │ 登录时自动启动                    [══●]  │  │ │ <- 28×16pt 草绿 Switch
│   │ 切网无感重连 (Wi-Fi ↔ 5G)                     [══●]  │   │  │ │                   │  │ 开机后在后台自动运行 EasyTier            │  │ │
│   │ ──────────────────────────────────────────────────── │   │  │ │                   │  │ ─────────────────────────────────────── │  │ │
│   │ 应用分流                            绕过 3 个应用  › │   │  │ │                   │  │ 关闭主窗口时           [ 最小化到托盘 ⌄ ] │  │ │
│   │ ──────────────────────────────────────────────────── │   │  │ │                   │  │ ─────────────────────────────────────── │  │ │
│   │ 高级排障                                  默认关闭 › │   │  │ │                   │  │ 启动时最小化到托盘                [●══]  │  │ │
│   ╰──────────────────────────────────────────────────────╯   │  │ │                   │  │ ─────────────────────────────────────── │  │ │
│                                                              │  │ │                   │  │ 关窗时隐藏 Dock 图标 (macOS)      [●══]  │  │ │
│   隐私与关于                                                 │  │ │                   │  ╰─────────────────────────────────────────╯  │ │
│   ╭──────────────────────────────────────────────────────╮   │  │ │                   │  (Esc 或点击红点关闭子窗 · 无双侧栏/无大下拉) │ │
│   │ 隐私防窥模式 (遮罩 IP 与密钥)                 [●══]  │   │  │ └───────────────────┴───────────────────────────────────────────────┘ │
│   │ ──────────────────────────────────────────────────── │   │  │          (对齐 nsh-music settings_window · 柔和浮层投影)                │
│   │ 全量备份与恢复                                     › │   │  └───────────────────────────────────────────────────────────────────────┘
│   │ ──────────────────────────────────────────────────── │   │
│   │ 关于与更新                          v2.7.2 · NSH   › │   │
│   ╰──────────────────────────────────────────────────────╯   │
├╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌┤
│     网络           节点            诊断           设置●      │
│ [Safe Area Bottom]                                           │
└──────────────────────────────────────────────────────────────┘
```

| 分组 | 可见平台 | 包含设置项（用户可见文案须简明自然，无研发元注释） |
|---|---|---|
| **1. 通用 (`General`)** | 全平台 | • **外观主题**：`跟随系统 \| 浅色 \| 深色`（Desktop `SegmentedControl` / Phone Bottom `Sheet`）<br>• **界面语言**：`简体中文` / `English`（Desktop `160–200pt` 紧凑 `Select` / Phone Bottom `Sheet`）<br>• **信息密度**：`紧凑 \| 标准 \| 舒适`（触屏设备底线锁定「标准」以保障 `>= 44pt` 热区）<br>• **启动与托盘**（Desktop & 2-in-1）：`登录时自动启动 (LoginItem)` 开关、`关闭主窗口时`（`最小化到托盘` / `运行时最小化，空闲时退出` / `直接退出`）、`启动时最小化到托盘`、macOS 专属 `关窗时隐藏 Dock 图标` |
| **2. 引擎与服务 (`Engine & Service`)** | Desktop & HarmonyOS 2-in-1 | • **核心运行模式**（`SegmentedControl`）：`普通模式`（嵌入式内核 + 可选 TCP RPC 端口 `15999` 与 `rpc_portal_whitelist` 放行网段）/ **`系统服务（推荐）`**（后台常驻运行，免重复授权提权）/ `远程 RPC`（连接外部 `tcp://...` 节点）<br>• **系统服务管理**（Service 模式分组）：实时运行状态（`运行中`/`已停止`/`未安装`）、配置目录 `config_dir`、RPC 监听 `rpc_portal`、放行网段 `rpc_portal_whitelist`、日志目录 `file_log_dir`、操作按钮 `安装/升级服务` / `重启` / `停止` / `卸载`<br>• **Web 控制台 (Config Server)**：`config_server_url` 输入框（`280pt`）+ 实时连接状态灯 |
| **3. 鸿蒙运行时与分流 (`HarmonyOS Runtime`)** | 仅 `platform_name() == "harmonyos"` | • **VPN 托管引擎**：标准 `VpnExtensionAbility` 独立进程，显示运行时长与健康状态<br>• **实况窗 (`Live View`)**：开关 + 刷新频率（省电 `10s` / 标准 `5s`）<br>• **无感切网重连 (`NetworkChangeWatchdog`)**：Wi-Fi↔5G 切换自动软重启保活<br>• **应用分流 (App Split Tunneling)**：`全部代理` / `绕过所选应用` / `仅代理所选应用` + 已装应用多选页（自动排除自身包名）<br>• **跨端协同**：桌面卡片配置、碰一碰分享 (`knockShare`)、跨设备接续 (`onContinue`)<br>• **高级排障（默认折叠 `Collapsible`）**：底层回退保活与诊断开关 |
| **4. 隐私与备份 (`Privacy & Backup`)** | 全平台 | • **隐私防窥模式**：集中收纳于「设置」与桌面 `Cmd/Ctrl+K`（顶栏默认隐藏，仅开启时显现极简琥珀提示胶囊）。开启后遮罩虚拟 IP、公网 IP、网络密钥与节点端点；HarmonyOS 自动联动 `dlpAntiPeep`<br>• **配置库安全**：展示本地加密存储状态（系统密钥环 / 加密快照）<br>• **全量备份与恢复**：导出或恢复全部网络配置的加密或明文归档 |
| **5. 关于 (`About`)** | 全平台 | • **版本信息**：应用版本 + `EasyTier Core v2.7.2` + `nsh 0.11.0`（支持一键复制诊断环境信息）<br>• **应用更新**：对接 `nsh-updater` 检查与下载增量更新<br>• **社区与许可**：官方网站 `easytier.cn`、GitHub 仓库、更新日志、开源许可 |

---

### Screen 6 — 系统级原生入口 (`OS Surfaces`)

#### 6.1 Desktop / HarmonyOS 2-in-1 System Tray (`nsh/desktop::tray`)
修复官方 GUI `setTrayRunState` 死代码与反向图标 bug，让托盘成为高频操控中枢：
- **动态状态图标**（macOS 使用模板 SVG + 状态角点，Windows/Linux/2in1 使用彩色图标；macOS 遵循 #2918 不写 `tooltip` 改用 `title`/菜单头展示状态）：
  - 灰（全部断开）· 绿（全部已连接且健康）· 琥珀（连接中 / 重连中 / 降级中继）· 红（存在错误实例）。
- **托盘菜单结构**（遵循 §4.6 NSH `Tray Popover` 紧凑规格：宽 **`268pt`**、`var(--popover)` + `1px solid var(--border)` + 浮层投影、`26×15pt` 紧凑开关、`28pt` 菜单行、`1px` 分隔线）：
  ```text
  ┌──────────────────────────────────────────┐
  │ EasyTier v2.7.2 · 2 个网络运行中         │  <- 禁用标题行
  │ 家庭内网 · 10.126.126.14       [复制 IP] │  <- 点击即复制本机虚拟 IP
  ├──────────────────────────────────────────┤
  │ 家庭内网      (↓4.8M · 6节点)     [══●]  │  <- 26×15pt 紧凑草绿 Switch (异步 aria-busy)
  │ 工作室主机    (↓1.2M · 3节点)     [══●]  │
  │ 游戏加速网    (未连接)            [●══]  │
  ├──────────────────────────────────────────┤
  │ 打开主窗口                    ⌘⇧E        │  <- 28pt 菜单行 (13pt 字 + 14pt 静默图标)
  │ 新建 / 导入配置…                         │
  │ 引擎模式: Service 运行中         ▸       │  <- Submenu: 切换/重启服务
  │ 隐私防窥模式                     [ ]     │
  │ 打开日志目录                             │
  ├──────────────────────────────────────────┤
  │ 退出 EasyTier                    ⌘Q      │  <- Service 模式下提示后台服务保留
  └──────────────────────────────────────────┘
  ```

#### 6.2 Desktop & Tablet 外接键盘命令面板 (`Cmd/Ctrl+K`, `nsh/base::Command`)
居中偏上三分之一处的紧凑 NSH 浮层（宽 **`520pt`**、`12pt` 圆角、`var(--popover)` + `1px solid var(--border)` + 分层浮层投影；顶部无框 `42pt` 搜索栏 + `ESC` 键帽、`1px` 分隔线、`30pt` 分组行支持实时 `↑`/`↓`/`Enter` 高亮导航、底部 `28pt` 快捷键提示栏 `↑↓ 选择 · ↵ 执行 · Esc 关闭`），按 4 组排序：
- **网络操作**：`连接/断开 家庭内网 Mesh` · `切换至 公司办公网` · `新建网络配置` · `从剪贴板导入`
- **跳转页面**：`网络总览 (⌘1)` · `节点与路由 (⌘2)` · `诊断与日志 (⌘3)` · `设置 (⌘4)`
- **节点快捷动作**：输入任意在线 Peer 名直接回车跳转至该节点详情 Inspector，或 `复制 nas-home IP (10.126.126.1)`
- **系统与排障**：`切换深色/浅色主题` · `开关隐私防窥模式` · `运行 STUN / NAT 检测` · `导出脱敏诊断包`

#### 6.3 HarmonyOS 实况窗 (`Live View`)、桌面卡片 (`Form Widget`) 与 Android 快捷磁贴
- **HarmonyOS 实况窗 (`SlotType.LIVE_VIEW`)**：
  - *状态栏胶囊*：`[绿点] EasyTier · ↓4.2M`（息屏/锁屏/顶栏极简可见，不再使用伪造进度条 hack，仅作真实状态与速率遥测）；
  - *展开实况卡*：网络名 + 6 态胶囊 + `10.126.126.14` + `6 节点 (5 P2P)` + `↓ 4.2 MB/s  ↑ 1.1 MB/s` + 右侧快捷 `断开` 按钮，点击卡片直达 `Networks` Hero View。
- **HarmonyOS 桌面卡片 (`Form Widget`)**：
  - `1×2` 紧凑卡：收藏网络名 + 状态色点 + 虚拟 IP + 一键 Play/Pause 圆形按钮；
  - `2×2` 状态卡：收藏网络名 + 6 态胶囊 + 虚拟 IP + 在线节点数 + 实时 `↓ / ↑` 速率 + 一键启停。
- **Android Quick Settings Tile**：单点切换上次运行的活跃网络组（沿用 `mobile_vpn_tile.ts` 组记忆恢复逻辑），长按直达主界面。

---

## 6. NSH `0.11.0` 组件与布局契约交叉校验清单

供 `01-design-system-and-nsh-spec.md`、`03-interaction-flows-and-states.md` 及 `design/prototype/index.html` 对齐自检：

- [x] **统一 NSH 草绿品牌层次与 C 端轻盈表面（零双绿冲突）**：**Hero `MasterSwitch` ON**、普通 `Switch` ON、`Checkbox` ON 与局部主 CTA 统一采用 NSH 草绿 `primary`（Light `#c6ef6a` / Dark `#c4ec6a`、`primary-foreground: #13160c`、`primary-border: #9cc43a/#8db536`、白色 `knobOn` + 连接态右上柔和 `primary-tint` 光晕）；浅底文字/图标用 `accent-ink`（`#3f7306` >= 4.5:1 / `#c6ef6a`），严禁白底画 `#c6ef6a` 字；翡翠绿 `status-connected`（`#0d734a`/`#45d49a`）专用于遥测圆点与 P2P 徽章；Desktop/Pad 卡片采用极轻发丝线（`rgba(16,19,25,0.07)` / `rgba(255,255,255,0.08)`）+ 卡外 `SectionHead`，Phone 卡片 **100% 无外框**。
- [x] **真 C 端 `nsh-music` Desktop 壳层（零 SaaS 顶栏、零双侧栏、零伪托盘键）**：左侧全高 `232pt` Sidebar（`y=0..bottom` 于红绿灯下，内置顶部 `⌘K` 搜索、3 工作区导航、消费级网络列表、底栏 `设置 ⌘,`）；右侧 `y=0` 无框 `44pt` 拖拽顶栏（仅滚动显现发丝线，OS 托盘仅在系统菜单栏）；总览摒弃 5 列 KPI 网格，呈现轻盈草绿 Hero + 卡外 `SectionHead` `活跃节点`；**设置**为独立 `760×560pt` macOS 偏好子窗（单 `192pt` 分类栏）；**配置编辑器**保持单一主侧栏 + 居中 `680pt` NSH 胶囊 `Tabs` + 定制 NSH `Select` + 按需折叠 `TOML 预览` + `32pt` 内嵌清单表；节点/诊断页为贴边 `36pt` 集成工具栏 + 全宽贴边视图；彻底净化一切研发元文案。
- [x] **真 C 端原生 Phone 体验（iOS 26 / HarmonyOS Next / `nsh-music`）**：`28pt Bold` 滚动折叠大标题 + 圆形 `34pt` `+`；**100% 无外框 `18–20pt` 连续卡片**（Light `#f2f2f7`→`#ffffff` / Dark `#0c0e12`→`#1a1d24`，仅组内 `0.5px` 内缩线）；无框 `20pt` 草绿 Hero（`52×30pt` 开关 + IP 胶囊 + 2 列 `↓/↑` 速率，实时折线图移入推入式 `连接详情`）；纯净 `56pt` `我的网络` 行（零浑浊绿底、单枚 `✓`）；**毛玻璃原生 `TabBar`**（`blur(24px)`，无椭圆底块，Push 二级页自动隐藏）；温暖零截断首启屏（`68pt` 圆形草绿光晕 + `48pt` 胶囊草绿 CTA + 短文案 3 行 `快速开始`）。
- [x] **全场景零数据与空闲态三端布局（Scenario A / B / C）**：Desktop 首启居中 `480pt` 克制画布（`56pt` 圆形草绿光晕 + 仅 1 草绿 `新建网络` + 1 Raised `导入配置` + 单一 3 行 `快速开始`，无侧栏重复 `+ 新建`）；Pad 保留通顶 `72pt` 轨 + 折痕避让均衡双栏；空闲态以 **配置就绪摘要 + 预检卡** 彻底替换死折线图与 `0.00 MB/s`；全部子视图（Peers / Routes / WG Portal / ACL / Diagnostics / 搜索 0 匹配）零孤立表头，均配可执行 CTA。
- [x] **NSH `0.11.0` 全量浮层与弹窗规范（§4.6）**：`Dialog` / `AlertDialog`（紧凑 `380–400pt` / `480–520pt`、严格 3 段解剖、`取消` 左 / 提交右、`150ms` 缩放淡入 + `aria-modal`）、`Menu` / `Popover`（`10pt` 外圆角、`4pt` `p-1`、同心 `6pt` 行圆角、`26–28pt` 行高、视口防裁切）、OS 菜单栏 `Tray Popover`（`268pt` 宽、`26×15pt` 开关）、`Command`（`520pt` 宽、`42pt` 搜索栏 + `ESC`、`30pt` 行 + `↑↓/↵/Esc`、`28pt` 键位提示栏）、Phone 100% 原生 Bottom `Sheet`（`16pt` 顶圆角、`36×4pt` grabber、无冗余 `×` 顶栏的 `46pt` Action Sheet 行 + 独立 `取消` 行）、`ToastStack`（`min-h 34pt`, `max-w 320pt`, `7×12pt` pad, `8pt` 圆角, `14pt` 语义图标），全量遵守 `var(--popover)` + `1px` 边框 + 浮层投影 + `Esc`/遮罩关闭与焦点恢复。
- [x] **3 端断点精确统一**：`< 600pt` (`Phone`) / `600..900pt` (`Tablet/Foldable`) / `>= 900pt` (`Desktop/2in1`)，含 `reserved_regions(Division)` 折叠折痕避让与 Desktop `min_size(760, 540)`。
- [x] **单一权威连接控制与 NSH 开关/复选语义（零重复开关）**：Desktop Sidebar 使用状态点 + 悬停/选中同步 `24×24pt` `▶/■` 图标（`stopPropagation`）；Phone & HarmonyOS 单隧道 `我的网络` 使用单选 Checkmark (`✓`, `role="radio"`) 行 + Hero 顶右唯一主开关；所有异步连接/断开/切换均锁定 `aria-busy="true"` 禁止 0ms 瞬切；延迟保存桌面/平板配置编辑器统一使用 `Checkbox`（`16/20pt`），`Switch` 仅用于 Hero 主开关与即时生效设置/托盘（及 Phone 原生带 `未保存` 提示的分组表单），具备完整 7 态、ARIA 与联动禁用规则。
- [x] **4 大主导航与 6 态状态机全屏贯通**：所有页面、Sidebar、Tray、Live View 均消费同一 6 态模型与 `theme.json` 语义 Token。
- [x] **EasyTier `v2.7.2` 零字段遗漏**：完整覆盖 `Config.vue`、`common.proto`、`api_manage.proto`、`api_instance.proto`、`toml.rs`、`core.rs` 全部字段（含 `rpc_portal_whitelist`），正面重写 31 个布尔开关并补齐 10+ 项官方缺失表单字段与诊断视图。
- [x] **平台差异诚实透明**：Desktop/Android 多网络并发 vs HarmonyOS 单隧道槽位、HarmonyOS 禁 ICMP 探测说明、Linux `socket_mark`/`netns` 与 Windows 广播中继条件展示、macOS Tray Tooltip 规避 (#2918) 均已精确界定。
