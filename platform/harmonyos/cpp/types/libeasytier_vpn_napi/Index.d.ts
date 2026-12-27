export declare function startInstance(
  instanceId: string,
  tomlConfig: string,
  tunFd?: number,
): Promise<boolean>;

export declare function stopInstance(instanceId: string): Promise<boolean>;

export declare function attachTunFd(instanceId: string, tunFd: number): Promise<boolean>;

export declare function collectInfoJson(instanceId: string): Promise<string>;

export declare function getMobileTunConfigJson(instanceId: string): Promise<string>;

export declare function registerProtectCallback(cb: (fd: number) => Promise<void>): boolean;

export declare function clearProtectCallback(): void;

export declare function lastError(): string;

export declare function isAvailable(): boolean;
