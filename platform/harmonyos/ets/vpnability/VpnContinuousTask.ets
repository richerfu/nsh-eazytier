/**
 * HarmonyOS / OpenHarmony Stage-Model Continuous Background Task (`dataTransfer`)
 * for an established EasyTier VPN session — aligned 1:1 with `Paws/VpnContinuousTask.ets`.
 *
 * Key HarmonyOS Next / API 20–26 invariants:
 * 1. Requests background protection from `EntryAbility` (`UIAbilityContext`) using the
 *    `string[]` overload `backgroundTaskManager.startBackgroundRunning(context, ['dataTransfer'], agent)`,
 *    binding all updates directly to the returned `task.notificationId`.
 * 2. Publishes `NOTIFICATION_CONTENT_SYSTEM_LIVE_VIEW` (`typeCode: 8`) + `downloadTemplate`
 *    with real EasyTier tunnel byte counters & speeds, refreshed every `30s` (well inside the
 *    10-minute `DATA_TRANSFER` expiry window).
 * 3. Listens to `backgroundTaskManager.on('continuousTaskCancel', ...)` filtered by
 *    `task.continuousTaskId` so OS idle-cancel cleans up local continuous-task state WITHOUT
 *    tearing down a healthy `:vpn` tunnel.
 * 4. Serializes concurrent `.start()` / `.stop()` calls via `startRequest` so rapid reconnects
 *    or teardown never leak orphan notifications or tasks.
 */

import { common, WantAgent, wantAgent } from '@kit.AbilityKit';
import { backgroundTaskManager } from '@kit.BackgroundTasksKit';
import { notificationManager } from '@kit.NotificationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';

const LOG_DOMAIN: number = 0x9527;
const LOG_TAG: string = 'EasyTierBgTask';
const BACKGROUND_MODE: string = 'dataTransfer';
const PROGRESS_UPDATE_INTERVAL_MS: number = 30 * 1000;
const PROGRESS_WINDOW_BYTES: number = 100 * 1024 * 1024;
const WANT_AGENT_REQUEST_CODE: number = 17043;
const ENTRY_MODULE_NAME: string = 'entry';
const ENTRY_ABILITY_NAME: string = 'EntryAbility';

export interface EasyTierTrafficSnapshot {
  downloadBytes: number;
  uploadBytes: number;
  downloadSpeed: number;
  uploadSpeed: number;
  networkTitle?: string;
}

export class VpnContinuousTask {
  private context?: common.UIAbilityContext;
  private taskNotification?: backgroundTaskManager.ContinuousTaskNotification;
  private wantAgentObj?: WantAgent;
  private startRequest?: Promise<void>;
  private progressTimer: number = -1;
  private stopping: boolean = false;
  private trafficReader?: () => EasyTierTrafficSnapshot;
  private cancelHandler?: (info: backgroundTaskManager.ContinuousTaskCancelInfo) => void;
  private tickHandler?: () => void;

  private readonly cancellationListener = (
    info: backgroundTaskManager.ContinuousTaskCancelInfo,
  ): void => {
    const activeId = this.taskNotification?.continuousTaskId;
    if (activeId !== undefined && info.id !== activeId) {
      return;
    }
    hilog.warn(
      LOG_DOMAIN,
      LOG_TAG,
      'continuous VPN task cancelled id=%{public}d reason=%{public}d detail=%{public}s',
      info.id,
      info.reason,
      info.detailedReason === undefined ? '' : info.detailedReason.toString(),
    );
    this.clearLocalState();
    const handler = this.cancelHandler;
    if (!this.stopping && handler !== undefined) {
      handler(info);
    }
  };

  public isActive(): boolean {
    return this.taskNotification !== undefined || this.startRequest !== undefined;
  }

