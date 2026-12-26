# EasyTier GUI 交互流程、状态机与微交互规范（`nsh 0.11.0`）

> **文档归属与契约对齐**：本文档定义 EasyTier 统一三端 GUI（`Phone / Compact < 600pt`、`Tablet & Foldable / Medium 600..900pt`、`Desktop & HarmonyOS 2-in-1 / Expanded >= 900pt`）的完整运行时状态机、多网络并发与单隧道交互模型、7 条端到端核心用户流、输入/快捷键/无障碍与动效反馈规范，以及面向 `nsh-i18n` 的中英文文案库。
>
> **对齐基线**：
> - UI 框架与组件契约：`nsh 0.11.0`（`nsh-core` / `nsh-base` / `nsh/mobile` / `nsh/desktop` / `nsh-extra`）及 `nsh-platform-harmonyos 0.11.0`
> - 语义 Token 契约：`design/theme.json`（默认 **NSH 草绿 Grass-Green** 主题：`primary` `#c6ef6a` Light / `#c4ec6a` Dark、`primary-foreground` `#13160c`、`primary-border` `#9cc43a`/`#8db536`、浅底校准文字/图标色 `accent-ink` `#3f7306`/`#c6ef6a` `>= 4.89:1`、柔和浅底 `primary-tint`；运行状态色 `status-connected` / `status-relay` / `status-warn` / `status-error` / `status-info` / `traffic-rx` / `traffic-tx` / `destructive` 等）
> - 协议与内核能力：EasyTier Core `v2.7.2` + `easytier-ohrs` HAR + HarmonyOS `VpnExtensionAbility`

---

## 1. 核心 VPN / Mesh 运行态状态机

### 1.1 六态运行状态机（Mermaid `stateDiagram-v2`）

```mermaid
stateDiagram-v2
    [*] --> disconnected

    disconnected --> authorizing : "请求启动且需系统 VPN 授权 / 桌面提权"
    disconnected --> connecting : "已授权或 no_tun 模式启动"

    authorizing --> connecting : "授权通过且 attemptId 匹配"
    authorizing --> disconnected : "用户取消授权或中止启动"
    authorizing --> error : "授权被拒 / 策略不支持 / 授权超时"

    connecting --> connected : "TUN fd 绑定成功且收到内核有效快照"
    connecting --> disconnecting : "连接中途用户点击取消"
    connecting --> error : "配置校验失败 / 端口冲突 / 保护回调致命错误"

    state connected {
        [*] --> healthy
        healthy --> degraded : "所有对端离线 / 仅中继且高丢包 / DHCP 待分配 / 部分路由失败"
        degraded --> healthy : "对端恢复可达且路由与 IP 正常"
        healthy --> reconnecting : "物理切网 (Wi-Fi <-> 5G) 或软重启触发"
        degraded --> reconnecting : "物理切网或手动软重连触发"
        reconnecting --> healthy : "内核软重启成功且保留/重建 TUN 完成"
        reconnecting --> degraded : "内核软重启成功但对端暂未恢复"
        healthy --> stale : "心跳/采样超时 > 5s 或 IPC 断连"
        degraded --> stale : "心跳/采样超时 > 5s 或 IPC 断连"
        reconnecting --> stale : "重连期间 IPC 断连或采样超时 > 5s"
        stale --> healthy : "IPC 重连成功并收到新鲜快照"
        stale --> degraded : "IPC 重连成功但网络处于降级态"
        stale --> reconnecting : "用户点击状态横幅「软重连」"
    }

    connected --> disconnecting : "用户断开 / 切换配置 / 系统撤销 VPN / 跨端接续"
    connected --> error : "扩展进程崩溃 / TUN 异常销毁 / socket protect 致命失败"

    disconnecting --> disconnected : "内核停止 + TUN 释放 + 宿主锁归还"
    disconnecting --> error : "停止超时或内核拒绝停止（进入恢复围栏）"

    error --> authorizing : "用户点击「重试」且需重新授权"
    error --> connecting : "用户点击「重试」或清理围栏后重连"
    error --> disconnected : "用户关闭错误态或完成孤儿资源清理"
```

### 1.2 完整状态转换矩阵

| 源状态 | 触发事件（Trigger） | 守卫条件（Guard） | 目标状态 | 关键副作用（Side Effects） | 用户界面反馈 |
|---|---|---|---|---|---|
| `disconnected` | 用户拨动 Hero 右上 `MasterSwitch` / 快捷切换 / 桌面卡片启动 | 配置本地校验通过；`!no_tun` 且未完成 OS VPN 授权（或桌面 `Normal` 模式未提权） | `authorizing` | 分配新 `attemptId` 与递增 `generation`；写入持久化 `operationMarker`；序列化入 `operationQueue` | Hero 右上 `MasterSwitch` 锁定 `aria-busy="true"` + 脉动/微旋，左侧状态文案切为 `"授权中…"` 并显现静默「取消」；状态点呈 `status-info` |
| `disconnected` | 同上 | 配置通过校验且（已有 OS 授权 或 `no_tun=true`） | `connecting` | 分配 `attemptId`；同步配置至存储/扩展；启动 `VpnExtensionAbility` / Core 实例 | Hero 右上 `MasterSwitch` 锁定 `aria-busy="true"`，状态文案切为 `"连接中…"` 并保留静默「取消」；状态点低频脉动 |
| `authorizing` | 系统授权通过回调 / 扩展 `onCreate` 收到句柄 | `event.attemptId === activeAttemptId` 且未被 Cancel | `connecting` | 通过独立通道完成 fd / ashmem / socket 交接；启动 `NativeSocketProtectionService` | 状态文案由 `"授权中…"` 更新为 `"连接中…"`，Hero 副提示说明正在建立隧道 |
| `authorizing` | 用户点击取消（弹窗取消或 App 内静默「取消」） | — | `disconnected` | 递增 `generation` 废弃当前 `attemptId`；清除 `operationMarker` | `MasterSwitch` 解锁回落 OFF 态（`"已断开"`）；显示轻量 Toast `"已取消连接"` |
| `authorizing` | 授权被拒绝 / 设备策略禁止 / 等待超时（15s） | `event.attemptId === activeAttemptId` | `error` | 清理未就绪资源；清除 `operationMarker`；记录 `errorCode` | `MasterSwitch` 回落 OFF 态；Hero 呈现 `status-error` 横幅与「重试」/「查看说明」CTA |
| `connecting` | 内核上报 TUN 就绪 + `setTunFd()` 成功 + 收到首帧快照 | `event.generation === currentGeneration` 且虚拟 IP 已就绪（或 `no_tun` 就绪） | `connected.healthy` | 清除 `operationMarker`；启动实时采样与流量图；发布 HarmonyOS 实况窗/更新系统菜单栏托盘图标 | `MasterSwitch` 切换为 **NSH 草绿 `primary` ON 态**（白色 `knobOn` + `primary-border`），Hero 浮现柔和草绿连接光晕，状态文案切为 `"已连接"`；展示可点复制虚拟 IP 与实时速率（Desktop 含无边框吞吐波浪图；Phone 将折线图收纳于推入的 `连接详情 ›` `NavPage` 保持首页呼吸感） |
| `connecting` | TUN 就绪但 DHCP 仍为 `waiting` 或所有初始节点暂不可达 | 同上 | `connected.degraded` | 同上，保持 TUN 存活并持续重试初始节点 | `MasterSwitch` 呈 ON 态，状态文案与状态点转琥珀 `status-warn` `"已连接 · 降级"`；IP 区显示 `等待分配…` |
| `connecting` | 用户点击静默「取消」 | — | `disconnecting` | 递增 `generation`；下发 `stop` 至工作线程/扩展 | `MasterSwitch` 保持锁定 `aria-busy="true"` + `disabled`，状态文案切为 `"断开中…"` |
| `connecting` | 配置解析失败 / 监听端口占用 / `VpnConnection.create` 重试 3 次耗尽 / `protect` 致命失败 | — | `error` | 回滚销毁半成品 TUN 与实例；记录诊断日志 | `MasterSwitch` 回落 OFF 态；Hero 展示可读错误原因 +「编辑配置」/「重试」/「查看日志」 |
| `connected.healthy` | 对端全部离线、仅余高丢包中继、或部分子网路由写入 OS 失败 | 实例仍存活且心跳新鲜（`<= 5s`） | `connected.degraded` | 保留隧道；在路由表标记失败/跳过条目 | 状态文案与状态点转琥珀 `"已连接 · 降级"`；健康条提示具体降级原因 |
| `connected.healthy` / `degraded` | `NetworkChangeWatchdog` 捕获默认物理网切换（Wi-Fi ↔ 5G）或用户点击软重连 | 非自身 `vpn-tun` 变化；`baselineSet === true` | `connected.reconnecting` | `beginKernelRestart()` 冻结 TUN 重建；在 `taskpool` 线程执行内核软重启 | `MasterSwitch` 锁定 `aria-busy="true"`，状态文案 `"重连中…"`；Hero 顶部显示 `status-info` 横幅 `"网络切换，正在重连…"`，不清空现有虚拟 IP 占位 |
| `connected.reconnecting` | 内核软重启成功且 `completeKernelRestart(true)` | 未被用户中止；路由无变化则直接复用原 TUN fd，有变化则 500ms 稳态防抖后重建 | `connected.healthy` 或 `degraded` | 恢复采样与实况窗速率更新；记录切网恢复事件 | `MasterSwitch` 恢复稳定 ON 态；横幅自动收起，Toast 提示 `"网络已自动恢复"`（仅在前台展示） |
| `connected.reconnecting` | 内核软重启在旧实例停止后拉起失败 | `stopped === true && started === false` | `error` | 销毁残留 `vpn-tun`；重置续传与实况窗 | `MasterSwitch` 回落 OFF 态并切为 `error`，提示 `"网络切换后重连失败"` +「立即重试」 |
| `connected.*` | 距上次有效采样/心跳超过 `5000ms` 或扩展 IPC Socket 断开 | 非用户主动停止 | `connected.stale` | 速率显示归零（防止展示陈旧假速率）；后台尝试重连 IPC 并请求 `status` 对账 | Hero 展示 `status-warn` 横幅 `"状态暂不可确认（已中断 Ns）"` +「软重连」/「查看日志」 |
| `connected.*` | 用户拨关 Hero `MasterSwitch` / 切换配置 / OS 系统设置关闭 VPN / `onContinue` 跨端接续 | — | `disconnecting` | 写入 stop 围栏；关闭采样；停止内核；销毁 TUN 并等待 `RuntimeHostLease` 释放 | `MasterSwitch` 锁定 `aria-busy="true"` + `disabled`，状态文案切为 `"断开中…"`；实况窗与托盘移除活跃状态 |
| `connected.*` | 扩展进程异常退出 / `socket_protection_failed` 致命错误 | — | `error` | Fail-stop：停实例、毁 TUN、写入崩溃诊断快照 | `MasterSwitch` 回落 OFF 态；展示 `status-error` 横幅 +「重试」+「分享诊断」 |
| `disconnecting` | 停机确认 + TUN 已移除 + 租约释放 | — | `disconnected` | 清除 `operationMarker`；清空实时对端缓存；重置托盘与桌面卡片 | `MasterSwitch` 稳定回落中性 OFF 态（`"已断开"`）；若为配置切换则立即触发下一配置启动 |
| `disconnecting` | 停止超时或 `kernel_stop_rejected` | — | `error` | 保留持久化恢复围栏（`recoveryFence=true`），阻止重叠启动 | 锁定 `MasterSwitch` 为禁用态，展示 `"停止未确认，请执行恢复清理"` +「强制清理并重置」按钮 |
| `error` | 用户拨动 `MasterSwitch` 或点击「重试」/「恢复并重连」 | 围栏已清理或通过无宿主验证 | `authorizing` / `connecting` | 清理旧错；开启新 `attemptId` | 进入正常启动流 |

### 1.3 四大界面载体状态视觉映射

> 所有颜色严格引用 `design/theme.json` 语义 Token，严禁写死色值；所有数字、速率、延迟与倒计时使用 `font-mono tabular-nums`。
>
> **NSH 草绿（Grass-Green）C 端统一色彩与表面语言**：
> - 默认 `primary` 采用 NSH 标志性草绿（Light `#c6ef6a` / Dark `#c4ec6a` + `primary-border` `#9cc43a`/`#8db536`），其上的文字与图标严格使用高对比深墨 `primary-foreground`（`#13160c`，对比度 `13.90:1` L / `13.55:1` D AAA）；
> - **严禁在浅色背景（`card` / `background`）上直接渲染 `#c6ef6a` 文字或细图标**——浅底上的品牌文字、选中图标、链接与空态圆形徽章图标一律使用校准后的 `accent-ink`（Light `#3f7306` `5.73:1` / Dark `#c6ef6a` `12.11:1`），底托使用柔和 `primary-tint`；
> - **统一单绿语言（零双绿冲突）**：**Hero 主连接开关（`MasterSwitch`）ON 轨道**、常规 `Switch` ON 轨道与延迟提交 `Checkbox` 选中态**全部统一使用 NSH 草绿 `primary` + `primary-border` + 白色 `knobOn`（或 `#13160c` 深墨勾选）**，并在已连接 Hero 右上辅以柔和 `hero-aura`（`rgba(198,239,106,0.18)` L / `rgba(196,236,106,0.10)` D）径向光晕；翡翠绿 `status-connected`（`#0d734a`/`#45d49a`）**严格收敛于遥测状态点、P2P 延迟读数与路由生效徽章**；
> - **C 端去边框柔和层次**：Desktop 卡片使用极轻微 `card-border` 发丝边（`rgba(16,19,25,0.07)` L / `rgba(255,255,255,0.07)` D、`radius-hero: 16px`）与自然明度差（Dark `background: #14161b` / `card: #1d2027`）；**Phone 卡片 100% 无外框线（`border: none`，`radius-mobile-card: 20px` 连续圆角）**，依靠 `mobile-background`→`mobile-card`（Light `#f2f2f7`→`#ffffff` / Dark OLED `#0c0e12`→`#1a1d24`）自然浮出，毛玻璃底栏与滚动顶栏使用 `glass-surface` + `blur(24px)`，仅组内行间保留 `0.5px` 内缩分隔线。
>
> **三端总览页严格执行「全高单侧栏 / 原生移动呼吸感 + 顶栏右上草绿主开关 + 零空壳噪声」**：
> - **无配置空态（`empty`，`configs.length === 0`）**：不渲染任何空 Hero 卡、死折线图、`0 B/s` 指标带或空表头。Desktop 居中 `480pt` 冷静画布（`56pt` 圆形草绿光晕徽章 + **1 颗草绿主 CTA `新建网络` + 1 颗抬升 `导入配置`** + 1 组 3 行 Inset Grouped `快速开始`，侧栏不重复放 `+ 新建`）；Tablet/Foldable 折痕安全双栏引导；Phone 原生 `28pt` 大标题 + `68pt` 圆形草绿光晕徽章 + `48pt` 圆角胶囊草绿主 CTA + 无边框 `20pt` `快速开始`（零截断 1 行短副文）。
> - **已配置未连接空闲态（`idle` / `disconnected`）**：Hero 保留顶栏右上 `MasterSwitch`（OFF），将无意义的 `0.00 MB/s` 与平直空折线图替换为清晰的 **配置就绪摘要**（虚拟 IP / 初始节点数 / 加密 / 路由策略）；Desktop/Tablet Hero 下方用冷静的 **未连接预检卡** 替代空对等节点表；Phone 仅保留紧凑无边框空闲 Hero + `我的网络`。
> - **已连接运行态（`connected`）**：Desktop 为单张通透 `16pt` C 端连接卡（柔和草绿光晕 + 草绿 `MasterSwitch` + IP 胶囊 + 内联速率/节点路由计数 + 无边框波浪图 + 折叠 `连接详情 ▾`）+ 卡片外独立 `SectionHead` 标题引领的 `活跃节点` 清单（彻底取消 5 列 B2B KPI 网格）；Phone 为无边框 `20pt` 触感连接 Hero（草绿光晕 + `52×30pt` 草绿 `MasterSwitch` + IP 胶囊 + 2 列清爽速率胶囊 + `连接详情 · N 节点 · M 路由 ›`，**折线图移入推入的 `连接详情` `NavPage`**）+ 干净单选 `我的网络`（每行仅 1 个状态点 + 尾部单一 `✓`，严禁泥绿底色铺满或 4 重绿标堆叠）。

| 运行状态 | Hero Card（顶栏右上草绿 `MasterSwitch` + C 端柔和卡片） | 网络列表行（Desktop 全高 Sidebar / Tablet 左栏 / Phone `我的网络`） | OS 系统菜单栏托盘（`Tray`） | HarmonyOS 实况窗（`LIVE_VIEW`）& 桌面卡片 |
|---|---|---|---|---|
| `empty`（`0` 配置） | **不显示 Hero 卡与空图表**；Desktop 居中 `480pt` 画布（`56pt` 圆形 `primary-tint` 光晕徽章 + 1 颗草绿 `新建网络` + 1 颗 `导入配置` + 3 行 Inset Grouped `快速开始`）；Phone 居中 `68pt` 圆形光晕徽章 + `48pt` 胶囊主 CTA + 无边框 `20pt` `快速开始`（短副文零截断） | Desktop 全高 Sidebar 仅示静默文案 `"暂无网络配置"`（**不重复放置 `+ 新建` 按钮**）；Tablet 展开态左半屏品牌引导与主 CTA、右半屏 3 条快速开始（避让折痕）；Phone 呈现无边框 `快速开始` 组 | OS 菜单栏单色图标；菜单顶行 `"EasyTier · 尚未配置网络"` + `"新建或导入网络…"` | 实况窗不显示；桌面卡片提示 `"点击配置网络"` |
| `disconnected`（空闲就绪态） | 顶栏右上：`MasterSwitch` 呈冷静中性内凹 OFF 态，左侧文案 `"未连接"` / `"已断开"`（`muted-foreground` + 灰点）；中段替换死图表为 **配置就绪摘要**（`虚拟 IP` · `初始节点` · `加密` · `路由策略`）；Desktop/Tablet 下方为 **未连接预检卡**（`测试初始节点` / `编辑配置`）；Phone 保持紧凑无边框空闲 Hero + `我的网络` | 左侧 `8pt` 空心灰环；副标题显示网络名与对端数；**Desktop Sidebar / 多隧道**显示状态点 + 悬停/选中时显现的 `24×24pt` 静默 Play 图标按钮（`stopPropagation()`）；**Phone / 单隧道 `我的网络`** 为无边框 `20pt` 组内 `56pt` 单选 Radio 行（`role="radio"`，选中态仅尾部单一 `✓`，**零整行绿底铺色**） | OS 菜单栏单色图标；菜单顶行 `"EasyTier · 已断开"` | 实况窗不显示；桌面卡片（`1×2`/`2×2`）星标播放按钮为未运行态 |
| `authorizing` | 顶栏右上：`MasterSwitch` 锁定 `aria-busy="true"` + 脉动/微旋，左侧状态文案 `"授权中…"`（`status-info`）+ 静默内联「取消」；横幅提示完成系统弹窗确认 | `8pt` 蓝色脉动点；副标题 `"授权中…"`；所有同步控制锁为 `aria-busy="true"` + `disabled` | 图标叠加中性小点；菜单顶行 `"正在等待系统授权…"` | 实况窗不显示；卡片显示过渡加载指示 |
| `connecting` | 顶栏右上：`MasterSwitch` 锁定 `aria-busy="true"` + 脉动/微旋，左侧状态文案 `"连接中…"`（`status-info`）+ 静默内联「取消」；IP 区显示骨架条 | `8pt` 蓝色脉动点；副标题 `"连接中…"`；同步按钮锁定 `aria-busy="true"` 并显示内联微旋转图标 | 图标叠加蓝色脉冲角标；菜单顶行 `"正在连接 <名称>…"` | 实况窗不显示（避免未建连误报）；卡片保持过渡态 |
| `connected.healthy` | 顶栏右上：`MasterSwitch` 呈 **NSH 草绿 `primary` ON 态**（白色 `knobOn` + `primary-border`）并伴随右上柔和 `primary-tint` 径向光晕，左侧翠绿状态点 + `"已连接"`（+ Phone 持续时长 `04:28`）；中段展示可点复制虚拟 IP 胶囊 + 清爽 `↓/↑` 速率（Desktop 含内联可点 `6 节点 · 2 路由` + 无边框波浪图 + 折叠 `连接详情 ▾`；Phone 展示 2 列清爽速率胶囊 + 底部发丝线 **`连接详情 · 6 节点 · 2 路由 ›`**，**将折线图移入推入的 `连接详情` `NavPage`**） | `8pt` 翠绿实点；副标题显示 `10.126.126.1 · 6 节点`；Desktop 悬停/选中显现 `24×24pt` Stop 图标按钮；Phone 单选行保持干净白/深灰卡面 + 单一尾部 `✓`（**无整行绿底染色与多余徽章**，左滑编辑/删除） | OS 菜单栏图标叠加翠绿实点；菜单列出运行网络、虚拟 IP 复制项、聚合 `↓/↑` 速率 | 实况窗胶囊显示实例名 + 实时 `↑/↓` 速率（≥5s 节流刷新，30s 心跳）；桌面卡片按钮切为暂停图标 |
| `connected.degraded` | `MasterSwitch` 保持 ON 态，左侧状态点与文案转琥珀 `status-warn` `"已连接 · 降级"`；顶部显示琥珀降级说明条（如 `"仅中继可用"` / `"等待节点响应"`） | `8pt` 琥珀实点；副标题 `"已连接 · 降级"` | 图标叠加琥珀角标；菜单顶行标注 `"已连接（降级）"` | 实况窗副文本追加 `"· 降级"` |
| `connected.reconnecting` | `MasterSwitch` 锁定 `aria-busy="true"` + 微旋，左侧状态文案 `"重连中…"`（`status-info`）；顶部条 `"检测到网络切换，正在保持隧道重连…"`；保留旧 IP 灰显 | `8pt` 蓝/琥珀脉动点；副标题 `"切网重连中…"`；同步控制锁 `aria-busy="true"` | 图标叠加琥珀角标；菜单顶行 `"正在重连 <名称>…"` | 实况窗文本更新为 `"网络切换，重连中…"` |
| `connected.stale` | `MasterSwitch` 保持当前态，状态点转琥珀警告 `"状态待确认"`；速率置 `0 B/s` 并灰显；顶部琥珀横幅提供「软重连」「查看日志」 | `8pt` 琥珀空心环；副标题 `"状态采样中断"` | 图标叠加琥珀角标；菜单顶行 `"状态待确认 · 点击检查"` | 实况窗停止刷新速率并提示 `"状态待确认"` |
| `disconnecting` | 顶栏右上：`MasterSwitch` 锁定 `aria-busy="true"` + `disabled`（防双击竞态），左侧状态文案 `"断开中…"`（`muted-foreground` + 微旋） | `8pt` 灰点加载；同步控制锁 `aria-busy="true"` + `disabled` | 图标恢复中性；菜单顶行 `"正在断开…"` | 立即撤销实况窗；卡片恢复播放图标 |
| `error` | `MasterSwitch` 回落 OFF 态，左侧状态文案 `"连接失败"`（`status-error`）；错误详情条（可读摘要 + 折叠技术错误码）+「重试」「编辑配置」「查看日志」 | `8pt` 猩红实点；副标题显示简短失败原因 | 图标叠加猩红角标；菜单顶行 `"连接失败 · 查看详情"` | 撤销实况窗；若为后台意外中断则发送一条高优先级错误通知 |

> **macOS 托盘提示说明**：受上游 macOS 27 `NSToolTipManager` 悬停气泡卡死缺陷（EasyTier `#2918`）影响，macOS 平台默认关闭 `TrayOptions.tooltip`，将状态摘要全部收敛至托盘菜单顶部只读项。

### 1.4 平台级工程不变量（强制约束）

1. **HarmonyOS 首次授权 Pending-Promise 守卫**（源自 `harmonyos-simulator-vpn/SKILL.md`、`h-strongswan`、`h-openconnect`）：
   - 首次调用 `vpnExtension.startVpnExtensionAbility()` 弹出系统 VPN 授权框时，系统 Promise 在扩展 `onCreate` 之后仍可能长期处于 Pending 状态；部分模拟器镜像中 `updateVpnAuthorizedState()` 返回 `true` 亦不代表授权记录已落地。
   - **硬性规则**：UI **绝对禁止**将 `startVpnExtensionAbility()` resolve 等同于 `connected`；扩展启动后即通过与当前 `attemptId` 绑定的 IPC/ashmem 通道完成配置交接，**唯有当扩展进程真实完成 `VpnConnection.create()` 并将有效 `tun_fd` 经 `setTunFd()` 注入内核且收到运行确认后**，状态机才允许跃迁至 `connected`。
2. **串行化 `operationQueue` 与 `attemptId / generation` 防竞态**：
   - 所有启停、切换、模式变更与软重启统一进入单条 FIFO 异步操作队列，防止双击「连接/断开」或快速切换配置导致旧销毁与新创建交叉。
   - 每次 `stop` 或新 `start` 立即递增单调 `generation`；任何迟到的授权回调、IPC ACK 或快照帧若 `generation < currentGeneration` 一律丢弃，杜绝延迟授权框事后拉起“僵尸 TUN”。
3. **Wi-Fi ↔ 5G 切网看护与 TUN 保持软重启**（源自 `EasyTier-ArkTS` `NetworkChangeWatchdog.ets` 与 `EntryVpnConnectionService.ets`）：
   - 通过不带 `NetSpecifier` 的 `connection.createNetConnection()` 仅监听默认物理承载网络（Wi-Fi / 蜂窝 / 以太网），排除自身 `vpn-tun` 上下线避免重启死循环；启动时捕获首帧 `currentNetId` 作为 `baseline`，避免冷启动误触发。
   - 切网触发时，阻塞式 NAPI 停启必须在工作线程（`taskpool` / 后台 Rust 线程）执行，严禁阻塞 UI 主线程触发 `LIFECYCLE_TIMEOUT` 冻屏强杀。
   - 重启期间冻结 TUN 销毁（`beginKernelRestart`），软重启成功后若路由签名未变化则直接 `setTunFd()` 复用现有 `vpn-tun` fd（系统 VPN 图标不闪烁）；若子网路由变化，则经过 **500ms 稳态防抖窗口** 后再重建 TUN，失败最多重试 3 次并支持回滚至 `lastSuccessfulRequest`。
4. **孤儿状态恢复围栏与心跳超时（`> 5s`）**：
   - 启停前写入轻量化持久化操作标记（`operationMarker`），仅在终态确认后清除；并由跨进程文件锁 `RuntimeHostLease` 唯一证明宿主存活（进程崩溃时 OS 自动释放 fd 锁）。
   - UI 重启若发现残留 `operationMarker` 或快照宣称已连接但拿不到活宿主租约，立即进入 `error`（恢复围栏模式），禁用普通「连接」按钮，引导用户点击「清理并恢复」；运行中若 `runtimeStats` 或内核流量心跳超过 `5000ms` 未更新，自动降级为 `connected.stale` 并将界面速率归零，严禁拿过时数据冒充当前连通。

---

## 2. 多网络并发 vs. HarmonyOS 单隧道槽位交互模型

不同操作系统的系统级 VPN 隧道模型存在根本差异，界面必须诚实透明地表达能力边界，而不是在用户点击后抛出晦涩的 `another_runtime_is_active` 报错。

### 2.1 平台能力对比与交互规则

| 维度 | 桌面多实例模式（macOS / Windows / Linux） | Android 多路复用模式 | 单隧道槽位模式（HarmonyOS 手机 / 平板 / 2-in-1，iOS） |
|---|---|---|---|
| **底层隧道模型** | 操作系统允许创建多个独立 TUN 接口（按 `dev_name` 自动区分） | 后端 `NativeInstanceManager` 将多个实例多路复用至单个 `VpnService` fd | HarmonyOS `VpnExtensionAbility` / `vpn-tun` 与 iOS `NEPacketTunnelProvider` 仅允许**单个活跃系统 VPN 隧道**（HarmonyOS 2-in-1 同样受此限制） |
| **列表页头部能力标识** | 顶部显示聚合运行数胶囊，如 `2 个网络运行中 · ↓ 1.4 MB/s ↑ 320 KB/s` | 同桌面多实例（若存在冲突网段时提示路由合并告警） | 列表顶栏展示轻量只读胶囊 **`单隧道槽位`**（Desktop/Tablet 点击弹 `Popover`；Phone 点击弹轻量说明 Bottom `Sheet` 或作为分组 Footer 文案） |
| **列表行控制形态（消除重复开关）** | Sidebar / Tablet 左列表行显示实时状态点（`●` 运行 / `◌` 过渡 / `○` 空闲）+ 悬停/选中时显现的静默 `24×24pt` Play/Stop 图标按钮（`e.stopPropagation()`，不冒泡切行；**严禁在总览主区放第二组开关卡片墙或 4-KPI 卡片网格**） | 同桌面多实例 | **严禁在互斥配置行上放置多个独立 `Switch`**！统一采用原生 **单选 Radio / Checkmark（`✓`）行**（`role="radio"`，`aria-checked`，左状态点 + 名称 + IP/节点数，右勾选 `✓`），仅在 Hero 顶栏右上角保留**唯一权威 `MasterSwitch`** |
| **切换活跃网络交互** | 无冲突；多网络同时在侧边栏高亮翠绿点，点击行仅切换右侧详情视图，点行内 Play/Stop 图标独立启停对应网络 | 同左 | **空闲态轻点未选行**：立即选中该配置更新 Hero 预览（不自动拨号）；**运行态轻点未运行行**：若当前网络无高影响服务，直接串行执行 `disconnecting(A) → connecting(B)` 并在 Hero 显示 `"正在从 <A> 切换至 <B>…"`；若 A 正运行 Exit Node / 活跃 WireGuard 客户端 / 端口转发，先弹紧凑 `380–400pt` NSH 确认 `Dialog`（Desktop/Tablet）或 **Bottom Action `Sheet`**（Phone） |
| **`no_tun` 特殊实例提示** | 与正常 TUN 实例完全并行 | 与正常实例并行 | 默认仍按单实例编排以降低心智负担；若用户在编辑页开启「无 TUN 模式（仅 SOCKS5/中继）」，界面标注 `"无虚拟网卡 · 不接管系统路由"` |
| **托盘 / 快捷入口** | 托盘（`268pt` NSH `Popover`）列出全部网络及各自 `Switch`（`26×15pt`，`e.stopPropagation()`）+ 底部「全部断开」 | 通知栏/Quick Settings Tile 记忆并恢复上一组活跃网络 | 桌面 2-in-1 托盘与 HarmonyOS 桌面卡片展示当前唯一活跃/收藏实例的一键启停与快速切换子菜单 |

### 2.2 顶栏右上主开关、总览信息节食与异步切换交互模型（Prominent Master Switch & Declutter）

为实现 **0.2 秒首眼定位主开关**、彻底消除同屏视觉杂乱与「假瞬切」体验，全端强制遵循以下四条契约（严格对齐 `01-*` §2.5.1 / §2.6.3 与 `02-*` Screen 1）：

1. **醒目顶栏右上 NSH 草绿主开关 + C 端柔和表面层次（Zero Full-Width SaaS Chrome / Zero Double-Sidebars / Zero Mobile Box Borders）**：
   - **Hero 顶栏右上 `MasterSwitch`（三端唯一权威启停焦点）**：始终锚定在 Hero 顶栏最右上角，与左侧网络名称水平对齐（Desktop **`44×24pt`** `knob 20pt`，Tablet **`48×28pt`** `knob 24pt`，Phone **`52×30pt`** `knob 26pt` + 纵向 `hitSlop 7–8pt` → `44pt`）；ON 轨道统一使用 **NSH 草绿 `var(--primary)`** + `var(--primary-border)` + 白色 `knobOn` 滑块，已连接时 Hero 右上呈现柔和 `primary-tint` 径向光晕；OFF 轨道为冷静中性内凹轨；左侧紧邻翠绿/中性状态点与实时文案（`已连接`/`已断开`/`授权中…`/`连接中…`/`断开中…`）。
   - **Desktop（`1360×840`，对齐 `nsh-music` 全高单侧栏原生架构）**：
     - **彻底移除横贯窗口顶部的 SaaS 导航栏与窗口内假 `[托盘]` 按钮**！左侧 **`232pt` 全高 Sidebar（`y=0..bottom`）** 紧贴 macOS 红绿灯下方（`44pt` 顶部安全区），自上而下收纳：品牌徽标 + 折叠按钮、紧凑集成 **`⌘K` 快速搜索框**、3 个静默工作区主导航（`网络` / `节点与路由` / `诊断与日志`，零数字圆标，仅诊断出错示极简红点）、简洁网络列表（悬停/选中显现 `24×24pt` 静默 Play/Stop 图标，`e.stopPropagation()`），以及底部 **`设置 (⌘,)`**（点击弹出**独立 `760×560pt` macOS 偏好设置子窗口**，绝不嵌套双侧栏！）与可点击引擎状态行。OS 系统托盘仅挂载于操作系统菜单栏。
     - 右侧工作区从 `y=0` 起步，顶部为透明无边框 **`44pt` 窗口拖拽栏**（仅页面滚动后柔和浮现底部分隔线），只放置当前上下文标题/返回与至多 1–2 个上下文动作（总览/节点页放 `+ 新建`，编辑器放 `TOML 预览` + `保存`；隐私防窥仅开启时示极简琥珀胶囊）。
     - 总览区仅留 2 块通透内容：**① 柔和 `16pt` 圆角微边连接卡**（草绿连接光晕 + 顶栏右上 `44×24pt` 草绿 `MasterSwitch` + `编辑` + `⋯` 锚定 NSH `Menu`；可点复制 IP 胶囊 + 内联清爽 `↓/↑` 速率与可点 `6 节点 · 2 路由` 摘要 + 无边框波浪图 + 折叠 `连接详情 ▾`，彻底消除 5 列 B2B KPI 网格）+ **② 卡片外独立 `SectionHead` 标题引领的紧凑 `活跃节点` 清单**（前 4–5 行 + `查看全部 →`）。
   - **Tablet / Foldable（`1024×768` / `820×1024`）**：保留干净的通高 `72pt` 触控 Icon Rail 与折痕安全 2-Pane 布局（`reserved_regions(Division)` 避让），同步采用统一的 NSH 草绿 `MasterSwitch`、柔和连接光晕与微边卡片。
   - **Phone（`390×844`，真正原生 iOS 26 / HarmonyOS Next C 端体验）**：
     - **100% 无外框线 `18–20pt` 连续圆角卡片**（Light `#f2f2f7` → `#ffffff` / Dark 深邃 OLED `#0c0e12` → `#1a1d24`，严禁给移动端卡片套 `1px` 灰色线框！仅组内行间用 `0.5px` 内缩发丝线）；
     - 顶部为 **`28pt Bold` 原生大标题（Large Title）**（滚动前完全透明无分割线，上滑平滑折叠为 `44pt` 毛玻璃模糊栏 + 极细底线）+ 右侧单一圆形 `34pt` 柔底 **`+`** 按钮（`44pt` 热区）；
     - 首页**仅保留 2 块**：**① 触感无边框 `20pt` Hero 卡**（已连接时右上柔和草绿径向光晕 + 网络名 + `已连接 · 04:28` | 右 **`52×30pt` 草绿 `MasterSwitch`**；中段可点复制虚拟 IP 胶囊 + 2 列清爽速率胶囊 `↓ 4.82 MB/s` / `↑ 1.36 MB/s`；底部发丝线 **`连接详情 · 6 节点 · 2 路由 ›`** 推入二级 `NavPage` 承载完整吞吐折线图、NAT/STUN 与加密详情 + 静默 `⋯` 唤起 Bottom Action `Sheet`）+ **② 无边框 `20pt` `我的网络` 单选列表**（`56pt` 干净行，单状态点 + 单一尾部 `✓`，彻底取消整行泥绿铺底与多重绿标堆叠）；
     - 底部为 **毛玻璃半透明原生 `TabBar`**（`backdrop-filter: blur(24px)` + `0.5px` 极细顶边 + `22pt` 矢量图标 + `10.5pt` 标签 + `accent-ink` 激活着色，**彻底移除笨重的 Material-3 椭圆胶囊底块**，推入任意二级 `NavPage` 时自动隐藏）。