  public start(
    context: common.UIAbilityContext,
    readTraffic: () => EasyTierTrafficSnapshot,
    onCancelled: (info: backgroundTaskManager.ContinuousTaskCancelInfo) => void,
    onTick?: () => void,
  ): Promise<void> {
    this.context = context;
    this.trafficReader = readTraffic;
    this.cancelHandler = onCancelled;
    this.tickHandler = onTick;

    if (this.taskNotification !== undefined) {
      if (this.wantAgentObj !== undefined) {
        this.publishProgress(this.taskNotification, this.wantAgentObj).catch((err: Error): void => {
          hilog.warn(
            LOG_DOMAIN,
            LOG_TAG,
            'continuous VPN progress refresh failed %{public}s',
            String(err),
          );
        });
      }
      return Promise.resolve();
    }

    if (this.startRequest !== undefined) {
      return this.startRequest;
    }

    const request = this.startInternal(context);
    this.startRequest = request;
    request.then(
      (): void => {
        if (this.startRequest === request) {
          this.startRequest = undefined;
        }
      },
      (): void => {
        if (this.startRequest === request) {
          this.startRequest = undefined;
        }
      },
    );
    return request;
  }

  public refreshProgress(): void {
    const currentTask = this.taskNotification;
    const currentAgent = this.wantAgentObj;
    if (currentTask !== undefined && currentAgent !== undefined) {
      this.publishProgress(currentTask, currentAgent).catch((err: Error): void => {
        hilog.warn(
          LOG_DOMAIN,
          LOG_TAG,
          'continuous VPN progress refresh failed %{public}s',
          String(err),
        );
      });
    }
  }

  public async stop(): Promise<void> {
    const context = this.context;
    const wasRequested = this.taskNotification !== undefined || this.startRequest !== undefined;
    this.stopping = true;
    this.clearProgressTimer();
    try {
      if (this.startRequest !== undefined) {
        await this.startRequest.catch((): void => {});
      }
      if (context !== undefined && wasRequested) {
        await backgroundTaskManager.stopBackgroundRunning(context);
      }
      if (wasRequested) {
        hilog.info(LOG_DOMAIN, LOG_TAG, 'continuous VPN task stopped');
      }
    } finally {
      try {
        backgroundTaskManager.off('continuousTaskCancel', this.cancellationListener);
      } catch {}
      this.taskNotification = undefined;
      this.wantAgentObj = undefined;
      this.trafficReader = undefined;
      this.cancelHandler = undefined;
      this.tickHandler = undefined;
      this.context = undefined;
      this.stopping = false;
    }
  }

  private async startInternal(context: common.UIAbilityContext): Promise<void> {
    const agent = await this.createWantAgent(context);
    try {
      backgroundTaskManager.off('continuousTaskCancel', this.cancellationListener);
    } catch {}
    backgroundTaskManager.on('continuousTaskCancel', this.cancellationListener);

    try {
      const task: backgroundTaskManager.ContinuousTaskNotification =
        await backgroundTaskManager.startBackgroundRunning(
          context,
          [BACKGROUND_MODE],
          agent,
        );
      this.taskNotification = task;
      this.wantAgentObj = agent;

      await this.publishProgress(task, agent);
      this.progressTimer = setInterval((): void => {
        const currentTask = this.taskNotification;
        if (currentTask !== undefined) {
          this.publishProgress(currentTask, agent).catch((err: Error): void => {
            hilog.warn(
              LOG_DOMAIN,
              LOG_TAG,
              'continuous VPN progress update failed %{public}s',
              String(err),
            );
          });
        }
        const tick = this.tickHandler;
        if (tick !== undefined) {
          try {
            tick();
          } catch (err) {
            hilog.warn(
              LOG_DOMAIN,
              LOG_TAG,
              'continuous VPN tick handler failed %{public}s',
              String(err),
            );
          }
        }
      }, PROGRESS_UPDATE_INTERVAL_MS);

      hilog.info(
        LOG_DOMAIN,
        LOG_TAG,
        'continuous VPN task started notification=%{public}d task=%{public}s mode=dataTransfer',
        task.notificationId,
        task.continuousTaskId === undefined ? '' : task.continuousTaskId.toString(),
      );
    } catch (err) {
      try {
        backgroundTaskManager.off('continuousTaskCancel', this.cancellationListener);
      } catch {}
      if (this.taskNotification !== undefined) {
        await backgroundTaskManager.stopBackgroundRunning(context).catch((): void => {});
      }
      this.clearLocalState();
      throw new Error(String(err));
    }
  }