2. **诚实的异步过渡态（Async Pending Lock — 禁止 0ms 瞬切）**：
   - **启动**（`authorizing` → `connecting` → `connected`，原型模拟总时长 `~650–800ms`）与 **断开**（`disconnecting` → `disconnected`，原型模拟 `~450–500ms`，**严禁 0ms 瞬断**）均须经完整过渡态。
   - 过渡期间，Hero `MasterSwitch` 与 Sidebar / Tablet / Tray 中的关联控件**同步置为 `aria-busy="true"` + `disabled`**，呈现柔和脉冲/微旋指示器，拦截双击与并发竞态；在 `authorizing`/`connecting` 阶段保留静默内联「取消」用于中止握手；若授权拒绝、配置失效或停机失败，严格回滚至真实终态（`error` 或原稳定态）。
3. **只读 `${ENV}` 配置的操作边界**：
   - `readOnlyEnv === true` 仅锁定配置编辑器内的所有表单输入、`Checkbox` 与 `Switch`（`disabled` + `aria-disabled="true"` + `opacity: 0.4`），**绝不禁用** Hero `MasterSwitch`、Sidebar 与托盘对该配置的**连接 / 断开 / 切换**操作。
4. **四类布尔与选择控件语义分工（主开关 vs 立即生效 vs 延迟保存 vs 互斥单选）**：
   - **`Hero Master Switch`（异步隧道总开关）**：专用于三端 Hero 顶栏右上（Desktop `44×24pt` / Tablet `48×28pt` / Phone `52×30pt`），ON 轨道统一使用 **NSH 草绿 `primary` + `primary-border` + 白色 `knobOn`**（伴随柔和连接光晕），完整支持 `aria-busy` 过渡锁定与实时状态文案联动。
   - **`Switch`（常规立即生效）**：`设置` 中的即时偏好（`实况窗`、`切网重连`、`开机自启`、`最小化托盘`、`隐藏 Dock`、`隐私保险库`）、`应用分流` 开关、分享弹窗中的 `剥离本机字段` 开关、以及桌面多隧道托盘快捷项（`28×16pt` Desktop / `38×22pt` Touch / `26×15pt` Tray）。*(Phone 原生分组配置编辑器遵循 iOS/HarmonyOS 习惯保留 `Switch`，但明确呈现顶栏未保存状态与 `保存` 提交语义。)*
   - **`Checkbox`（延迟提交表单）**：Desktop 与 Tablet 配置编辑器中的所有布尔选项全部采用 **NSH `Checkbox`**（`16×16pt` Desktop / `20×20pt` Tablet，`r 5–6pt`，`role="checkbox"`，`aria-checked`，NSH 草绿 `primary` 填充 + 深墨 `primary-foreground` `#13160c` 勾选，整行可点），清晰传达「需点击 `保存配置` 后才生效」。
   - **`Radio` / Checkmark（互斥单选）**：Phone / HarmonyOS 单隧道 `我的网络`、桌面引擎模式（`Normal`/`Service`/`Remote`）、身份认证模式（`共享密钥`/`临时凭证`）。

---

## 3. 端到端核心用户流（Flows A – G）

### Flow A — 首次启动、零数据引导、快速开始直达与末项删除回落（First Launch, Quick-Start & Last-Profile Empty Transition）

- **入口**：冷启动且本地配置数 `configs.length === 0`、删除最后一个已有网络配置回落空态、点击任意视图的 `+ 新建 / 导入`；以及通过 HarmonyOS AppLinking（`https://easytier.cn` / `deferredLink`）、`easytier://` URI 或系统分享文件拉起应用。
- **核心不变量（Draft-Before-Save + Zero Dead Chrome）**：
  1. **严禁**像旧版官方 GUI 那样点击 `+` 就立刻向磁盘写入空白 `"easytier"` 垃圾配置。新建过程始终在内存草稿对象（`ConfigDraft`）中进行，用户取消或返回时不产生任何残留配置。
  2. **无配置态绝不渲染空 Hero 卡、死折线图、`0 B/s` 指标带或空对等节点表头**，主工作区聚焦于清晰、低压力的入网引导与一步直达卡片。
- **交互步骤**：
  1. **零配置引导画布（`configs.length === 0`，克制聚焦、零重复 CTA 堆砌）**：
     - 居中展示柔和圆形草绿光晕徽章（Desktop `56pt` / Phone `68pt`，无方形硬边外框）、主标题 `"尚未配置 EasyTier 网络"`、1 句精炼副文，以及克制的行动层级：Desktop/Tablet 为 **1 颗 NSH 草绿 `primary` 主按钮 `新建网络` + 1 颗抬升次按钮 `导入配置`** + 1 组 3 行无赘述 **`快速开始`** Inset Grouped 列表（彻底去除 3 按钮 + 3 卡片 + 第 4 条横幅 + 侧栏重复 `+ 新建` 的过度堆砌）；Phone 为全宽 **`48pt` 圆角胶囊 NSH 草绿主按钮 `新建或加入网络`** + 无边框 `20pt` **`快速开始`** 3 行列表。
     - **剪贴板自动识别提示**：应用进入前台或渲染空态时，若检测到剪贴板存在合法 TOML / `easytier://` URI / CLI 参数 / DERP JSON，在 `从剪贴板或 TOML 导入` 行右侧直接浮现 `primary-tint` 轻量胶囊 **`一键导入`**（直接进入导入预览确认卡，不另辟第四块独立横幅割裂布局）。
     - **3 条快速开始直达路径（Quick-Start Direct Tab Routing，短副文零截断）**：

| 快速开始路径（Desktop/Phone 统一 3 行 Inset Grouped · Tablet 展开右栏 3 行） | 点击后直接目标（Desktop/Tablet `Dialog` · Phone Bottom `Sheet`） | 首屏预填 / 零多余点击行为 |
|---|---|---|
| **① `使用社区共享节点`**（副文：`免费公益节点，开箱即用`） | 直接打开「新建 / 导入」并默认定位至 **`共享节点` (`SharedNodes`)** 标签页 | 即时展示公益节点负载条与协议标签，勾选节点即自动填入 `peer_urls` 并一键进入保存/连接 |
| **② `从剪贴板或 TOML 导入`**（副文：`支持链接、TOML 与扫码`） | 直接打开「新建 / 导入」并默认定位至 **`剪贴板 / 文件` (`ClipboardOrFile`)** 标签页 | 若剪贴板已识别合法内容，直接预填充并触发解析预览卡；同时提供 `选择 .toml 文件` 与扫码入口 |
| **③ `连接 Web 控制台或临时凭证`**（副文：`托管凭证快速接入`） | 直接打开「新建 / 导入」并默认定位至 **`临时凭证` (`TempCredential`)** 标签页 | 顶部附 1 键切换至 **`Web 配置服务器` (`ConfigServer`)** 标签页，满足企业/团队零手配入网 |

  2. **「新建 / 导入」Sheet / Dialog 全部 6 条入网路径**：
     - **① 快速新建（推荐）**：仅要求输入「网络名称」「网络密钥」（或生成随机高强度密钥）与「初始节点」；支持默认 DHCP 开启。
     - **② 社区共享节点**：内嵌公益节点选择面板（保留 `easytier.cn` v1 最受欢迎的公益节点选择体验：展示节点名、负载百分比条、区域、`可转发`/`禁转发` 徽章、核心版本、协议标签，勾选后自动填入 `peer_urls`，支持按负载筛选）。
     - **③ 剪贴板智能导入**：一键粘贴后由统一解析器按顺序识别：`easytier://` 分享链接 → 标准 TOML 配置（上限 `2 MB`）→ `easytier-core` CLI 启动参数 → DERP Map JSON/URL。识别成功弹出**导入预览确认卡**（展示解析出的名称、节点数、默认勾选「剥离本机主机名与静态 IP」）。
     - **④ 扫码导入**：调用 `nsh-extra` 相机 / HarmonyOS ScanKit 扫描二维码，解码后复用同一导入预览确认卡。
     - **⑤ 导入 `.toml` 文件**：调用 `nsh 0.11.0` 统一 `FileDialog`（HarmonyOS 桥接 `DocumentViewPicker`）选择本地 `.toml`，校验后进入预览确认卡。
     - **⑥ 临时凭证加入 / 接入配置服务器（`easytier-web`）**：输入管理员颁发的 `credential_secret` + 初始节点自动生成启用 `secure_mode` 的只读身份配置，或输入 `udp://config-server.easytier.cn:22020/<user>` 绑定托管控制台。
  3. **保存与即时引导**：点击「保存配置」写入持久化存储，返回 `网络` 页并自动选中新配置（进入空闲就绪态）；点击 NSH 草绿主按钮「保存并立即连接」则直接一步进入 Flow B 拨号。
  4. **删除最后一个网络配置的平滑回落（Last-Profile Deletion Transition：`1 → 0`）**：
     - 用户在 Hero `⋯` 菜单、侧栏右键菜单、Phone Action Sheet 或编辑页删除最后一个剩余网络并经二次确认（`confirm.delete_network`）后：
       1. 若该网络正处于连接或过渡态，先串行完成内核停机与 TUN 销毁（撤销实况窗、更新托盘），再移除磁盘配置；
       2. 同步清空选中态（`selected_id = None`）、关闭右侧 `Peer Inspector`（`inspector_peer_id = None`）与配置编辑器（`editor_open = false`）、重置 Phone `NavStack` 至 `[Root]`；若当前停留在依赖选中网络的详情视图则平滑切回 `网络` 根视图；
       3. 主工作区以 `150ms` 淡入过渡（`reduceMotion()` 下 `0ms`）落回完整的**首次启动空态引导画布**，不残留任何僵尸图表、失效 IP 或报错态，并弹出一条确认 Toast（`toast.profile_deleted`）。
- **三端差异**：
  - **Phone（原生移动范式）**：顶部原生 `28pt Bold` Large Title 导航栏（左 `网络` + 右圆形 `34pt` `+` 按钮）；空态为居中 `68pt` 圆形草绿光晕徽章 + 简短标题副文 + 全宽 `48pt` 圆角胶囊草绿主 CTA（`新建或加入网络`）+ 无边框 `20pt` **`快速开始`** 3 行列表（短副文零截断）；「新建 / 导入」以原生 **Bottom `Sheet`**（顶部 `16px` 圆角、`36×4px` grabber、`var(--scrim)`、底部安全区、`280–320ms` 上滑）弹出，扫码与剪贴板入口置顶。
  - **Tablet / Foldable（折痕安全引导）**：保持通高 `72pt` 左侧触控 Rail；展开态检测到垂直铰链折痕（`reserved_regions()` `Division`）时左半屏呈现品牌徽章、标题/副文与草绿 `新建网络` + `导入配置`，右半屏呈现 3 行快速开始（0px 折痕重叠）；「新建 / 导入」以 NSH 居中 `Dialog`（**`480–520pt`** 宽）呈现。
  - **Desktop / 2-in-1**：左侧全高 `232pt` Sidebar 仅示静默占位 `"暂无网络配置"`（不放重复 `+ 新建` 按钮）；右侧主工作区居中呈现 `max-width: 480pt` 冷静引导画布（`56pt` 圆形光晕徽章 + `新建网络` / `导入配置` + 3 行 Inset Grouped `快速开始`）；支持拖拽 `.toml` 文件直接落入窗口导入；`Cmd/Ctrl+N` 直达新建，`Cmd/Ctrl+I` 直达导入。
- **边界与异常恢复**：
  - 剪贴板为空或非受支持格式 → 不关闭弹窗，在粘贴区下方展示内联错误（`"未识别到有效的 TOML、easytier:// 链接或 CLI 参数"`）并提供「手动粘贴文本」文本框兜底（适配无法静默读剪贴板的系统权限策略）。
  - 导入超 `2 MB` 文件 → 立即拒绝并提示文件过大。
  - 新手教程仅以非阻断式入口存在于空态底部链接与「设置 → 帮助」，避免首次启动强制弹出多页广告阻断主流程。
- **NSH 0.11.0 组件绑定**：`Sheet` / `Dialog`、`Input`、`Button`、`List`、`FileDialog`、`ToastManager`、`nsh-extra::camera`。

---

### Flow B — 连接、断开与跨配置切换（Connect / Disconnect / Switch）

- **入口**：**Hero 顶栏右上 `MasterSwitch`（三端唯一权威入口）**、Desktop/Tablet 多隧道模式下的 Sidebar/左列表行内静默 Play/Stop 图标按钮（`e.stopPropagation()`）、Phone/单隧道模式下轻点 `我的网络` 未运行行触发切换、桌面托盘菜单（`268pt` NSH `Popover`）、HarmonyOS 桌面卡片（`Favorite_widgetCard`）、Android Quick Settings Tile 或 `Cmd/Ctrl+Enter`。
- **交互步骤**：
  1. **空闲就绪态呈现与连接前预检（Idle Ready Summary & Pre-flight Peer Test）**：
     - 当选中网络处于 `disconnected`（空闲态）时，Hero 不再展示平直归零折线图或 `↓ 0 B/s ↑ 0 B/s` 噪声，而是以 1 条发丝线分隔展示清晰的 **配置就绪摘要（Configuration Ready Summary）**：`虚拟 IP`（静态 IP 或 `DHCP 自动分配`）· `初始节点`（`N 个节点`）· `加密与压缩`（如 `AES-256-GCM · ZSTD`）· `路由策略`（`延迟优先` / `P2P 直连` / `仅中继`），并附 1 句轻提示 `"拨动右上角开关即可接入虚拟网络"`。
     - Desktop / Tablet Hero 下方以冷静的 **未连接预检卡（Pre-flight Readiness Card）** 替代空的 `活跃节点` 表头，提供 2 个抬升动作：**「测试初始节点」** 与 **「编辑配置」**（Phone 可经 Idle Hero `⋯` Action Sheet 或 `连接详情 ›` 触发同款预检）。
     - **「测试初始节点」实时预检流**：点击后异步并发探测该配置所有 `peers`（每节点超时 `3000ms`，HarmonyOS/移动端严格使用 TCP/HTTP + UDP STUN 而非受限 ICMP），在预检卡内联展示逐节点可达结果胶囊（`✓ public.easytier.cn:11010 · 28 ms` `status-connected` / `✕ relay.example.com:11010 · 超时` `status-error`）与汇总状态（如 `"2/2 初始节点可达 · 准备就绪"`）；若全部不可达，高亮引导 **「编辑初始节点」** 以便用户在拨号前修正地址。
  2. **启动前预检（Pre-flight）**：验证目标配置存在且 `parseNetworkConfig` 语义有效（`${ENV}` 只读配置同样允许启动/断开）；校验是否存在未保存草稿（若存在，提示是否先保存再连接）。
  3. **平台权限与提权路径**：
     - **HarmonyOS / Android / iOS**：若 `!config.no_tun` 且尚未授权，状态机进入 `authorizing`（`MasterSwitch` 与所有关联控件同步锁定 `aria-busy="true"` + `disabled`，并显现静默「取消」）。首次使用前显示 1 句内联引导（`"即将请求系统创建虚拟网卡 (VPN)，请在系统弹窗中点击允许"`），随后拉起 OS VPN 授权框；遵循 §1.4 Pending-Promise 守卫，仅待 TUN fd 绑定并收到快照后进入 `connected`。
     - **Desktop（macOS / Windows / Linux）**：
       - 若当前为 `Service` 模式且系统服务在线：直接通过本地 RPC 下发启动，**零密码弹窗**。
       - 若当前为 `Normal` 模式且当前进程无 TUN 权限：不再每次启动强弹系统提权框（修复官方 GUI `#994`），而是弹出紧凑 NSH **权限引导 `Dialog`（`380–400pt`）**，提供双选项：**「安装为后台服务（推荐，后续免输密码）」**（主按钮）与 **「仅本次授权运行」**（次按钮）。
  4. **空闲态 → 连接中 → 运行态平滑过渡（Smooth Reveal，零突兀跳动）**：
     - 在 `authorizing` 与 `connecting` 阶段，Hero 保持 `配置就绪摘要` 占位（轻微降不透明度至 `0.72` + 内联连接进度提示 `"正在建立隧道与节点连接…"`），避免数据未到达前卡片高度剧烈抖动。
     - 当收到首帧有效 `RunningInstanceInfo` 快照进入 `connected` 后，Hero 通过 **`150ms ease-out`** 透明度/高度平滑过渡（NSH `SharedResize::Layout`；`reduceMotion()` 下为 `0ms` 即时切换）切换为实时信息与柔和草绿连接光晕，同时 Desktop/Tablet 下方的 **未连接预检卡** 平滑切换为实时 **`活跃节点` 清单**；`MasterSwitch` 转 **NSH 草绿 `primary` ON 态**（若 DHCP 未返回或节点未连通则状态点转琥珀 `connected.degraded`），同步解除 `aria-busy`。
  5. **异步断开流程（禁止 0ms 瞬断）**：拨关 Hero 右上 `MasterSwitch` → 立即进入 `disconnecting`（`MasterSwitch` 及所有同步控件置 `aria-busy="true"` + `disabled`，左侧状态文案 `"断开中…"`，持续至内核停机与 TUN 销毁确认，原型约 `450–500ms`）→ 撤销实况窗、更新托盘 → 稳定落回中性 OFF 态（`"未连接"` / `"已断开"`），并平滑切回 **配置就绪摘要** + **未连接预检卡**（不遗留冻结归零的死图表）。
  6. **跨配置切换**：
     - 桌面/Android 多实例模式：点击行仅切换右侧详情视图；点击行内静默 Play/Stop 图标（`e.stopPropagation()`）或拨动该网络 Hero 右上 `MasterSwitch`，独立启动网络 B 不影响 A。
     - HarmonyOS / iOS 单隧道槽位模式：
       - **当前无网络运行（空闲态）**：轻点 `我的网络` 任意单选行（`role="radio"`）立即切换选中配置与 Hero 预览，由 Hero 右上 `MasterSwitch` 发起连接；
       - **已有网络 A 运行中**：轻点未运行配置行 B → 若 A 无高影响服务，串行执行 `disconnecting(A) → connecting(B)` 并在 Hero 展示切换进度；若 A 运行着 Exit Node / 活跃 WireGuard 客户端 / 端口转发，先弹紧凑 `380–400pt` NSH 确认 `Dialog`（Desktop/Tablet，动词「切换隧道」）或 **Bottom Action `Sheet`**（Phone）。
- **三端差异**：
  - **Phone（无边框 20pt 触感 Hero + 大标题滚动折叠 + 极简 2 块首页）**：
    - 顶部为 `28pt Bold` 原生大标题 `网络`（滚动后平滑折叠为毛玻璃 `44pt` 栏）+ 右侧单一圆形 `34pt` `+` 按钮；
    - **无边框 `20pt` C 端 Hero 卡**：已连接时右上呈现柔和草绿径向光晕，顶行左网络名 + `● 已连接 · 04:28` | 右 **醒目 `52×30pt` 草绿 `MasterSwitch`**（`hitSlop 7pt` → `44pt` 热区）；中段为可点复制 `10.126.126.14/24` 胶囊 + 2 列清爽速率胶囊（`↓ 4.82 MB/s` / `↑ 1.36 MB/s`）；底部发丝线行 **`连接详情 · 6 节点 · 2 路由 ›`**（`NavStack` 推入完整吞吐折线图、NAT/STUN、加密与节点路由入口的 `NavPage`）+ 静默 `⋯` 按钮（打开原生 **Bottom Action `Sheet`**）；
    - Hero 下方**仅保留唯一无边框 `20pt` 列表 `我的网络`**（`56pt` 单选行 + 单状态点 + 单一尾部 `✓`，无整行绿底染色、无冗余 `运行概览`）；底部为毛玻璃半透明原生 `TabBar`（无椭圆底块）。
  - **Tablet / Foldable**：左栏干净配置列表 + `+ 新建`（单隧道行尾 `✓`，多隧道静默 Play/Stop 图标）；右栏柔和连接卡（右上 **`48×28pt` 草绿 `MasterSwitch`** + `编辑` + `⋯` 锚定 `Menu` + 精简图 + 折叠 `连接详情 ▾`）+ 紧凑 3 行 `活跃节点`。
  - **Desktop / 2-in-1**：全高 `232pt` Sidebar + 右侧无边框 `44pt` 拖拽栏；总览区仅 2 块通透内容（`16pt` 微边柔和连接卡：草绿光晕 + 右上 **`44×24pt` 草绿 `MasterSwitch`** + `编辑` + `⋯` `Menu` + IP 胶囊 + 内联速率/节点路由摘要 + 无边框波浪图 + 折叠 `连接详情 ▾`；以及卡片外 `SectionHead` 标题引领的 **`活跃节点`** 4–5 行清单）；支持 `Cmd/Ctrl+Enter` 一键启停与 OS 菜单栏托盘无窗操作。
- **边界与异常恢复**：
  - 用户在系统 VPN 弹窗点击「拒绝」→ 立即终止等待，清除 `operationMarker`，进入 `error` 并展示明确原因与「重新授权」按钮，`MasterSwitch` 与所有同步控件回滚释放，绝不卡死在 `connecting`。
  - 启动或断开中连续双击 `MasterSwitch` → 在 `authorizing`/`connecting`/`disconnecting` 期锁 `aria-busy="true"` + `disabled` 拒绝重入；在 `authorizing`/`connecting` 期点击开关旁的静默内联「取消」可明确中止握手。
  - HarmonyOS 模拟器无授权弹窗镜像 → 超过 15s 未收到 `onCreate` 回调则超时回落 `error`，并在详情提示查看模拟环境授权文档（不伪装成功）。
- **NSH 0.11.0 组件绑定**：`Switch`（Hero `MasterSwitch`）、`Button`（`busy` / `disabled`）、`Menu`（Desktop/Tablet `⋯`）、`RadioGroup` / `Radio`（单隧道选行）、`Dialog`、`Sheet`、`Progress`、`ToastManager`、`desktop::Tray`。

---

### Flow C — 配置编辑、双向 TOML 同步与热更新（Edit, Validation, Live TOML & Apply）

- **入口**：Desktop/Tablet Hero Card「编辑」按钮 / 右键菜单 / `Cmd/Ctrl+E`；Phone 经 Hero `⋯` Bottom Action `Sheet` 或 `我的网络` 左滑「编辑」经 `NavStack` 推入编辑页。
- **结构（按终端形态原生分化 — 彻底消除双侧栏与 Web 管理后台网格）**：
  - **Desktop / 2-in-1（`>= 900pt`，单侧栏通透工作区 + NSH 胶囊分段 `Tabs`，绝不再套第二条侧栏！）**：
    - **吸顶无边框 `44pt` Editor Header**（仅滚动时显现底部分隔线）：左侧 `‹ 返回` + 网络名称 + 简洁 `未保存` 琥珀状态点（有脏数据时显现）；右侧按需折叠的 **`TOML 预览`** 分屏切换按钮（默认收起）+ 抬升 `仅保存`（运行态）/ `取消` + 唯一 **NSH 草绿 `primary` `保存`**。
    - **居中 `max-width: 680pt` NSH 胶囊分段 `Tabs`（`30pt`，`nsh-gallery-ui/look/tabs.tsx`）**：`基础` · `路由` · `传输` · `转发与 ACL` · `TOML`（直接在单列工作区内优雅切换，**彻底杜绝主侧栏旁边再套第二个侧栏的 B2B 三栏割裂**！）。
    - **单列水平分组行（Horizontal Label–Control Grouped Rows）**：嵌套于微边柔和 `14–16pt` 圆角 `card` 容器内，行间以 `1px` 内缩发丝线分隔，左侧为 `标题 + 精炼 1 行副文`，右侧对齐内容自适应紧凑 `28pt` 原生 NSH 控件：
      - **输入框按内容定宽**（严禁 100% 拉伸填满整行）：端口 / MTU **`88pt`**、定制 NSH `Select` 弹出触发器 **`160–200pt`**（严禁原生浏览器丑陋 `<select>` 箭头）、CIDR **`180pt`**、虚拟 IP / 主机名 **`220pt`**、初始节点 URI / URL **`280pt`**；
      - **2–3 选互斥项统一用 NSH `SegmentedControl`**（`共享密钥 / 临时凭证`、`DHCP / 静态 IP`、`自动 P2P / 按需 / 仅 P2P / 禁用`）；
      - **列表集合（`初始节点` / `子网代理` / `端口转发` / `ACL 规则`）统一用紧凑 `32pt` 行高内嵌表格**（行内 `+ 添加` + 悬停/键盘可达删除）。
  - **Tablet / Foldable（`600..900pt`）**：同样遵循单轨导航 + 居中 NSH 胶囊 `Tabs` + 单列水平分组行（展开态避让折痕带）。
  - **Phone（`< 600pt`，纯原生移动无边框分组设置表单）**：
    - 顶部原生 `NavPage` 导航栏固定左 **`取消`**、中 **配置名称**、右 **`保存`** 导航栏按钮（不占底部空间）。
    - 主编辑页由无边框 `20pt` **Inset Grouped 分组列表** 构成：`网络身份`、`虚拟地址`、`初始节点`（披露行 `2 个节点 ›`）、以及 **`高级配置` 钻取列表**（`路由 ›`、`传输 ›`、`转发与 ACL ›`、`TOML 源码 ›`），每项通过 `NavStack` 推入单一职责二级 `NavPage`（隐藏底部毛玻璃 `TabBar`）。
- **交互步骤**：
  1. **进入编辑器与权限检测**：
     - 加载 `ConfigDraft` 副本并初始化 `dirty = false`。
     - 检查 `ConfigFilePermission`：若配置含 `${ENV}` 变量（`editable=false`）或由外部 `easytier-web` 集中管控，顶部固定展示 `status-info` 只读横幅（`"此配置受环境变量或远程控制台保护，当前为只读模式"` + **「另存为本地副本」** 按钮），编辑器内所有输入、`Checkbox` 与 `Switch` 锁定为只读禁用态（`disabled` + `aria-disabled="true"` + `opacity: 0.4`），但用户仍可在 Hero / Sidebar / 托盘正常启停该网络。
  2. **正向语义布尔控件与依赖联动（零双重否定；按端区分 `Checkbox` vs `Switch`）**：
     - **控件语义**：**Desktop / Tablet** 延迟保存表单中的所有布尔项采用 **NSH `Checkbox`**（整行可点，点击 `?` 帮助按钮 `e.stopPropagation()` 不触发勾选）；**Phone** 原生分组表单采用 Inset Grouped `Switch` 配合顶栏 `未保存` 标记与 `保存` 提交。
     - 彻底消除旧版官方 GUI `disable_encryption` / `disable_ipv6` / `Press to disable` 等反直觉文案，全部统一为**正向语义（勾选/开 = 启用，取消/关 = 禁用）**，直接映射至 EasyTier `v2.7.2` Core / TOML `[flags]` 字段（对 `disable_p2p` / `disable_kcp_input` 等底层仍为反向命名的字段由适配层自动取反），且**全端（含 Phone）强制同步从属字段禁用/折叠**：

| UI 正向选项（Desktop/Tablet `Checkbox` · Phone `Switch`） | 底层 EasyTier Core / TOML 字段 | 默认值 | 联动依赖与提示规则（全端一致） |
|---|---|---|---|
| `DHCP 自动分配 IPv4` | `dhcp` | `ON` | 开启时禁用「静态虚拟 IPv4 / 前缀长度」输入（`opacity: 0.4`）但保留原草稿值；关闭时强制校验 IPv4 与 `/1..32` |
| `流量加密` | `[flags].enable_encryption` + `encryption_algorithm` | `ON`（`aes-gcm`） | 开启时启用 `加密算法` `Select`/Picker（`aes-gcm` / `aes-256-gcm` / `chacha20` / `xor`）；**关闭时在 Desktop/Tablet/Phone 全端禁用并灰显算法行**，展示琥珀内联警告 `"已关闭端到端加密，流量将以明文传输"`（旧版 GUI 反向键 `disable_encryption` 仅作兼容导入映射） |
| `数据压缩` | `[flags].data_compress_algo` | `None` | 选择 `None` / `Zstd` / `Lzo`；开启压缩时提示可能小幅增加移动端 CPU 占用 |
| `IPv6 支持` | `[flags].enable_ipv6` | `ON` | 开启时启用 `dhcpv6`、静态 `ipv6`、`ipv6_public_addr_auto`；**关闭时全端禁用并灰显上述 IPv6 子字段**（旧版 GUI 反向键 `disable_ipv6` 仅作兼容导入映射） |
| `P2P 直连打洞` | `!disable_p2p` | `ON` | 开启时启用 `UDP 打洞`、`TCP 打洞`、`对称 NAT 打洞`、`UPnP`、`仅 P2P (p2p_only)`、`延迟优先 (latency_first)` 子选项；关闭时禁用/折叠并提示 `"所有流量将通过中继转发"` |
| `KCP / QUIC 代理加速` | `enable_kcp_proxy` / `enable_quic_proxy` | `OFF` | 开启后可选配置 `UDP FEC` 前向纠错及对应 `接受 KCP/QUIC 入站`（正向化 `!disable_kcp_input`） |
| `手动路由表覆盖` | `enable_manual_routes` | `OFF` | 开启时展示琥珀 `Callout`：`"手动路由表将覆盖自动下发的子网代理与 WireGuard 路由"`，并启用 CIDR 列表编辑器；关闭时禁用/收起 |
| `中继网络白名单` | `enable_relay_network_whitelist` | `OFF` | 开启后启用通配符芯片输入（默认 `*`）；关闭时禁用/收起 |
| `SOCKS5 本地代理` / `VPN 入口` / `ACL 策略` | `enable_socks5` / `vpn_portal_config.enabled` / `acl.enabled` | `OFF` | 关闭时全端禁用并收起各自监听端口、客户端/规则子字段；开启时立即展开可编辑 |
| `子网代理 (Subnet Proxy)` | `proxy_cidrs` | `[]` | 支持 `<真实 CIDR>` 与可选 `映射到 <目标 CIDR>`（`real->mapped`）双输入，修复旧版只能手写箭头的痛点 |
| `平台受限项` | `faketcp` / `ping` 代理 / `udp_broadcast_relay` | — | 在 HarmonyOS 上标记只读徽章 `HarmonyOS 不支持（沙盒 socket 限制）`；`UDP 广播中继` 标记 `仅 Windows` |

  3. **分终端帮助与选择交互（严禁触屏悬停与 `?` 图标堆砌）**：
     - **Phone（原生移动范式）**：**禁止**在每行表单右侧堆砌桌面式 `?` 图标。常规说明直接作为 **Inset Grouped 分组底部说明文案（Section Footer Caption，`12pt text-muted-foreground`）** 常显易读；仅对复杂协议/ACL 概念在分组 Footer 尾部提供轻量 `了解更多` 按钮，点击打开 **Bottom `Sheet`**；所有枚举选择（加密算法、压缩算法、协议类型）统一拉起 **Bottom `Sheet` Picker**，不使用桌面下拉弹出层。
     - **Tablet / Desktop**：彻底替换官方 GUI 在触屏失效的 hover `v-tooltip`（`#2115`），保留点击触发的 `?` NSH `Popover`（`max-width: 260pt`、`10px` 圆角、`10px 12px` 内边距、视口防裁切、`PopIn 150ms`，点击/键盘回车打开，点击外部或 `Esc` 关闭并归还焦点）。
  4. **双向 TOML 实时同步**：
     - 表单任意变更即时同步更新 `TOML 源码` 视图（使用 `nsh-base::Editor` 配合 `theme.json` 8 色 `syntax` 高亮）。
     - 用户在 `TOML 源码` 视图直接编辑时，停止输入 `300ms` 后执行增量语法与 Schema 校验；若无错则反向同步至表单字段；若存在语法错误，仅在源码页内联标注行号与错误原因，**阻止切回表单（或 Phone 返回主编辑页）覆盖用户未修完的代码**（提示「修复 TOML 错误后可返回」或「还原至上次有效状态」）。
  5. **保存与运行中热更新**：
     - **网络已停止**：Desktop 顶栏 `44pt` Editor Header 右侧 NSH 草绿 **`保存`** 或 `Cmd/Ctrl+S` 提交；Phone 点击顶栏右上角 **`保存`**，校验通过后写盘返回（仅在结果未立即可见时给出轻量 Toast）。
     - **网络正在运行**：Desktop Header 右侧可直接提供抬升 `仅保存` 与主按钮 `保存`（触发紧凑 **`380–400pt`** NSH 选择 `Dialog`；Phone 弹出 **Bottom Action `Sheet`**）：
       - **「保存并立即重连」**（NSH 草绿 `primary`）：写盘并触发串行软重启（在 HarmonyOS 上通过 500ms 稳态防抖更新 TUN 路由），即时生效。
       - **「仅保存（下次连接生效）」**（抬升 `default`）：写盘但不中断当前隧道，Hero Card 顶部出现轻量提示条 `"配置已修改，重连后生效"` + 快捷「立即重连」按钮。