  private createWantAgent(context: common.UIAbilityContext): Promise<WantAgent> {
    const params: Record<string, Object> = {};
    params['easytierContinuousTask'] = true;
    const info: wantAgent.WantAgentInfo = {
      wants: [
        {
          bundleName: context.applicationInfo.name,
          moduleName: ENTRY_MODULE_NAME,
          abilityName: ENTRY_ABILITY_NAME,
          parameters: params,
        },
      ],
      actionType: wantAgent.OperationType.START_ABILITY,
      requestCode: WANT_AGENT_REQUEST_CODE,
      actionFlags: [wantAgent.WantAgentFlags.UPDATE_PRESENT_FLAG],
    };
    return wantAgent.getWantAgent(info);
  }

  private async publishProgress(
    task: backgroundTaskManager.ContinuousTaskNotification,
    agent: WantAgent,
  ): Promise<void> {
    const traffic = this.readTrafficSafe();
    const total = Math.max(0, traffic.downloadBytes + traffic.uploadBytes);
    const progress = Math.floor(((total % PROGRESS_WINDOW_BYTES) * 100) / PROGRESS_WINDOW_BYTES);
    const speedText = `↓ ${formatSpeed(traffic.downloadSpeed)} · ↑ ${formatSpeed(traffic.uploadSpeed)}`;
    const totalText = `累计 ${formatBytes(total)}`;
    const summaryText = `${speedText} · ${totalText}`;
    const titleLabel = (traffic.networkTitle && traffic.networkTitle.trim().length > 0)
      ? `EasyTier · ${traffic.networkTitle.trim()}`
      : 'EasyTier · 虚拟专网运行中';

    const templateData: Record<string, Object> = {};
    templateData['title'] = titleLabel;
    templateData['fileName'] = summaryText;
    templateData['progressValue'] = progress;

    const request: notificationManager.NotificationRequest = {
      id: task.notificationId,
      notificationSlotType: notificationManager.SlotType.LIVE_VIEW,
      isOngoing: true,
      isAlertOnce: true,
      tapDismissed: false,
      wantAgent: agent,
      content: {
        notificationContentType:
          notificationManager.ContentType.NOTIFICATION_CONTENT_SYSTEM_LIVE_VIEW,
        systemLiveView: {
          typeCode: 8,
          title: titleLabel,
          text: summaryText,
          progress: {
            maxValue: 100,
            currentValue: progress,
            isPercentage: false,
          },
        },
      },
      template: {
        name: 'downloadTemplate',
        data: templateData,
      },
    };
    await notificationManager.publish(request);
    hilog.info(
      LOG_DOMAIN,
      LOG_TAG,
      'continuous VPN progress notification=%{public}d bytes=%{public}d progress=%{public}d',
      task.notificationId,
      total,
      progress,
    );
  }

  private readTrafficSafe(): EasyTierTrafficSnapshot {
    const reader = this.trafficReader;
    if (reader === undefined) {
      return {
        downloadBytes: 0,
        uploadBytes: 0,
        downloadSpeed: 0,
        uploadSpeed: 0,
      };
    }
    try {
      return reader();
    } catch (err) {
      hilog.warn(
        LOG_DOMAIN,
        LOG_TAG,
        'continuous VPN task could not read traffic %{public}s',
        String(err),
      );
      return {
        downloadBytes: 0,
        uploadBytes: 0,
        downloadSpeed: 0,
        uploadSpeed: 0,
      };
    }
  }

  private clearLocalState(): void {
    this.clearProgressTimer();
    this.taskNotification = undefined;
    this.wantAgentObj = undefined;
    this.context = undefined;
  }

  private clearProgressTimer(): void {
    if (this.progressTimer >= 0) {
      clearInterval(this.progressTimer);
      this.progressTimer = -1;
    }
  }
}

function formatSpeed(bytesPerSecond: number): string {
  return `${formatBytes(Math.max(0, bytesPerSecond))}/s`;
}

function formatBytes(bytes: number): string {
  const value = Math.max(0, Number.isFinite(bytes) ? bytes : 0);
  if (value < 1024) {
    return `${Math.round(value)} B`;
  }
  if (value < 1024 * 1024) {
    return `${(value / 1024).toFixed(value < 10 * 1024 ? 1 : 0)} KB`;
  }
  if (value < 1024 * 1024 * 1024) {
    return `${(value / (1024 * 1024)).toFixed(value < 10 * 1024 * 1024 ? 1 : 0)} MB`;
  }
  return `${(value / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

export const vpnContinuousTask: VpnContinuousTask = new VpnContinuousTask();