- **三端差异**：
  - **Phone**：原生 `NavPage` 顶栏 `取消` / `保存` + Inset Grouped 渐进披露钻取子页（`NavStack` push/pop）+ Section Footer 帮助文案 + Bottom `Sheet` 选择器；返回手势触发未保存拦截。
  - **Tablet / Foldable**：单轨导览 + 居中 NSH 胶囊 `Tabs` + 单列水平分组行（展开态避让折痕带）。
  - **Desktop / 2-in-1**：单侧栏通透工作区（绝无第二侧栏！）+ `44pt` 无边框吸顶顶栏 + 居中 `max-width: 680pt` NSH 胶囊 `Tabs`（`基础` / `路由` / `传输` / `转发与 ACL` / `TOML`）+ 微边分组水平行（内容定宽输入、定制 NSH `Select` 弹出触发器、`SegmentedControl`、`16×16` 草绿 `Checkbox`、`32pt` 紧凑内嵌表）；点击顶栏 **`TOML 预览`** 按钮（或 `Cmd/Ctrl+Shift+T`）按需展开右侧可拖拽实时 TOML 分屏（`ResizablePanelGroup`），默认收起。
- **边界与异常恢复**：
  - 未保存修改时点击 `‹ 返回` / `取消` / 侧滑返回 / 切换网络 / `Esc` / 关闭窗口 → Desktop/Tablet 弹 **`380–400pt`** 自定义 NSH `Dialog`，Phone 弹 **Bottom Action `Sheet`**（`46pt` 分组行红色「放弃修改」/「保存并退出」+ 底部独立「继续编辑」）。
  - 表单校验失败 → 自动滚动至首个错误字段并聚焦（若错误位于其他纵向分段或 Phone 二级子页，则在该导航项右侧显示红色错误圆点与提示），显示红色内联错误信息（`text-destructive`）。
- **NSH 0.11.0 组件绑定**：`NavStack`、`NavPage`、`Sheet`、`SplitView`、`SegmentedControl`、`Checkbox`（Desktop/Tablet 延迟表单）、`Switch`（Phone 分组表单）、`Select`、`Input`、`NumberInput`、`Popover`（Desktop/Tablet）、`Editor`（`editor` feature）、`ResizablePanelGroup`、`Dialog`。

---

### Flow D — 跨设备分享与隐私安全导入（Share & Privacy-Safe Import）

- **入口**：Desktop/Tablet 统一收纳于 **Hero 顶栏 `⋯` 锚定 NSH `Menu`**（以及编辑器顶栏 / 右键菜单）「分享配置」；Phone 经 Hero `⋯` **Bottom Action `Sheet`** 进入；接收端通过 AppLinking、系统分享面板、碰一碰、扫码或剪贴板进入。
- **交互步骤**：
  1. **打开「分享配置」Sheet / Dialog**，顶部呈现 2 个核心隐私与防冲突开关：
     - **`剥离本机专有字段（主机名 / 静态 IP）`**：**默认开启**（继承 `etohos` 最佳实践），导出时自动清空 `hostname` 并切回 `dhcp = true`（或在提示中移除本机静态 `virtual_ipv4`），防止多设备导入后发生虚拟 IP 冲突。
     - **`包含网络密钥`**：默认开启并附显眼安全提示条 `"分享内容包含明文网络密钥，请仅发送给受信任设备"`；用户可关闭此开关仅导出网络名与初始节点，由接收端手动补填密钥。
  2. **4 种标准导出形态**（顶部 `SegmentedControl` / `Tabs` 切换）：
     - **二维码（QR）**：本地原生 `Canvas` / `Svg` 渲染高容错二维码，下方附「保存图片」按钮。
     - **`easytier://` 分享链接**：一键「复制链接」与「系统分享」。
     - **`.toml` 配置文件**：一键「导出 `.toml` 文件」（`FileDialog`）或「复制 TOML」。
     - **CLI 命令**：生成等价 `easytier-core` 命令行字符串（便于快速粘贴至 Linux 服务器 / Docker / OpenWrt 终端）。
  3. **HarmonyOS 专属原生能力钩子与隐私保险库入口**（能力钩子仅在 `platform_name() === "harmonyos"` 时展示）：
     - **系统分享与碰一碰 / 隔空抓取**：在「分享」面板直接调起 `systemShare`（带华为分享 / 碰一碰），并在活跃配置页注册 `harmonyShare.on('knockShare')` 与 `gesturesShare`（API 20+）。
     - **跨端接续（`onContinue`）**：运行中网络支持鸿蒙流转接续，发送方打包分享 URI 并在接收端接管前安全停止本机实例。
     - **防窥与隐私保险库（Privacy Vault）**：开关收敛于 **`设置 → 安全与隐私`** 与全局 **`Cmd/Ctrl+K` `Command` 面板**（**从 Desktop `TitleBar` 与 Phone 顶栏彻底移除常驻眼睛图标按钮**，减少主界面 chrome 噪音；仅当隐私保险库开启时，在顶栏显示极简琥珀提示胶囊以便状态可见与一键关闭）。开启后一键遮罩全部页面的密钥、公网 IP 与节点地址，在 HarmonyOS 上同步监听 `dlpAntiPeep` 防窥状态自动遮罩敏感输入框。
- **三端差异**：
  - **Phone**：以原生 **Bottom `Sheet`**（顶部 `16px` 圆角、`36×4px` grabber、`var(--scrim)`、底部安全区、`280–320ms` 上滑，绝不使用桌面居中模态框）呈现：顶部 2 个 Inset Grouped 隐私开关行，中部居中二维码与一键系统分享/碰一碰主操作，底部轻量横向切换复制链接 / TOML / CLI。
  - **Tablet / Desktop**：紧凑 NSH 居中 `Dialog`（**`480–520pt`** 宽、`12px` 圆角、严格 3 段 Header/Body/Footer），左二维码、右隐私选项与多格式复制/导出按钮。
- **边界与异常恢复**：
  - 配置体积过大超出 QR 容错上限（如含大量 ACL 规则）→ 二维码区自动降级提示 `"配置内容超过二维码容量，建议使用 .toml 文件或分享链接导出"`，不渲染无法扫描的极密二维码。
  - 接收端扫描导入已存在的同名配置 → 自动生成新 `instance_id` 并重命名为 `<原名> (导入)`，**绝不静默覆盖用户现有配置**。
- **NSH 0.11.0 组件绑定**：`Sheet` / `Dialog`、`Tabs`、`Switch`、`Canvas`/`Svg`、`Clipboard`、`FileDialog`、`nsh-extra::share`。

---

### Flow E — 节点、子网路由与故障排障（Peers, Routes & Troubleshooting）

- **入口**：主导航 `节点与路由 (Peers & Routes)` 与 `诊断与日志 (Diagnostics & Logs)`、Desktop/Tablet Hero 核心指标带的可点击 `在线节点` / `子网路由` 与下方 `活跃节点` 速览卡「查看全部 →」、Phone Hero 底部 `连接详情 · 6 节点 · 2 路由 ›` / 底部 `TabBar`，以及异常横幅一键跳转。
- **交互步骤**：
  1. **节点视图（Peers）**：
     - 顶部提供搜索框（按主机名、虚拟 IP、Peer ID 实时过滤，利用 NSH 0.11.0 `fold.rs` 大小写无关搜索）与快捷过滤胶囊：**`全部`** · **`P2P 直连`** · **`中继 Relay`** · **`公共服务器`** · **`高丢包 (>1%)`**。
     - **修复旧版缺陷**：**同时展示 P2P 与 Relay 节点的延迟（`ms`）、丢包率（`%`）与跳数（`Relay(2)`）**（解决 `EasyTier-ArkTS` 隐藏中继延迟的局限）。
     - 点击任意节点打开 **Peer Detail Inspector**：展示虚拟 IPv4/IPv6（一键复制）、NAT 类型、Core 版本、每条底层连接明细（`local_addr ↔ remote_addr` / `resolved_remote_addr`、传输协议、客户端/服务端方向、收发包数、FEC 统计、延迟优先备选下一跳 `next_hop_peer_id_latency_first`），并提供 **「筛选该节点日志」** 快捷跳转。
  2. **子网路由视图（Subnet Routes）**：
     - 集中展示本机通告与对端下发的所有 `proxy_cidrs`，清晰呈现 `真实网段 → 映射网段`（若有 remapping）、归属节点、Exit Node 优先级标记，以及 **OS TUN 路由生效状态胶囊**：
       - `已生效 (Active)`（`status-connected`）：已写入系统路由表 / `VpnConfig.routes`。
       - `已跳过 (Skipped)`（`status-warn`）：与本机局域网冲突或无效 CIDR。
       - `手动覆盖 (Overridden)`（`status-info`）：用户开启了 `enable_manual_routes`。
     - 点击任意路由行可一键跳至编辑器对应配置区调整代理或手动路由。
  3. **故障排障闭环**：
     - 当 Hero Card 出现 `error` / `stale` / `degraded` 横幅时，点击「查看日志」直接跳转 `诊断与日志 → 运行日志` 并**自动预填当前 `instanceId` 与 `ERROR/WARN` 级别过滤**。
     - `诊断与日志` 包含 3 个子页：
       - **事件流（Events）**：将 EasyTier 23 种 `EventType` 翻译为人类可读中文/英文时间线（按严重度着色），点击条目才展开原始 JSON（解决官方 GUI `HumanEvent.vue` 满屏 `<pre>` JSON 问题）。
       - **运行日志（Live Logs）**：统一汇流 **Rust Core + VPN Extension + App UI** 日志，支持虚拟滚动 `List`、关键字搜索、级别胶囊（`ERROR`/`WARN`/`INFO`/`DEBUG`/`TRACE`，补齐官方 GUI 缺失的 `ERROR` 级别）、暂停/自动滚底、切换历史归档文件、以及 **「导出脱敏诊断包」**（导出前强制正则脱敏 `network_secret`、`wireguard_private_key`、`credential_secret`）。
       - **网络工具（Network Tools）**：集成 Magic DNS 解析测试、HTTP/TCP 连通性探测（在 HarmonyOS 上明确提示因沙盒限制不支持原生 ICMP Ping，自动改用 TCP/HTTP 探测）、STUN/NAT 检测与生效 TOML 只读查看器。
- **三端差异**：
  - **Phone（原生移动列表 + `NavStack` 钻取）**：
    - `节点与路由` 顶部使用原生 **3 段分段控件**（`节点` / `路由` / `入口`），`连接器与 ACL` 收纳为 `路由` 底部的 Inset Grouped 披露行（推入二级 `NavPage`），避免挤压或换行 4-Tab 条；
    - 节点采用简洁 **2 行 Inset Grouped 列表行**（左：状态点 + 主机名 + `10.126.126.2 · WG · P2P`；右：`11.4 ms` `tabular-nums` + `›`），**禁止**多徽章堆叠卡片；轻点行经 `NavStack` 推入全屏 **`NavPage` 节点详情**（`‹ 节点` 返回栏）或打开 Bottom `Sheet`；
    - `诊断与日志` 与 `设置` 均采用纯原生 **Inset Grouped 设置列表**（左标签、右当前值 + `›` 或原生 `Switch`），点击 `日志级别` / `主题` / `语言` 弹出 **Bottom `Sheet` Picker**，点击 `应用分流` 推入二级 `NavPage`。
  - **Tablet / Foldable**：Peers 采用 2 列卡片网格或精简表（展开态避让折痕）；点击节点从右侧滑出 `360pt` Inspector `Sheet`。
  - **Desktop / 2-in-1（平铺原生数据工作区，严禁卡片套卡片）**：
    - `节点与路由` 与 `诊断与日志` 均采用 **单条一体化 `36pt` 扁平过滤工具栏**（底 `1px surface-line` 发丝线，集成子视图 `SegmentedControl` + 搜索框 + `24pt` 过滤胶囊 + 导出/刷新操作）紧贴 **平铺通栏 `DataTable` / `LogViewer` 窗格**，消除卡片内再套外边距的 Web 仪表盘感；
    - Peers `DataTable` 采用 `32pt` 紧凑行高、支持列排序与列宽拖拽，**默认精简展示 6 列**（`主机名` · `虚拟 IP` · `路径` · `协议` · `延迟` · `下行`），将 `丢包率 / NAT 类型 / Core 版本` 与底层连接明细收敛至右侧 `380pt` 常驻/可收起 Inspector 面板；支持 `Up/Down` 方向键快速切换审阅节点。
- **边界与异常恢复**：
  - 网络未运行时访问 `节点与路由` → 显示结构化空态与当前选中网络的「立即连接」按钮，而非空白表格。
  - 日志高频突发（>1000 行/秒）→ 前端按 `250ms` 批量合帧写入环形缓冲（内存上限 4096 行），保证 60fps 滚动不掉帧。
- **NSH 0.11.0 组件绑定**：`DataTable`、`List`、`Tabs`、`Input`、`Sheet`、`SplitView`、`Editor`（只读查看生效 TOML）、`FileDialog`。

---

### Flow F — WireGuard VPN Portal 客户端分发（VPN Portal Provisioning）

- **入口**：`节点与路由 → VPN 入口 (WireGuard)` 子标签，或运行态 Hero 顶栏 `⋯` 锚定 `Menu`（Desktop/Tablet）/ Bottom Action `Sheet`（Phone）中的「VPN 入口」。
- **交互步骤**：
  1. **未启用态**：展示清晰功能说明（`"允许标准 WireGuard 客户端直接接入当前 EasyTier 虚拟网络"`）与主按钮「启用 VPN 入口」。点击后自动生成 X25519 `wireguard_private_key`，填充默认监听地址 `0.0.0.0:22022` 与客户端子网，并保存/提示应用。
  2. **客户端管理列表**：
     - 顶部展示配额指示（如 `3 / 64 客户端`）与入口端点选择器（自动探测公网 IPv4 / 公网 IPv6，或手动填写 DDNS 域名:端口覆盖）。
     - 每条客户端展示名称、分配的虚拟 IP（`font-mono`）、ACL 分组标签、实时连接态胶囊（`Online` / `Connecting` / `Offline` / `Error`）以及**实时对端 `endpoint` 与 `tunnel_ip`**（补齐官方 `VpnPortalDialog.vue` 未渲染这些 proto 字段的缺口）。
  3. **添加客户端**：点击 `+ 添加客户端` 弹出紧凑 **`380–400pt`** NSH `Dialog`（Desktop/Tablet）或 Bottom `Sheet`（Phone），系统**自动计算并预填当前子网中下一个未占用的 IPv4**，用户仅需输入设备名称（如 `iPad-Work`）与可选 ACL 分组即可一键创建；达到 64 上限时禁用添加按钮并提示配额已满。
  4. **分发与删除**：
     - 点击任意客户端的「配置 / 二维码」展开分发视图：原生 SVG 二维码（供手机端 WireGuard App 直接扫码）+「复制 `.conf`」+「下载 `.conf`」+ 可折叠原始 `.conf` 预览。
     - 删除客户端弹出紧凑 **`380–400pt`** 自定义 NSH 确认 `Dialog`（Desktop/Tablet）或 Bottom Action `Sheet`（Phone），防误删已分发设备，删除后即时刷新。
- **三端差异**：
  - **Phone**：WireGuard 客户端采用 Inset Grouped 列表行（`52–56pt`，左名称/虚拟 IP，右状态点 + `›`），轻点弹出 **Bottom `Sheet`** 居中展示 SVG 二维码、复制/导出 `.conf`；`+ 添加客户端` 亦以 Bottom `Sheet` 完成，删除经 Bottom Action `Sheet` 二次确认。
  - **Tablet / Desktop**：左客户端列表 + 右常驻/滑出配置预览与大尺寸 SVG 二维码（`360–380pt` Inspector）。
- **边界与异常恢复**：
  - 公网 IP 尚未探测到或节点处于对称 NAT 无法直连 → 在端点选择器旁展示琥珀提示 `"未检测到可达公网地址，请手动填写域名/端口或配置端口映射"`。
- **NSH 0.11.0 组件绑定**：`Dialog`、`Sheet`、`Select`、`Input`、`Canvas`/`Svg`、`Clipboard`、`FileDialog`。

---

### Flow G — 独立原生桌面偏好设置窗口、运行模式切换、OS 菜单栏托盘与关闭行为（Dedicated NSH Preferences Window, Desktop Modes & OS Tray）

- **入口**：Desktop 全高 Sidebar 底部 **`设置 (⌘,)`**、`Cmd/Ctrl+,` 快捷键、系统菜单栏托盘「设置…」。
- **Desktop / 2-in-1 独立原生偏好设置子窗口（对齐 `nsh-music` `settings_window` — 彻底杜绝双侧栏嵌套！）**：
  - 点击 Sidebar 底部 `设置` 或按 `Cmd/Ctrl+,` 时，在 **独立 macOS 偏好设置子窗口（`id="settings"`, `parent="main"`, `760×560pt`，自带独立红绿灯控制，关闭按钮或 `Esc` 关闭并精确归还焦点至主窗口）** 中打开，绝不在主窗口侧栏旁边再嵌套第二条侧栏！
  - 子窗口内部为经典单层 2-Pane 偏好布局：左侧 **`192pt` 静默分类侧栏**（`通用` · `引擎与服务` · `隐私与备份` · `关于`，表面底色选中态，无左侧彩条）+ 右侧居中单列分组水平行（外置 `SectionHead` 标题 + 微边柔和 `card` + `1px` 内缩分隔线，右对齐紧凑 `28pt` 原生控件：`SegmentedControl`、定制 NSH `160–190pt` `Select` 触发器、草绿 `28×16pt` `Switch`、`28pt` 按钮）。
  - **即时生效无噪声原则（对齐 NSH `design-guides.md`）**：可逆偏好切换（`主题`、`语言`、`密度`、`隐私保险库`、`关闭行为`、`开机自启`、`实况窗`）点击立即落盘并由控件自身状态提供反馈，**严禁每次切换开关都弹出「设置已保存」Toast 刷屏**；仅当后台保存失败时回滚并在行旁或 Toast 中报告错误。
- **交互步骤**：
  1. **三种桌面引擎模式切换**（位于 `引擎与服务` 分类的首组 `SegmentedControl`：`常规 / 服务 / 远程`）：
     - **`Normal（内嵌核心）`**：应用自带 EasyTier Core 进程内运行，适合临时使用；可开关本地 RPC 监听端口（默认 `15999`）。
     - **`Service（系统后台服务 · 桌面推荐）`**：注册操作系统守护服务（macOS LaunchDaemon / Windows Service / Linux systemd），开机自启、关闭 GUI 不中断网络、日常启动免提权密码。
     - **`Remote（远程管理 RPC）`**：连接远端主机 `tcp://<host>:<port>` 管理的 `easytier-core`。
  2. **模式切换与服务运维闭环**：
     - 切换前检测当前是否有运行中实例或未保存草稿；若从 `Normal` 切至 `Service` 且尚未安装服务，在设置卡片内直接提供 **「一键安装并启动服务」** 向导（展示配置目录、日志目录、RPC 端口与可选 Config Server URL）。
     - 自动比对 `installed_core_version` 与当前内置 Core 版本；若落后则展示明确升级条 `"系统服务版本过旧（v2.6.x → v2.7.2），点击平滑升级"`。
     - 提供独立的「重启服务」「停止服务」「卸载服务（需二次确认 `Dialog`）」。
  3. **配置服务器（`easytier-web`）管理**：
     - 统一入口绑定 `config_server_url`，实时展示连接状态（`已连接` / `连接中` / `已断开`）；在 `Service` 模式下修改后弹窗确认是否立即重启服务生效。
  4. **关闭窗口行为与 Dock / 托盘协同**：
     - 在「设置 → 窗口与托盘」提供清晰 3 选 1 偏好（修复官方 GUI 强制关窗藏托盘且无法修改的痛点）：
       1. `最小化到系统托盘（推荐，默认）`
       2. `仅在有网络运行时最小化，空闲时直接退出`
       3. `关闭窗口时直接退出应用`
     - macOS 额外提供独立开关 **`最小化到托盘时隐藏 Dock 图标`**（默认关闭，用户按需开启，避免用户找不到窗口）。
     - HarmonyOS 2-in-1 / 浮窗平板通过 `nsh-platform-harmonyos 0.11.0` 的 `HmsTrayProvider`（`@hms.pcService.statusBarManager`）挂载状态栏托盘，`windowWillClose` 遵守相同关闭偏好。
  5. **OS 菜单栏系统托盘实时交互（仅存于操作系统菜单栏，绝不在主窗口顶栏绘制假 `[托盘]` 按钮！）**：
     - 左键点击托盘图标（macOS/Windows/HarmonyOS 2-in-1）：唤起或聚焦主窗口（或展开宽 `268pt`、`10px` 圆角、`p-1` 内框、`28pt` 紧凑行高、`26×15pt` 开关的快捷面板）。
     - 右键/菜单内容：
       - 状态摘要顶行（只读，显示在线状态与总速率）
       - 活跃/常用网络列表（最多展示 6 个，点击即可一键连接/断开或复制虚拟 IP）
       - `打开主窗口` / `新建网络…` / `设置…`
       - `退出 EasyTier`（若为 `Service` 模式，菜单项附副文案 `"后台服务将继续运行"`；若为 `Normal` 模式且有活跃网络，执行优雅停机并销毁 TUN 后再退出）。
- **边界与异常恢复**：
  - `Service` / `Remote` RPC 连接中断 → 主工作区顶部呈现可重试重连横幅（`"无法连接到后台服务 (127.0.0.1:15999)"` +「重试连接」「启动服务」「切回内嵌模式」），而非空白死页。
- **NSH 0.11.0 组件绑定**：`desktop::Tray`、`desktop::LoginItem`、`desktop::Window`、`desktop::Application`（`quitMode`）、`RadioGroup`、`Switch`、`Dialog`。

### Flow H — 各子视图零数据空态与筛选无匹配恢复流（Sub-View Empty States & Zero-Match Recovery）

> **全端空态铁律**：
> 1. **严禁渲染孤立的空表头（No Orphaned Empty Table Headers）**：当节点、路由、日志或规则列表数据为 `0` 条时，用干净的居中空态容器（`48pt` 柔和 `primary-tint` / `muted` 徽章 + 标题 + 1 句说明 + 1 个高确定性主 CTA + 0–1 个次 CTA）替代整个表格区域，绝不留下一条孤零零的列标题横杆。
> 2. **筛选/搜索无匹配保留过滤栏**：当原列表有数据但因搜索词或过滤胶囊导致 `0` 条匹配时，**保持顶部搜索框与已激活筛选胶囊可见**，仅在结果区展示无匹配提示与一键 **「清除筛选条件」**，让用户清晰知晓原因并 1 击恢复。
> 3. **Phone `NavStack` 子流程闭环**：在 Phone 上从任意空态子视图点击跳转配置编辑（如 `编辑初始节点`、`前往配置子网代理`、`配置 ACL 规则`）时，直接通过 `NavStack` 推入对应单一职责编辑子页（`PhoneEditorPage::{Peers, Routing, ForwardsAcl}`，自动隐藏底部 `TabBar`）；用户点击顶栏 `保存` 或 `< 返回` 后精确弹回原空态子视图并即时刷新数据。

| 子视图与零数据场景 | 呈现内容与上下文保留 | 行动按钮（CTA）与点击目标 | Phone `NavStack` / 弹层行为 |
|---|---|---|---|
| **Peers — 无任何配置（`0` profiles）** | 居中空态 `"尚未配置 EasyTier 网络"` + 1 句说明 | **`新建或导入网络`**（NSH 草绿 `primary`）→ 打开「新建 / 导入」弹窗（`QuickCreate`） | 唤起原生 Bottom `Sheet` |
| **Peers — 选中网络未连接（`disconnected`）** | 隐藏空 `DataTable` 表头；展示网络名与 `"当前网络未连接"` | **`连接 <网络名>`**（NSH 草绿 `primary`）→ 直接触发 Flow B `connect_network(selected_id)`（连接中就地展示过渡态，连通后无缝切换为实时节点表） | 留在当前 Tab 实时过渡至节点列表 |
| **Peers — 已连接但 `0` 远端对端（单机首节点）** | 顶部保留**本机身份精简条**（`本机: <hostname> · <virtual_ipv4>`），下方展示 `"暂无其他在线节点"` | **`分享配置 / 二维码`**（NSH 草绿 `primary`）→ 打开 Flow D 分享弹层；次按钮 **`编辑初始节点`**（抬升）→ Desktop/Tablet 打开编辑器 `基础` 胶囊 Tab 节点区 | 分享唤起 Bottom `Sheet`；`编辑初始节点` 经 `NavStack` 推入 `PhoneEditorPage::Peers`（隐藏 `TabBar`） |
| **Peers — 搜索/筛选 `0` 匹配** | 保留顶部搜索框与筛选胶囊；隐藏空表头，显示 `"未找到匹配的对等节点"` | **`清除筛选条件`**（抬升）→ 清空 `peer_search` 并重置 `peer_filter = All`，立刻恢复全部在线节点 | 同左（原地恢复，不弹新页） |
| **Subnet Routes — `0` 条路由** | 隐藏空表头；显示 `"未配置或未收到子网代理路由"` + 1 句 CIDR 映射说明 | **`前往配置子网代理`**（NSH 草绿 `primary`）→ Desktop/Tablet 直接打开编辑器 **`路由`** 胶囊 Tab | 经 `NavStack` 推入 `PhoneEditorPage::Routing`（隐藏 `TabBar`） |
| **WireGuard VPN Portal — 未启用** | 居中卡片说明标准 WireGuard 客户端免安装 EasyTier 即可接入虚拟网 | **`在配置中启用 VPN 入口`**（NSH 草绿 `primary`）→ 自动生成 X25519 私钥并启用 `0.0.0.0:22022`，若网络运行中提示应用重连，随后直接展示已启用管理页 | 同左（运行中弹出 Bottom Action `Sheet` 确认是否立即重连） |
| **WireGuard VPN Portal — 已启用、`0` 客户端** | 保留顶部监听端点选择器与 `0 / 64 客户端` 配额徽章；主区显示 `"尚未添加 WireGuard 客户端"` | **`+ 添加首个客户端`**（NSH 草绿 `primary`）→ 打开 `AddWgClient` 弹窗并自动预填首个未占用虚拟 IPv4 | 唤起原生 Bottom `Sheet` |
| **Connectors & ACL — `0` 条 ACL 规则** | 保留实际连接器状态；ACL 区块显示 `"未启用访问控制策略（默认放行）"` | **`配置 ACL 规则`**（抬升）→ Desktop/Tablet 打开编辑器 **`转发与 ACL`** 胶囊 Tab | 经 `NavStack` 推入 `PhoneEditorPage::ForwardsAcl`（隐藏 `TabBar`） |
| **Diagnostics — Events `0` 条事件** | 居中空态 `"暂无运行事件"` + 说明连接后记录隧道、DHCP 与路由变更 | 未连接时提供 **`连接当前网络`**（`primary`）；已连接/待排障提供 **`运行连通性测试`**（抬升，切换至 `网络工具` 子页） | 原地切至 `网络工具` 分段 |
| **Diagnostics — Live Logs 内存 `0` 条日志** | 保留工具栏；主日志区显示 `"暂无运行日志"` | **`运行连通性测试`**（抬升）→ 切换至 `网络工具` 子页 | 原地切至 `网络工具` 分段 |
| **Diagnostics — Live Logs 筛选/搜索 `0` 匹配** | 保留搜索框、级别胶囊与来源过滤条；主日志区显示 `"没有符合当前筛选条件的日志记录"` | **`清除筛选条件`**（抬升）→ 清空 `log_search`，恢复全部活跃日志级别，清除 `log_source` 与 `log_instance_filter` | 原地重置并立刻展示日志流 |

---

## 4. 输入、导航、无障碍与动效规范

### 4.1 Desktop & Tablet 外接键盘快捷键矩阵（`nsh::keymap`）

> 在 `nsh-core` 中统一使用跨平台修饰键 `"mod"`（macOS 映射 `Cmd`，Windows / Linux / HarmonyOS 2-in-1 映射 `Ctrl`）。当焦点位于 `Input`、`Editor` 或 `ShortcutInput` 录制态时，自动挂起全局单键快捷键，保留系统编辑键与 `Esc` / `mod+s`。

| 快捷键（NSH `keymap`） | 显示标签（macOS / Win·Linux·OHOS） | 作用域 | 触发动作 |
|---|---|---|---|
| `"mod+k"` | `⌘K` / `Ctrl+K` | 全局 | 打开 / 关闭 `520pt` NSH `Command` 命令面板（快速搜索网络、切换连接、跳转节点/日志/设置、切换隐私保险库；支持 `↑↓/↵/Esc`） |
| `"mod+1"` .. `"mod+4"` | `⌘1`–`⌘4` / `Ctrl+1`–`4` | 全局 | 切换 4 大主导航（`1` 网络 · `2` 节点与路由 · `3` 诊断与日志 · `4` 设置） |
| `"mod+n"` | `⌘N` / `Ctrl+N` | 全局 | 打开「新建 / 导入网络」弹窗 |
| `"mod+i"` | `⌘I` / `Ctrl+I` | 全局 | 直接打开「导入配置（剪贴板 / TOML 文件）」 |
| `"mod+enter"` | `⌘↵` / `Ctrl+Enter` | 网络页 / 详情页 | 连接或断开当前选中的网络 |
| `"mod+e"` | `⌘E` / `Ctrl+E` | 网络页 | 打开当前选中网络的「配置编辑器」 |
| `"mod+s"` | `⌘S` / `Ctrl+S` | 配置编辑器 | 保存配置（若运行中则触发保存/热重连选项） |
| `"mod+shift+t"` | `⌘⇧T` / `Ctrl+Shift+T` | 配置编辑器（桌面） | 切换左侧表单 / 右侧实时 TOML 分屏预览 |
| `"mod+f"` | `⌘F` / `Ctrl+F` | 节点页 / 日志页 | 聚焦当前页面搜索输入框 |
| `"mod+shift+c"` | `⌘⇧C` / `Ctrl+Shift+C` | 网络页 / 节点页 | 复制当前活跃网络的虚拟 IPv4（带 Toast 反馈） |
| `"mod+\\"` | `⌘\` / `Ctrl+\` | 桌面 / 平板 | 折叠或展开左侧 Sidebar / NavRail |
| `"mod+,"` | `⌘,` / `Ctrl+,` | 全局 | 跳转至「设置」页面 |
| `"escape"` | `Esc` | 浮层 / 编辑器 / 面板 | 关闭当前最顶层 `Popover` / `Dialog` / `Sheet` / `Command` / 右侧 Inspector（编辑态有脏数据时弹放弃确认） |
| `"arrowup"` / `"arrowdown"` / `"enter"` | `↑` `↓` `↵` | 列表 / `DataTable` / `Command` | 行间移动焦点与打开详情 / 执行命令 |

### 4.2 触控、指针、视觉高度 vs `hitSlop` 与移动端原生交互规范

1. **视觉高度与不可见触控热区（Visual Height vs. `Button::hitSlop`）**（严格对齐 `nsh` `design-guides.md`、`nsh-gallery-ui/look/button.ts` 与 `01-design-system-and-nsh-spec.md`）：
   - **核心原则**：**按钮视觉尺寸必须克制精致，绝不允许为了满足触控热区而把按钮外框强行拉高至 44–52pt 造成视觉臃肿**。触屏设备通过 `nsh-base::Button` 的 `hitSlop`（`extra = max(0, (44 - visualHeight) / 2)`，Android `48dp`）向外扩展不可见点击热区，实现「视觉克制 + 触控精准」的统一：

| 控件层级 | Desktop / 2-in-1（`pointer-fine`）视觉尺寸 | Phone / Tablet（`pointer-coarse`）视觉尺寸 | Phone / Tablet `hitSlop` 触控热区 | NSH 规范要点（对齐 `01-*` §2.6.1） |
|---|---|---|---|---|
| **`Button xs`** | 高 `22pt` · `px 7pt` · `11.5pt` 字 · `12pt` 图标 · `r 5pt` | 高 `28pt` · `px 9pt` · `12pt` 字 · `r 5pt` | `hitSlop 8pt` → `44pt` | 超紧凑角标/内联操作 |
| **`Button sm`** | 高 **`24pt`** · `px 8pt` · `12pt` 字 · `12–13pt` 图标 · `r 6pt` | 高 **`32pt`** · `px 10pt` · `13pt` 字 · `14pt` 图标 · `r 6pt` | `hitSlop 6pt` → `44pt` | 表格行内、工具栏次级操作 |
| **`Button md`（默认）** | 高 **`28pt`** · `px 11–12pt` · `13pt` 字 · `14pt` 图标 · `r 6pt` | 高 **`36pt`** · `px 14pt` · `14pt` 字 · `15pt` 图标 · `r 7pt` | `hitSlop 4pt` → `44pt` | 全应用最常用标准按钮（`default`/`secondary`/`outline`/`ghost`）；字重统一 `500` |
| **`Button lg`（表单提交/空态）** | 高 **`32–34pt`** · `px 14–16pt` · `13.5–14pt` 字 · `r 6–7pt` | 高 **`40pt`** · `px 16pt` · `15pt` 字 · `16pt` 图标 · `r 8pt` | `hitSlop 2pt` → `44pt` | 每个决策区**最多 1 颗 `primary`**（Hero 启停由顶栏右上 `MasterSwitch` 承载）；严禁 `48pt` 臃肿色块，严禁把 `+ 新建`/`复制` 等普通操作染成 `primary` |
| **`Hero Master Switch`（主连接开关）** | 轨道 **`44×24pt`**（`knob 20pt`, `border 1pt`, `inset 1pt`, `travel 20pt`）· **NSH 草绿 `primary` ON 轨 + 白色 `knobOn`** | Tablet **`48×28pt`** / Phone **`52×30pt`**（`knob 24–26pt`）· **NSH 草绿 `primary` ON 轨 + 白色 `knobOn`** | 纵向 `hitSlop 7–8pt` → `44pt` | 锚定三端 Hero 顶栏右上角（0.2s 首眼焦点），已连接伴随柔和 `primary-tint` 光晕；过渡态锁 `aria-busy="true"` + 脉冲/微旋，严禁 0ms 瞬切 |
| **`IconButton`** | 视觉 **`28×28pt`**（工具栏 `24×24pt`）· 图标 `14–15pt` · `r 6pt` | 视觉 **`32–34pt`** 方形 · 图标 `16–18pt` | `hitSlop 5–6pt` → `>= 44×44pt` | `ghost` 为默认态；必须提供 `accessibilityLabel`；按下微缩 `0.92` |
| **`Segmented / Sub-Tabs`** | 槽高 **`28–30pt`**（项 **`24–26pt`** · `12pt` 字 · `r 6pt`） | 槽高 **`34pt`**（项 **`30pt`** · `r 6–7pt`，禁止 `44pt` 巨型 Tab） | 垂直 `hitSlop 7pt` → `44pt` | 同心圆角统一轮廓，选中项凭填充色表达，**禁止底部/左侧加粗彩条** |
| **`Switch` / `Checkbox`（常规）** | `Switch` **`28×16pt`**（`knob 12 / travel 12`；Tray **`26×15pt`** `knob 11 / travel 11`）；`Checkbox` **`16×16pt`**（`r 5pt`） | `Switch` **`38×22pt`**（`knob 18 / travel 16`；行内 **`34×20pt`** `knob 16 / travel 14`）；Tablet `Checkbox` **`20×20pt`**（`r 6pt`） | **仅独立开关加 `hitSlop` 至 `44pt`**；位于 `>= 44pt` 整行可点设置/表单行内的 `Switch`/`Checkbox` **严禁加 `hitSlop`**（防邻行窃取点击） | 严格遵循 `switch-geometry.ts` 7 态：凹陷轨道 + 滑块描边/微阴影、hover 提亮、**active 沿滑向微拉伸（`origin-left`/`origin-right` `scaleX(1.16–1.18)`，无障碍降级禁缩放）**、柔和 focus 光环、disabled `opacity: 0.4`、busy `[aria-busy="true"]` 锁定待定态 |
| **`FilterChip`** | 高 **`24pt`** · `px 8pt` · `11.5–12pt` 字 · `r 6pt` | 高 **`28–30pt`** · `px 10pt` · `13pt` 字 | `hitSlop 7–8pt` → `>= 44pt` | `FilterChip` 严禁拉高至 `40pt` |
| **列表行 / `DataTable`** | `DataTable` 行高 `32pt`；Sidebar 行 **`30pt`**（`13pt` 字）；右区拖拽栏 `44pt`（无边框，滚动显发丝线） | Inset Grouped 行 **`52–56pt`**；Large Title `28pt` 折叠至 `44pt` 毛玻璃栏；毛玻璃底栏 `50pt` | 整行可点 | Phone 推入二级 `NavPage` 时**隐藏底部毛玻璃 `TabBar`**；叠加安全区与键盘高度 |

   - **ARIA、键盘与事件冒泡硬规范**：
     - 每个 `Switch` 必须具备 `role="switch"`、`aria-checked`、`aria-disabled`（禁用态）、`aria-busy`（异步过渡态）与 `aria-label`/`aria-labelledby`；每个 `Checkbox` 必须具备 `role="checkbox"` + `aria-checked`；每个单隧道单选网络行必须具备 `role="radio"` + `aria-checked`。
     - 键盘聚焦至 `Switch` / `Checkbox` / `Radio` 行时按 `Space` 或 `Enter` 立即切换状态且阻止页面滚动。
     - **事件冒泡隔离**：位于可点击行内的任意行内 Play/Stop 按钮、托盘 `Switch`、或 `?` 帮助按钮必须显式调用 `e.stopPropagation()`，绝不误触行切换或误翻开关；带标签的设置行与表单复选行支持**整行点击**触发切换。
   - **指针光标规范**：Desktop 按钮、标签、开关与菜单项统一使用系统默认箭头光标（`cursor-default`），仅外部 URL `Link` 使用 `cursor-pointer`。
   - **折叠屏与挖孔安全区**：根壳统一读取 `safe_area()` 与 `reserved_regions()`（含挖孔 `Occlusion` 与铰链折痕 `Division`），展开态分栏边界自动避让折痕带，且首帧前捕获初始安全区避免布局跳动（对齐 `h-strongswan` 实践）。

2. **Mobile-Native vs. Desktop/Tablet 交互范式硬边界（严禁桌面范式直搬 Phone）**：

| 交互维度 | Phone（`< 600pt`，Mobile-Native） | Tablet / Foldable（`600..900pt`） | Desktop / 2-in-1（`>= 900pt`） |
|---|---|---|---|
| **主导航与顶栏 chrome** | `28pt Bold` 原生大标题（滚动折叠毛玻璃）+ 圆形 `34pt` `+` + 底部**毛玻璃原生 `TabBar`**（无椭圆底块）+ 原生 **`NavStack` Push/Pop**（推入隐藏 `TabBar`） | 通高 `72pt` 触控 Icon Rail + 折痕安全 `SplitView` + 右侧 `360pt` `Sheet` | **全高 `232pt` Sidebar（`y=0..bottom` 红绿灯下）**（集成 `⌘K`、3 工作区导航、网络列表、底部 `设置 (⌘,)`）+ 右区无边框 `44pt` 拖拽栏（无全宽 SaaS 顶栏、无假 `[托盘]` 按钮）+ 右侧 `380pt` Inspector |
| **总览布局与主连接开关** | 仅 2 块 **100% 无外框 `20pt` 卡片**：触感 Hero（草绿光晕 + 右上 **`52×30pt` 草绿 `MasterSwitch`** + IP 胶囊 + 2 列清爽速率 + `连接详情 ›` 承载折线图）+ 干净 **`我的网络`** 单选列表（单状态点 + 单一 `✓`，无绿底铺色） | 柔和连接 Hero（右上 **`48×28pt` 草绿 `MasterSwitch`** + 精简图 + 折叠 `连接详情 ▾`）+ 紧凑 3 行 `活跃节点` | 仅 2 块通透内容：`16pt` 微边柔和连接卡（草绿光晕 + 右上 **`44×24pt` 草绿 `MasterSwitch`** + `编辑` + `⋯` `Menu` + IP 胶囊 + 内联速率 + 无边框波浪图 + 折叠 `连接详情 ▾`）+ 卡片外 `SectionHead` 引领的 **`活跃节点`** 清单 |
| **表单与配置编辑** | 顶栏 `取消` / `保存` + 无边框 `20pt` **Inset Grouped 分组列表**（`Switch` + `未保存` 标记）+ 二级子页钻取 + **分组 Footer 说明文案** | 单轨导览 + 居中 NSH 胶囊 `Tabs` + `680pt` 水平分组行（避让折痕，**NSH `Checkbox`** + 定制 `Select`） | **单侧栏通透工作区（绝无双侧栏！）**：无边框 `44pt` 吸顶栏（含按需折叠 `TOML 预览`）+ 居中 `680pt` **NSH 胶囊 `Tabs` (`基础`/`路由`/`传输`/`转发与 ACL`/`TOML`)** + 微边水平分组行（内容定宽输入、定制 NSH `Select`、`16×16` 草绿 `Checkbox`、`32pt` 内嵌表） |
| **设置页（Preferences）** | 无边框 `20pt` **Inset Grouped 分组列表**（`Switch` + Bottom `Sheet` Picker + 二级钻取 `应用分流`/`关于`） | 单轨分类子导航 + 单列居中水平分组行（避让折痕） | **独立 `760×560pt` macOS 偏好设置子窗口**（`nsh-music` 模式，自有红绿灯，单层 `192pt` 分类栏 `通用`/`引擎与服务`/`隐私与备份`/`关于` + 居中柔和分组行 + 定制 `Select` + 草绿 `Switch` — **零双侧栏**！） |
| **弹层、菜单与选择器** | **100% 贴底 Bottom `Sheet`**（`16px` 顶圆角 + `36×4px` grabber + 安全区底边距）与 **Action `Sheet`**（`46pt` 分组行无多余 `×` 头 + 独立 `取消` 行），**绝不用居中桌面弹窗或下拉浮层** | 紧凑分级 NSH `Dialog`（确认/添客 `380–400pt`，导入/分享 `480–520pt`，`12px` 圆角）+ 锚定 `Menu`/`Popover`（`10px` 框/`p-1`/`6px` 项） | 紧凑分级 NSH `Dialog`（`380–400pt` / `480–520pt`，`12px` 圆角）+ 锚定 `Menu`（`10px`/`p-1`/`6px`/`26–28pt` 项）+ `520pt` `Command` + `268pt` `Tray` |
| **列表呈现与行操作** | 原生 **Inset Grouped 列表**（`1px` 内嵌分隔线）+ 左滑（`编辑`/`删除`）+ 单颗 `⋯` Action Sheet | 2 列卡片/精简表 + 常显快捷图标 + 长按 `ContextMenu` | 扁平 `36pt` 一体化工具栏 + 平铺通栏 6 列 `DataTable`（`32pt` 行，无卡片套卡片）+ 右侧 `380pt` Inspector + 右键 `ContextMenu` |

3. **焦点管理与模态切换（`InputModality`）**：
   - 借助 NSH 内置 `InputModality`，仅在键盘导航（`Tab` / 方向键）时显示柔和 `focus-visible` 焦点环（`border-color: var(--ring)` + `3px` `ring/22%` 柔和光环，禁止生硬外扩 `outline`）；鼠标点击与触屏轻点不残留焦点框；禁用态统一 `opacity: 0.4` 且无 hover/active 反馈。
   - 打开 `Dialog` / `Sheet` / `Command` 时焦点自动陷入浮层内首个可交互元素；关闭后焦点精确归还至触发按钮。
   - 支持 Dynamic Type / `font_scale()`：控件均以 `min-h-*` + 内边距撑开，不写死固定高度；Hero 巨型虚拟 IP 设置 `maxFontSizeMultiplier` 防止超大字体溢出截断。
4. **返回手势与未保存草稿守卫**：
   - Phone `NavStack` 支持 iOS 侧滑返回与 Android / HarmonyOS 预测性返回（`on_back_press` / `popOnBack`），按 `Sheet/Action Sheet → 二级 NavPage → 根 Tab` 逐层消费。
   - 若用户处于 `配置编辑器` 且 `dirty === true`，拦截系统返回手势与顶栏 `取消` 按钮，弹出 **Bottom Action `Sheet`**（Phone）或确认 `Dialog`（Tablet/Desktop），杜绝手势误滑丢失编辑内容。

### 4.3 动效与反馈规范（`nsh 0.11.0` 原生 UI 线程曲线）

| 交互场景 | NSH 0.11.0 原生机制 | 时长与缓动 | `reduceMotion()` 降级策略 |
|---|---|---|---|
| 按钮/开关/复选框状态切换 | CSS Transition（`transition-colors` / `transition-opacity` / `active:scale`） | `150ms`，`ease-out`；按钮微缩 `0.97`（图标 `0.92`）、Checkbox `0.90`、Switch 滑块沿滑向拉伸 `scaleX(1.16–1.18)` | `100ms` 纯透明/颜色过渡，禁用缩放与滑块拉伸 |
| `Dialog` / `Command` / `Menu` / `Popover` 入场 | NSH `scaleIn` / `PopIn` | **`150ms`**，`cubic-bezier(0.16, 1, 0.3, 1)`（`opacity 0→1, scale 0.96→1`；`Menu`/`Popover` 含 `translateY -4px→0`） | `0ms` 即时显隐 |
| `TitleBar` 窗口控制区让位 | NSH 内置 `TitleBar` inset 过渡 | `180ms`，`ease-out` | 即时切换（`0ms`） |
| 底部 / 侧边 `Sheet` 弹出与档位吸附 | `Sheet` 原生 detent 弹簧 | **`280–320ms`**，`cubic-bezier(0.22, 1, 0.36, 1)`（原生 `Sheet` 弹簧 `320ms, damping: 0.9`） | `150ms` 淡入淡出，无弹性滑动 |
| 网络列表卡 ↔ Hero 焦点切换 | `SharedResize::Layout`（`0.11.0` 新增） | `220ms`，`ease-out` | 直接淡入切换，禁用几何形变 |
| `Empty / Idle` ↔ `Connected` 实时指标与图表显现 | CSS `opacity` + `SharedResize::Layout` | **`150ms`**，`ease-out`（过渡期保留就绪摘要防高度跳动） | `0ms` 即时切换，无高度补间 |
| `connecting` / `reconnecting` 状态点 | 轻量 `animate-pulse`（仅该 8pt 圆点或 `MasterSwitch` 过渡态） | `1400ms` 循环 | 停止脉动，保持静态图标 + 文字状态 |
| 窗口缩放 / 折叠态变化重排 | **禁止动画** | `0ms`（随帧同步重排） | 同左（防止拖窗掉帧） |

#### NSH 弹层与浮层交互契约（对齐 `01-*` §2.6.4）

> 所有弹层统一消费 `var(--popover)` 表面 + `1px solid var(--border)` 细边 + NSH 分层柔和浮影；模态浮层配单一 `var(--scrim)` 幕布且严禁多层堆叠；关闭方式统一支持 `Esc` / 遮罩点击 / 系统返回手势，关闭后**必须将焦点精确归还至触发元素**。

1. **Desktop & Tablet 分级 `Dialog` / `AlertDialog`**：
   - 紧凑分级宽度：**`380–400pt`**（删除确认、隧道切换确认、添加 WireGuard 客户端）与 **`480–520pt`**（新建/导入、分享 QR/URI），统一 `12px` 圆角（`radius-card`）；
   - 严格 3 段式：**Header**（`12px 16px`，`15–16pt semibold` 标题 + 可选 `12.5pt muted` 副标 + 右上 **`24×24pt` `ghost` `×`** 关闭按钮 + `1px surface-line`）· **Body**（`16pt` 内边距，`12pt` 间距，独立滚动）· **Footer**（`1px surface-line`，右对齐抬升中性 `取消` 在左 + 单一 `primary`/`destructive` 精确动词按钮在右，桌面 `28pt` 按钮）；必须声明 `role="dialog" aria-modal="true" aria-labelledby`。
2. **Desktop & Tablet 锚定 `Menu` / `Tray` / `?` 帮助 `Popover`**：
   - **`Menu`**（Hero `⋯` 更多操作 / 右键菜单）：`10px` 外框圆角 + `4px`（`p-1`）内边距 + 同心 `6px` 菜单项圆角、`26–28pt` 行高、`1px surface-line` 分隔线、破坏项 `status-error` 红字；**视口边界防裁切（Viewport Clamping）**；打开态触发按钮保持 `selected` 高亮，支持 `↑`/`↓`/`Enter`/`Esc` 键盘导航；
   - **`Tray` 面板**：`268pt` 宽、`10px` 圆角、`p-1` 内框、`28pt` 行高、`26×15pt` 开关；**`?` 帮助 `Popover`**：`max-width: 260pt`、`10px` 圆角、`10px 12px` 内边距、视口防裁切。
3. **`Command` 命令面板（`Cmd/Ctrl+K`）**：
   - 宽 **`520pt`**、居中上三分之一、`12px` 圆角；无边框 `42pt` 搜索栏 + `ESC` 键帽 + `1px border`；`4px` 列表框分组展示（`网络`/`节点`/`操作`），`30pt` 行高（`6px` 圆角，`↑↓` 活跃态 `var(--accent)` 并自动滚入视口，`Enter` 执行）；底部 `28pt` 提示栏（`↑↓ 选择 · ↵ 执行 · Esc 关闭`）。
4. **Phone 100% 原生贴底 Bottom `Sheet` & Action `Sheet`**：
   - 全部选择器、新建/导入、分享 QR、添加 WG 客户端、切换/删除确认均以贴底 Bottom `Sheet` 呈现（顶部 `16px` 圆角、`36×4px` 居中 `grabber`、`var(--scrim)` 遮罩、`padding-bottom: max(16px, env(safe-area-inset-bottom))`，下滑/点遮罩/系统返回关闭，**严禁在 Phone 上弹出桌面居中方框弹窗**）；
   - **`⋯` Action `Sheet`**：去除多余 `×` 标题栏，使用 **`46pt`** 分组操作行（`1px` 内缩分隔线，破坏项 `status-error` 红字）+ 底部独立间距分离的全宽 **`取消`** 按钮行。

#### Toast 优先级、尺寸与去重规则（`ToastStack` / `ToastManager`）
- **视觉与无障碍**：紧凑 NSH 规格（`min-height: 34pt`、`max-width: 320pt`、`7px 12px` 内边距、`8px` 圆角 `radius-inset`、`var(--popover)` + `1px solid var(--border)` + 分层柔和浮影 + `14pt` 语义状态矢量图标，声明 `role="status" aria-live="polite"`）。
- **位置**：Desktop / 2-in-1 置于 **`bottom-right`**（距底/右边 `16pt`，避开 `TitleBar`）；Phone 置于 **`bottom-center` 安全悬于底部 `TabBar` 上方 `12–16pt`**（推入无 `TabBar` 二级页时贴合底部安全区上方 `16pt`）；Tablet 置于 `bottom-right` 或 `top-center` 安全区下。
- **堆叠上限与去重**：屏幕同屏最多显示 **2 条**；所有 Toast 强制绑定 `toastKey`（如 `copy-ip`、`net-roam`、`save-config`），相同 `toastKey` 触发时**原地刷新计时与内容**而非刷屏堆叠。
- **分级时长**：`info` / `success` `2500ms` 自动消失；`warn` `4000ms`；可恢复 `error` `6000ms` 且支持滑走；**严重连接失败与状态超时（`stale`）严禁仅靠 Toast 一闪而过，必须落在 Hero 持久横幅中**。

#### 破坏性操作确认规范（含 Mobile Action Sheet 与 HarmonyOS `AlertDialog` 关键避坑）
- **无需二次确认**：断开连接、复制文本、清空内存临时日志（清空后提供轻量 Toast 确认）。
- **必须二次确认**：删除网络配置、删除 WireGuard 客户端、重置云同步、卸载系统服务、丢弃未保存配置修改、高影响单隧道切换（会中断 Exit Node / VPN Portal）。
- **按端原生载体与 HarmonyOS `nsh-platform-harmonyos 0.11.0` 避坑约束（强制）**：
  - **Phone**：统一使用原生 **Bottom Action `Sheet`**（`16px` 顶圆角 + `36×4px` grabber + `46pt` 猩红破坏项 `status-error` + 底部独立全宽 `取消` 按钮，支持下滑/遮罩/返回手势取消）；高危操作（如重置云同步）也可使用紧凑底部 `Sheet` 确认。
  - **Tablet / Desktop & HarmonyOS 约束**：由于 ArkUI 原生 `showAlertDialog` **不支持原生红色破坏性按钮角色**，所有破坏性模态确认统一采用 **紧凑 `380–400pt` 自定义样式 `nsh-base::Dialog`**（或 Phone Bottom Action `Sheet`），Footer 左置抬升中性 `取消`（默认焦点防误按回车）、右置实心 `bg-destructive text-destructive-foreground` **精确动词按钮**（如「删除」「卸载服务」「放弃修改」「切换隧道」，禁止泛用「确定」或冗余「确认删除」）。

---

### 4.4 完整空态、空闲态、加载态、降级态与错误文案库（`nsh-i18n` 就绪）

> **主题配色与产品文案洁净硬规（对齐 NSH `design-guides.md` §Interface language）**：
> 1. **NSH 草绿配色对齐**：本表所有主操作按钮（`primary`）在默认 **NSH 草绿（Grass-Green）** 主题下使用 `bg-primary`（`#c6ef6a` Light / `#c4ec6a` Dark）+ `text-primary-foreground`（`#13160c`），浅色背景上的空态图标、链接与高亮胶囊文字一律使用校准色 `var(--accent-ink)`（`>= 4.5:1`），绝不在白底上绘制浅绿文字。
> 2. **彻底清除 AI / 设计稿元文案（Zero Spec Meta-Copy）**：面向用户的界面文案严禁出现任何内部设计理由或版本自夸措辞——如 `"替代旧版令人困惑的 disable_encryption"`、`"正向语义开关·零双重否定"`、`"已同步 EasyTier v2.7.2 Schema"`、`"v2.7.2 全字段"`、`"符合 NSH 规范"` 等一律禁止出现在 UI 中；所有标签、副文与提示须保持冷静、简洁、自然（中文短标签不加句号，完整说明句使用全角句号；英文默认 Sentence case，打开浮层的命令以单字符 `…` 结尾）。
> 3. **语境承载语义（Let Context Carry Context）**：分类导航与设置行省略冗余外壳词（如在 `设置` 内使用 `通用` / `引擎与服务` / `隐私与备份` / `关于`，不写 `通用设置模块`；在删除弹窗写精确结果动词 `删除` / `放弃修改` / `切换隧道`，不写 `确认删除` / `确定`）。

| `i18n_key` | 触发场景 / 载体 | 简体中文（`zh-CN`） | English（`en-US`） | 伴随操作（CTA） |
|---|---|---|---|---|
| `empty.networks.title` | 首次启动无网络配置 | 尚未配置 EasyTier 网络 | No EasyTier networks yet | `新建网络` / `导入配置` |
| `empty.networks.desc` | 首次启动副文案（短句零截断） | 创建你的专属虚拟局域网，或导入已有配置即刻互联。 | Create your private mesh network or import an existing config to connect. | — |
| `empty.networks.cta_phone` | Phone 空态全宽胶囊主 CTA | 新建或加入网络 | Create or Join Network | 打开 Bottom `Sheet` |
| `empty.sidebar.placeholder` | Desktop 侧栏 0 配置占位（无重复按钮） | 暂无网络配置 | No networks yet | — |
| `empty.quickstart.header` | Phone/桌面快速开始分组标题 | 快速开始 | Quick Start | — |
| `empty.quickstart.shared.title` | 快速开始 ① 标题 | 使用社区共享节点 | Community Shared Nodes | 直达 `SharedNodes` Tab |
| `empty.quickstart.shared.desc` | 快速开始 ① 短副文（390pt 零截断） | 免费公益节点，开箱即用 | Free public nodes, ready to use | — |
| `empty.quickstart.import.title` | 快速开始 ② 标题 | 从剪贴板或 TOML 导入 | Import Config or Link | 直达 `ClipboardOrFile` Tab |
| `empty.quickstart.import.desc` | 快速开始 ② 短副文（390pt 零截断） | 支持链接、TOML 与扫码 | Supports URI, TOML, and QR | — |
| `empty.quickstart.web.title` | 快速开始 ③ 标题 | 连接 Web 控制台或临时凭证 | Web Console or Credential | 直达 `TempCredential` / `ConfigServer` Tab |
| `empty.quickstart.web.desc` | 快速开始 ③ 短副文（390pt 零截断） | 托管凭证快速接入 | Join via managed credential | — |
| `empty.clipboard.detected` | 剪贴板自动检测行内徽章 | 检测到剪贴板配置 | Clipboard config detected | `一键导入` |
| `idle.summary.title` | 空闲 Hero 就绪摘要标识 | 配置就绪 | Ready to Connect | 顶栏右上 `MasterSwitch` |
| `idle.summary.hint` | 空闲 Hero 轻提示 | 拨动右上角开关即可接入虚拟网络 | Flip the top-right switch to connect to this mesh | — |
| `idle.preflight.title` | Desktop/Tablet 下方预检卡 | 未连接 · 准备就绪 | Disconnected · Ready | `测试初始节点` / `编辑配置` |
| `idle.preflight.desc` | 预检卡说明 | 开启开关后将实时展示对等节点、P2P 延迟与吞吐率。 | Turn on the switch to view live peers, P2P latency, and throughput. | — |
| `idle.preflight.testing` | 初始节点预检进行中 | 正在检测初始节点连通性… | Testing bootstrap peer reachability… | — |
| `idle.preflight.passed` | 预检全部/部分可达 | {ok}/{total} 个初始节点可达 · 准备就绪 | {ok}/{total} bootstrap peers reachable · Ready | — |
| `idle.preflight.failed` | 预检全部不可达 | 未能连上配置的初始节点，建议检查地址或更换社区节点。 | None of the configured bootstrap peers responded. Check URIs or pick a shared node. | `编辑初始节点` |
| `empty.peers.stopped` | 网络未运行时查看节点页 | 当前网络未连接 | Network is disconnected | `连接 {name}` |
| `empty.peers.stopped_desc` | 网络未运行节点页副文 | 连接网络后即可实时查看在线对等节点、直连/中继延迟与流量。 | Connect this network to inspect live peers, P2P/relay latency, and throughput. | — |
| `empty.peers.none` | 已连接但尚无其他对端 | 暂无其他在线节点 | No other peers online yet | `分享配置 / 二维码` / `编辑初始节点` |
| `empty.peers.none_desc` | 单机首节点副文 | 本机已接入虚拟网，分享配置给其他设备或检查初始节点即可互联。 | This device is online. Share this config with another device or check bootstrap peers. | — |
| `empty.peers.no_match` | 节点搜索/筛选 0 匹配 | 未找到匹配的对等节点 | No matching peers found | `清除筛选条件` |
| `empty.routes.none` | 无子网代理路由 | 未配置或未收到子网代理路由 | No subnet proxy routes configured or received | `前往配置子网代理` |
| `empty.portal.disabled` | WireGuard VPN 入口未启用 | 尚未启用 WireGuard VPN 入口 | WireGuard VPN Portal is disabled | `在配置中启用 VPN 入口` |
| `empty.portal.disabled_desc` | VPN 入口说明 | 启用后可让手机或电脑通过标准 WireGuard 客户端直连虚拟网。 | Allow standard WireGuard clients to join this EasyTier mesh directly. | — |
| `empty.portal.no_clients` | VPN 入口已启用但 0 客户端 | 尚未添加 WireGuard 客户端 | No WireGuard clients yet | `+ 添加首个客户端` |
| `empty.acl.none` | ACL 未配置/0 规则 | 未启用访问控制策略（默认放行） | No ACL rules configured (allow all by default) | `配置 ACL 规则` |
| `empty.events.none` | 诊断事件流 0 事件 | 暂无运行事件 | No runtime events yet | `连接当前网络` / `运行连通性测试` |
| `empty.logs.empty` | 内存日志 0 条 | 暂无运行日志 | No runtime logs yet | `运行连通性测试` |
| `empty.logs.none` | 筛选后无匹配日志 | 没有符合当前筛选条件的日志记录 | No log entries match the current filter | `清除筛选条件` |
| `action.clear_filters` | 通用一键重置筛选按钮 | 清除筛选条件 | Clear Filters | — |
| `toast.profile_deleted` | 删除网络（含末项回落空态） | 已删除网络「{name}」 | Deleted network "{name}" | — |
| `state.authorizing` | OS VPN 授权等待中 | 等待系统 VPN 授权… | Waiting for system VPN authorization… | `取消` |
| `state.connecting` | 隧道与节点握手中 | 正在建立隧道与节点连接… | Establishing tunnel and peer connections… | `取消连接` |
| `state.reconnecting` | Wi-Fi ↔ 5G 切网软重启 | 检测到网络切换，正在保持隧道重连… | Network change detected. Reconnecting while preserving tunnel… | `查看日志` |
| `state.degraded.no_peers` | 已连接但节点均不可达 | 已启动，但暂未连上任何初始节点 | Running, but no initial peers are reachable | `检查初始节点` / `查看日志` |
| `state.degraded.relay_only` | 所有节点仅走中继 | 当前所有对端均通过中继转发，延迟可能偏高 | All peers are currently relayed; latency may be higher | `节点详情` |
| `state.stale.banner` | 心跳/采样中断 > 5s | 运行状态暂不可确认（采样已中断 {seconds} 秒） | Runtime status unconfirmed (telemetry stalled for {seconds}s) | `软重连` / `查看日志` |
| `err.vpn_perm_denied` | 用户拒绝系统 VPN 弹窗 | 系统 VPN 授权被拒绝，无法创建虚拟网卡。 | System VPN authorization was denied. Unable to create virtual tunnel. | `重新授权` |
| `err.vpn_perm_timeout` | 授权等待超时 / 镜像不支持 | 等待系统 VPN 授权超时，请确认设备支持 VPN 服务后重试。 | System VPN authorization timed out. Verify VPN support and try again. | `重试` / `查看帮助` |
| `err.tun_create_failed` | TUN 创建失败且重试耗尽 | 虚拟网卡创建失败（{code}），已恢复至未连接状态。 | Failed to create TUN interface ({code}). Returned to disconnected state. | `重试` / `查看日志` |
| `err.config_invalid` | 启动前配置校验不通过 | 配置存在无效项：{reason}，请修正后再连接。 | Configuration is invalid: {reason}. Fix it before connecting. | `编辑配置` |
| `err.import_unsupported` | 剪贴板/文本解析失败 | 未识别到有效的 TOML 配置、easytier:// 链接或 CLI 参数。 | Unrecognized format. Provide valid TOML, an easytier:// URI, or CLI arguments. | `手动粘贴` |
| `err.import_too_large` | 文件或文本超 2 MB | 导入内容超过 2 MB 限制，请检查配置文件。 | Import content exceeds the 2 MB limit. Check the config file. | — |
| `err.service_unreachable` | 桌面 Service/Remote RPC 断连 | 无法连接到引擎服务（{address}），请检查服务是否正在运行。 | Cannot reach engine service ({address}). Verify the service is running. | `重试连接` / `切回内嵌模式` |
| `err.recovery_fence` | 重启发现孤儿/未确认停止 | 检测到上次会话异常中断，请先清理残留状态后再启动。 | Previous session ended unexpectedly. Clean up residual state before starting. | `清理并恢复` |
| `notice.ohos_single_tun` | HarmonyOS 单隧道说明 | HarmonyOS 每次仅允许激活一个系统 VPN 隧道；启动新网络将自动切换。 | HarmonyOS allows one active system VPN tunnel at a time; starting another switches automatically. | — |
| `notice.ohos_platform_limit` | 编辑器受限项说明 | 受 HarmonyOS 沙盒权限限制，不支持 FakeTCP 与原生 ICMP Ping 代理。 | FakeTCP and native ICMP ping proxy are unavailable due to HarmonyOS sandbox restrictions. | — |
| `notice.readonly_env_config` | `${ENV}` 或远端受管配置 | 此配置包含环境变量或由远程控制台托管，当前为只读。 | This config uses environment variables or is remotely managed (read-only). | `另存为副本` |
| `notice.saved_pending_reconnect` | 运行中仅保存不重连 | 配置已保存，重新连接后生效。 | Changes saved. Reconnect to apply them. | `立即重连` |
| `confirm.delete_network.title` | 删除网络二次确认 | 删除网络「{name}」？ | Delete network "{name}"? | `删除` / `取消` |
| `confirm.delete_network.body` | 删除网络说明 | 将永久移除此配置及其端口转发与 ACL 规则，操作无法撤销。 | This permanently removes the profile, port forwards, and ACL rules. This cannot be undone. | — |
| `confirm.switch_high_impact` | 单隧道切换中断服务确认 | 切换到「{target}」将断开「{current}」正在提供的出口节点或 VPN 入口服务，是否继续？ | Switching to "{target}" will stop the active exit node or VPN portal on "{current}". Continue? | `切换隧道` / `取消` |
| `confirm.discard_draft` | 未保存离开编辑器确认 | 当前配置有未保存的修改，离开将丢失这些更改。 | You have unsaved configuration changes. Leaving will discard them. | `放弃修改` / `保存` / `继续编辑` |
| `confirm.save_while_running` | 运行中保存选择 | 「{name}」正在运行，是否立即重连以应用新配置？ | "{name}" is currently running. Reconnect now to apply the new configuration? | `保存并立即重连` / `仅保存` |
| `toast.copied_ip` | 复制虚拟 IP 成功 | 已复制虚拟 IP：{ip} | Copied virtual IP: {ip} | — |
| `toast.roam_recovered` | 切网软重启成功 | 网络切换后隧道已自动恢复 | Tunnel automatically recovered after network switch | — |
| `toast.diag_exported` | 导出脱敏诊断包成功 | 脱敏诊断日志已导出（密钥与私钥已自动隐藏） | Sanitized diagnostic bundle exported (secrets redacted) | — |
