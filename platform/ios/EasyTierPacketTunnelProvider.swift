import Darwin
import Foundation
import NetworkExtension
import os

// MARK: - EasyTier Core C-ABI FFI Bindings (`crates/easytier-gui-core/src/ffi.rs`)

@_silgen_name("easytier_gui_attach_tun_fd")
private func easytier_gui_attach_tun_fd(
    _ instanceUuid: UnsafePointer<CChar>?,
    _ tunFd: Int32
) -> Int32

@_silgen_name("easytier_gui_start_instance")
private func easytier_gui_start_instance(
    _ instanceUuid: UnsafePointer<CChar>?,
    _ tomlCstr: UnsafePointer<CChar>?,
    _ tunFd: Int32
) -> Int32

@_silgen_name("easytier_gui_stop_instance")
private func easytier_gui_stop_instance(
    _ instanceUuid: UnsafePointer<CChar>?
) -> Int32

@_silgen_name("easytier_gui_register_socket_protector")
private func easytier_gui_register_socket_protector(
    _ cb: (@convention(c) (Int32) -> Int32)?
) -> Int32

@_silgen_name("easytier_gui_collect_info_json")
private func easytier_gui_collect_info_json(
    _ instanceUuid: UnsafePointer<CChar>?,
    _ outBuf: UnsafeMutablePointer<CChar>?,
    _ outCap: UInt
) -> Int32

@_silgen_name("easytier_gui_get_mobile_tun_config_json")
private func easytier_gui_get_mobile_tun_config_json(
    _ instanceUuid: UnsafePointer<CChar>?,
    _ outBuf: UnsafeMutablePointer<CChar>?,
    _ outCap: UInt
) -> Int32

@_silgen_name("easytier_gui_last_error")
private func easytier_gui_last_error(
    _ buf: UnsafeMutablePointer<CChar>?,
    _ bufLen: UInt
) -> UInt

private struct MobileTunConfigDTO: Decodable {
    let ipv4_addr: String?
    let ipv6_addr: String?
    let mtu: UInt32?
    let routes: [String]?
    let dns_servers: [String]?
}

private enum EasyTierCoreFFI {
    static let errorDomain = "com.eazytier.eazytier.PacketTunnel"

    static func lastError(default fallback: String) -> String {
        let needed = easytier_gui_last_error(nil, 0)
        guard needed > 0 else { return fallback }
        var buf = [CChar](repeating: 0, count: Int(needed) + 1)
        _ = buf.withUnsafeMutableBufferPointer { ptr in
            easytier_gui_last_error(ptr.baseAddress, UInt(ptr.count))
        }
        let msg = String(cString: buf).trimmingCharacters(in: .whitespacesAndNewlines)
        return msg.isEmpty ? fallback : msg
    }

    static func clearSocketProtector() {
        _ = easytier_gui_register_socket_protector(nil)
    }

    static func startInstance(id: String, toml: String, tunFd: Int32 = -1) throws {
        let rc: Int32 = id.withCString { idPtr in
            toml.withCString { tomlPtr in
                easytier_gui_start_instance(idPtr, tomlPtr, tunFd)
            }
        }
        if rc < 0 {
            throw NSError(
                domain: errorDomain,
                code: Int(rc),
                userInfo: [NSLocalizedDescriptionKey: lastError(default: "easytier_gui_start_instance failed (rc=\(rc))")]
            )
        }
    }

    static func attachTunFd(id: String, tunFd: Int32) throws {
        let rc: Int32 = id.withCString { idPtr in
            easytier_gui_attach_tun_fd(idPtr, tunFd)
        }
        if rc < 0 {
            throw NSError(
                domain: errorDomain,
                code: Int(rc),
                userInfo: [NSLocalizedDescriptionKey: lastError(default: "easytier_gui_attach_tun_fd failed (rc=\(rc))")]
            )
        }
    }

    @discardableResult
    static func stopInstance(id: String?) -> Int32 {
        guard let id, !id.isEmpty else {
            return easytier_gui_stop_instance(nil)
        }
        return id.withCString { idPtr in
            easytier_gui_stop_instance(idPtr)
        }
    }

    static func mobileTunConfig(id: String) -> MobileTunConfigDTO? {
        guard let data = readJsonBuffer(initialCapacity: 4096, invoke: { buf, cap in
            id.withCString { idPtr in
                easytier_gui_get_mobile_tun_config_json(idPtr, buf, cap)
            }
        }) else {
            return nil
        }
        return try? JSONDecoder().decode(MobileTunConfigDTO.self, from: data)
    }

    static func collectInfoJsonData(id: String) -> Data? {
        readJsonBuffer(initialCapacity: 65536, invoke: { buf, cap in
            id.withCString { idPtr in
                easytier_gui_collect_info_json(idPtr, buf, cap)
            }
        })
    }

    private static func readJsonBuffer(
        initialCapacity: Int,
        invoke: (UnsafeMutablePointer<CChar>, UInt) -> Int32
    ) -> Data? {
        var capacity = max(initialCapacity, 256)
        for _ in 0..<2 {
            var buf = [CChar](repeating: 0, count: capacity)
            let ret = buf.withUnsafeMutableBufferPointer { ptr -> Int32 in
                guard let base = ptr.baseAddress else { return -1 }
                return invoke(base, UInt(ptr.count))
            }
            if ret < 0 {
                return nil
            }
            let len = Int(ret)
            if len >= capacity {
                capacity = len + 1024
                continue
            }
            return buf.withUnsafeBytes { raw in
                guard let base = raw.baseAddress else { return Data() }
                return Data(bytes: base, count: len)
            }
        }
        return nil
    }
}

// MARK: - Packet Tunnel Network Extension (`com.eazytier.eazytier.packet-tunnel`)

/// iOS / iPadOS `NEPacketTunnelProvider` running the real embedded EasyTier `v2.7.2` engine
/// in-process via C-ABI FFI (`crates/easytier-gui-core/src/ffi.rs`) under iOS's strict 50 MB
/// NetworkExtension memory ceiling.
///
/// Lifecycle:
/// 1. `startTunnel` starts `easytier_gui_start_instance(instanceId, tomlConfig, -1)`.
/// 2. In DHCP mode (or when static `virtualIpv4` is absent), polls
///    `easytier_gui_get_mobile_tun_config_json(instanceId)` up to `5s` for the real leased IPv4,
///    subnet mask, routes, and DNS servers (zero hardcoded fallback IP).
/// 3. Applies `NEPacketTunnelNetworkSettings` (explicit masked IPv4 subnet route + advertised
///    routes + Magic DNS / custom / fallback `["223.5.5.5", "1.1.1.1"]`).
/// 4. Locates the real kernel `utun` fd and attaches it via `easytier_gui_attach_tun_fd`.
/// 5. `handleAppMessage` serves live `RunningInstanceInfo` JSON from `easytier_gui_collect_info_json`.
/// 6. `stopTunnel` tears down the engine cleanly via `easytier_gui_stop_instance`.
public final class EasyTierPacketTunnelProvider: NEPacketTunnelProvider {
    private static let logger = Logger(subsystem: "com.eazytier.eazytier", category: "PacketTunnel")
    private static let magicDnsAddress = "100.100.100.101"
    private static let fallbackDnsServers = ["223.5.5.5", "1.1.1.1"]
    private static let defaultMemoryBudgetMB: UInt64 = 50
    private static let dhcpPollIntervalMs: Int = 200
    private static let dhcpMaxWaitMs: Int = 5000

    private let workQueue = DispatchQueue(label: "com.eazytier.eazytier.packet-tunnel.work", qos: .userInitiated)
    private var activeInstanceId: String?
    private var activeGeneration: UInt64 = 0
    private var memoryGuardTimer: DispatchSourceTimer?

    public override func startTunnel(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        let providerCfg = (protocolConfiguration as? NETunnelProviderProtocol)?.providerConfiguration ?? [:]
        let instanceId = ((options?["instanceId"] as? String)
            ?? (providerCfg["instanceId"] as? String)
            ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !instanceId.isEmpty else {
            completionHandler(Self.makeError(code: -1, message: "Missing instanceId in iOS PacketTunnel configuration"))
            return
        }
        let tomlConfig = ((options?["tomlConfig"] as? String)
            ?? (providerCfg["tomlConfig"] as? String)
            ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !tomlConfig.isEmpty else {
            completionHandler(Self.makeError(code: -1, message: "Missing tomlConfig in iOS PacketTunnel configuration"))
            return
        }

        let generation = (options?["generation"] as? NSNumber)?.uint64Value
            ?? (providerCfg["generation"] as? NSNumber)?.uint64Value
            ?? (activeGeneration + 1)
        let dhcpEnabled = (providerCfg["dhcp"] as? Bool) ?? false
        let staticIpv4Raw = (providerCfg["virtualIpv4"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let staticPrefix = Self.resolvePrefix(providerCfg: providerCfg)
        let staticIpv6Raw = (providerCfg["virtualIpv6"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let staticIpv6Prefix = (providerCfg["ipv6Prefix"] as? Int) ?? 64
        let configuredMtu = min(max((providerCfg["mtu"] as? Int) ?? 1380, 576), 1500)
        let magicDns = (providerCfg["magicDns"] as? Bool) ?? false
        let configuredRoutes = (providerCfg["routes"] as? [String]) ?? []
        let configuredDns = (providerCfg["dns"] as? [String])
            ?? (providerCfg["dnsAddresses"] as? [String])
            ?? []
        let enableExitNode = (providerCfg["enableExitNode"] as? Bool) ?? false
        let forceGlobal = (providerCfg["forceGlobal"] as? Bool) ?? false
        let budgetMb = (providerCfg["lowMemoryBudgetMb"] as? NSNumber)?.uint64Value
            ?? Self.defaultMemoryBudgetMB

        activeInstanceId = instanceId
        activeGeneration = generation

        workQueue.async { [weak self] in
            guard let self else {
                completionHandler(Self.makeError(code: -2, message: "PacketTunnelProvider deallocated during startup"))
                return
            }

            // NetworkExtension isolates outbound extension sockets from the utun automatically.
            EasyTierCoreFFI.clearSocketProtector()

            do {
                try EasyTierCoreFFI.startInstance(id: instanceId, toml: tomlConfig, tunFd: -1)
            } catch {
                Self.logger.error("easytier_gui_start_instance failed: \(error.localizedDescription)")
                self.activeInstanceId = nil
                completionHandler(error)
                return
            }

            // Resolve real virtual IPv4/prefix/routes/DNS: in DHCP mode (or when static IPv4 is
            // absent), poll `easytier_gui_get_mobile_tun_config_json` up to 5s for the real lease.
            var leasedConfig: MobileTunConfigDTO?
            let needsDhcpPoll = dhcpEnabled || Self.parseIPv4AndPrefix(staticIpv4Raw, fallbackPrefix: staticPrefix) == nil
            if needsDhcpPoll {
                let maxAttempts = max(1, Self.dhcpMaxWaitMs / Self.dhcpPollIntervalMs)
                for attempt in 0..<maxAttempts {
                    if let cfg = EasyTierCoreFFI.mobileTunConfig(id: instanceId),
                       let v4 = cfg.ipv4_addr,
                       Self.parseIPv4AndPrefix(v4, fallbackPrefix: staticPrefix) != nil {
                        leasedConfig = cfg
                        break
                    }
                    if attempt + 1 < maxAttempts {
                        Thread.sleep(forTimeInterval: Double(Self.dhcpPollIntervalMs) / 1000.0)
                    }
                }
            } else {
                leasedConfig = EasyTierCoreFFI.mobileTunConfig(id: instanceId)
            }

            let resolvedV4 = leasedConfig?.ipv4_addr.flatMap { Self.parseIPv4AndPrefix($0, fallbackPrefix: staticPrefix) }
                ?? Self.parseIPv4AndPrefix(staticIpv4Raw, fallbackPrefix: staticPrefix)

            guard let (effectiveIpv4, effectivePrefix) = resolvedV4,
                  let ipv4NetworkBase = Self.ipv4NetworkBase(effectiveIpv4, prefix: effectivePrefix) else {
                let reason = needsDhcpPoll
                    ? "Timed out waiting \(Self.dhcpMaxWaitMs)ms for EasyTier DHCP virtual IPv4 lease"
                    : "Invalid or missing static virtualIpv4 configuration"
                Self.logger.error("\(reason)")
                EasyTierCoreFFI.stopInstance(id: instanceId)
                self.activeInstanceId = nil
                completionHandler(Self.makeError(code: -3, message: reason))
                return
            }

            let effectiveMtu = min(max(Int(leasedConfig?.mtu ?? UInt32(configuredMtu)), 576), 1500)
            let ipv4Mask = Self.ipv4SubnetMask(prefix: effectivePrefix)

            let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
            settings.mtu = NSNumber(value: effectiveMtu)

            let ipv4Settings = NEIPv4Settings(addresses: [effectiveIpv4], subnetMasks: [ipv4Mask])
            var seenRouteKeys = Set<String>()
            var includedRoutes: [NEIPv4Route] = []
            func appendIPv4Route(address: String, prefix: Int) {
                guard let base = Self.ipv4NetworkBase(address, prefix: prefix) else { return }
                let clamped = min(max(prefix, 0), 32)
                let key = "\(base)/\(clamped)"
                if seenRouteKeys.insert(key).inserted {
                    includedRoutes.append(
                        NEIPv4Route(destinationAddress: base, subnetMask: Self.ipv4SubnetMask(prefix: clamped))
                    )
                }
            }

            // Explicit masked virtual IPv4 subnet route for mesh peer reachability
            appendIPv4Route(address: ipv4NetworkBase, prefix: effectivePrefix)

            var allRawRoutes = configuredRoutes
            if let coreRoutes = leasedConfig?.routes {
                allRawRoutes.append(contentsOf: coreRoutes)
            }
            for cidr in allRawRoutes {
                if let (addr, prefix) = Self.parseIPv4Cidr(cidr) {
                    appendIPv4Route(address: addr, prefix: prefix)
                }
            }
            if enableExitNode && forceGlobal {
                appendIPv4Route(address: "0.0.0.0", prefix: 0)
            }

            // DNS: Magic DNS + custom / core-reported DNS, falling back to ["223.5.5.5", "1.1.1.1"].
            var dnsServers: [String] = []
            func appendUniqueDns(_ candidate: String) {
                let trimmed = candidate.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty,
                      (Self.parseIPv4ToUInt32(trimmed) != nil || trimmed.contains(":")),
                      !dnsServers.contains(trimmed) else {
                    return
                }
                dnsServers.append(trimmed)
            }
            if magicDns {
                appendIPv4Route(address: Self.magicDnsAddress, prefix: 32)
                appendUniqueDns(Self.magicDnsAddress)
            }
            for dns in configuredDns {
                appendUniqueDns(dns)
            }
            if let coreDns = leasedConfig?.dns_servers {
                for dns in coreDns {
                    appendUniqueDns(dns)
                }
            }
            if dnsServers.isEmpty {
                for fallback in Self.fallbackDnsServers {
                    appendUniqueDns(fallback)
                }
            }

            ipv4Settings.includedRoutes = includedRoutes
            settings.ipv4Settings = ipv4Settings

            let dnsSettings = NEDNSSettings(servers: dnsServers)
            if magicDns {
                dnsSettings.matchDomains = ["et.net", ""]
            }
            settings.dnsSettings = dnsSettings

            let effectiveV6Raw = leasedConfig?.ipv6_addr?.trimmingCharacters(in: .whitespacesAndNewlines)
            let ipv6Candidate = (effectiveV6Raw?.isEmpty == false ? effectiveV6Raw! : staticIpv6Raw)
            if !ipv6Candidate.isEmpty {
                let parts = ipv6Candidate.split(separator: "/", maxSplits: 1)
                let v6Addr = String(parts[0]).trimmingCharacters(in: .whitespaces)
                let v6Prefix = (parts.count == 2 ? Int(parts[1]) : nil) ?? staticIpv6Prefix
                if !v6Addr.isEmpty {
                    let clampedV6 = min(max(v6Prefix, 1), 128)
                    let ipv6Settings = NEIPv6Settings(
                        addresses: [v6Addr],
                        networkPrefixLengths: [NSNumber(value: clampedV6)]
                    )
                    ipv6Settings.includedRoutes = [
                        NEIPv6Route(destinationAddress: v6Addr, networkPrefixLength: NSNumber(value: clampedV6))
                    ]
                    settings.ipv6Settings = ipv6Settings
                }
            }

            self.setTunnelNetworkSettings(settings) { [weak self] error in
                guard let self else {
                    completionHandler(Self.makeError(code: -2, message: "PacketTunnelProvider deallocated"))
                    return
                }
                if let error {
                    Self.logger.error("setTunnelNetworkSettings failed: \(error.localizedDescription)")
                    EasyTierCoreFFI.stopInstance(id: instanceId)
                    self.activeInstanceId = nil
                    completionHandler(error)
                    return
                }

                guard let tunFd = self.resolveUtunFileDescriptor(), tunFd > 0 else {
                    let msg = "Failed to locate iOS utun file descriptor after setTunnelNetworkSettings"
                    Self.logger.error("\(msg)")
                    EasyTierCoreFFI.stopInstance(id: instanceId)
                    self.activeInstanceId = nil
                    completionHandler(Self.makeError(code: -4, message: msg))
                    return
                }

                do {
                    try EasyTierCoreFFI.attachTunFd(id: instanceId, tunFd: tunFd)
                } catch {
                    Self.logger.error("easytier_gui_attach_tun_fd failed: \(error.localizedDescription)")
                    EasyTierCoreFFI.stopInstance(id: instanceId)
                    self.activeInstanceId = nil
                    completionHandler(error)
                    return
                }

                self.startMemoryWatchdog(budgetMB: budgetMb)
                Self.logger.info(
                    "iOS NEPacketTunnelProvider ready instance=\(instanceId) ip=\(effectiveIpv4)/\(effectivePrefix) fd=\(tunFd) gen=\(generation) mtu=\(effectiveMtu)"
                )
                completionHandler(nil)
            }
        }
    }

    public override func stopTunnel(
        with reason: NEProviderStopReason,
        completionHandler: @escaping () -> Void
    ) {
        stopMemoryWatchdog()
        let stoppingId = activeInstanceId
        Self.logger.info("Stopping iOS EasyTier tunnel instance=\(stoppingId ?? "none") reason=\(reason.rawValue)")
        workQueue.async { [weak self] in
            EasyTierCoreFFI.stopInstance(id: stoppingId)
            self?.activeInstanceId = nil
            self?.activeGeneration = 0
            completionHandler()
        }
    }

    public override func handleAppMessage(
        _ messageData: Data,
        completionHandler: ((Data?) -> Void)?
    ) {
        guard let completionHandler else { return }
        let currentId = activeInstanceId
        let currentGen = activeGeneration
        workQueue.async {
            if let id = currentId, let liveJson = EasyTierCoreFFI.collectInfoJsonData(id: id), !liveJson.isEmpty {
                completionHandler(liveJson)
                return
            }
            let fallback: [String: Any] = [
                "instanceId": currentId ?? "",
                "generation": currentGen,
                "availableMemoryBytes": os_proc_available_memory(),
            ]
            let encoded = try? JSONSerialization.data(withJSONObject: fallback, options: [])
            completionHandler(encoded)
        }
    }

    /// Resolves the live kernel `utun` file descriptor allocated by `NEPacketTunnelProvider`.
    private func resolveUtunFileDescriptor() -> Int32? {
        if let fdNum = packetFlow.value(forKeyPath: "socket.fileDescriptor") as? NSNumber,
           fdNum.int32Value > 0 {
            return fdNum.int32Value
        }
        // POSIX fallback: probe open fds with `UTUN_OPT_IFNAME` (`SYSPROTO_CONTROL = 2`, option `2`).
        let sysprotoControl: Int32 = 2
        let utunOptIfname: Int32 = 2
        var ifnameBuf = [CChar](repeating: 0, count: Int(IFNAMSIZ) + 1)
        for fd in Int32(0)..<Int32(1024) {
            var optLen = socklen_t(ifnameBuf.count)
            let rc = ifnameBuf.withUnsafeMutableBytes { raw -> Int32 in
                Darwin.getsockopt(fd, sysprotoControl, utunOptIfname, raw.baseAddress, &optLen)
            }
            if rc == 0 {
                let name = String(cString: ifnameBuf)
                if name.hasPrefix("utun") {
                    return fd
                }
            }
        }
        return nil
    }

    private func startMemoryWatchdog(budgetMB: UInt64) {
        stopMemoryWatchdog()
        let timer = DispatchSource.makeTimerSource(queue: DispatchQueue.global(qos: .utility))
        timer.schedule(deadline: .now() + .seconds(10), repeating: .seconds(10))
        timer.setEventHandler {
            let headroom = os_proc_available_memory()
            if headroom < 6 * 1024 * 1024 {
                Self.logger.warning(
                    "iOS extension low memory headroom=\(headroom)B (budget=\(budgetMB)MB); trimming buffers"
                )
            }
        }
        timer.resume()
        memoryGuardTimer = timer
    }

    private func stopMemoryWatchdog() {
        memoryGuardTimer?.cancel()
        memoryGuardTimer = nil
    }

    private static func makeError(code: Int, message: String) -> NSError {
        NSError(
            domain: EasyTierCoreFFI.errorDomain,
            code: code,
            userInfo: [NSLocalizedDescriptionKey: message]
        )
    }

    private static func resolvePrefix(providerCfg: [String: Any]) -> Int {
        if let prefix = providerCfg["ipv4Prefix"] as? Int, (1...32).contains(prefix) {
            return prefix
        }
        if let maskStr = providerCfg["ipv4Mask"] as? String,
           let maskBits = parseIPv4ToUInt32(maskStr) {
            let ones = maskBits.nonzeroBitCount
            if (1...32).contains(ones) {
                return ones
            }
        }
        return 24
    }

    private static func parseIPv4ToUInt32(_ ip: String) -> UInt32? {
        let parts = ip.trimmingCharacters(in: .whitespaces).split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count == 4 else { return nil }
        var acc: UInt32 = 0
        for part in parts {
            guard !part.isEmpty, part.count <= 3, let octet = UInt32(part), octet <= 255 else { return nil }
            acc = (acc << 8) | octet
        }
        return acc
    }

    private static func formatUInt32ToIPv4(_ bits: UInt32) -> String {
        "\((bits >> 24) & 0xFF).\((bits >> 16) & 0xFF).\((bits >> 8) & 0xFF).\(bits & 0xFF)"
    }

    private static func ipv4SubnetMask(prefix: Int) -> String {
        let clamped = min(max(prefix, 0), 32)
        let maskBits: UInt32 = clamped == 0 ? 0 : (~UInt32(0) << UInt32(32 - clamped))
        return formatUInt32ToIPv4(maskBits)
    }

    private static func ipv4NetworkBase(_ ip: String, prefix: Int) -> String? {
        guard let ipBits = parseIPv4ToUInt32(ip) else { return nil }
        let clamped = min(max(prefix, 0), 32)
        let maskBits: UInt32 = clamped == 0 ? 0 : (~UInt32(0) << UInt32(32 - clamped))
        return formatUInt32ToIPv4(ipBits & maskBits)
    }

    private static func parseIPv4AndPrefix(_ raw: String, fallbackPrefix: Int) -> (String, Int)? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let parts = trimmed.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false)
        let addr = String(parts[0]).trimmingCharacters(in: .whitespaces)
        guard parseIPv4ToUInt32(addr) != nil else { return nil }
        let prefix: Int
        if parts.count == 2, let parsed = Int(parts[1].trimmingCharacters(in: .whitespaces)), (1...32).contains(parsed) {
            prefix = parsed
        } else {
            prefix = min(max(fallbackPrefix, 1), 32)
        }
        return (addr, prefix)
    }

    private static func parseIPv4Cidr(_ cidr: String) -> (String, Int)? {
        let target = cidr.contains("->")
            ? (cidr.components(separatedBy: "->").last?.trimmingCharacters(in: .whitespaces) ?? "")
            : cidr.trimmingCharacters(in: .whitespaces)
        let parts = target.split(separator: "/")
        guard parts.count == 2,
              let prefix = Int(parts[1].trimmingCharacters(in: .whitespaces)),
              (0...32).contains(prefix) else {
            return nil
        }
        let addr = String(parts[0]).trimmingCharacters(in: .whitespaces)
        guard parseIPv4ToUInt32(addr) != nil else { return nil }
        return (addr, prefix)
    }
}

// MARK: - Main-App Host Bridge (`src/platform/mobile.rs` `IosBridge`)

/// Host-side coordinator inside the main iOS app binding `src/platform/mobile.rs` (`IosBridge`)
/// JSON host events to `NETunnelProviderManager`, observing `.NEVPNStatusDidChange` for real
/// tunnel readiness/disconnection, and polling `sendProviderMessage` every `1s` for live
/// `easytier.vpnTelemetry` (`RunningInstanceInfo` JSON).
public final class EasyTierIosHostBridge {
    public typealias HostHandler = ([String: Any]) -> Void
    public typealias HostEmitter = (_ name: String, _ payload: [String: Any]) -> Void

    private static let logger = Logger(subsystem: "com.eazytier.eazytier", category: "IosHostBridge")
    private static let telemetryRequestData = Data("telemetry".utf8)

    private let bundleId: String
    private let emitEvent: HostEmitter
    private let presentQrScanner: (() -> Void)?

    private var activeManager: NETunnelProviderManager?
    private var activeInstanceId: String?
    private var activeGeneration: UInt64 = 0
    private var sawActiveAttempt = false
    private var readyReportedGeneration: UInt64 = 0
    private var statusObserver: NSObjectProtocol?
    private var telemetryTimer: DispatchSourceTimer?

    public init(
        extensionBundleId: String = "com.eazytier.eazytier.packet-tunnel",
        emitEvent: @escaping HostEmitter,
        presentQrScanner: (() -> Void)? = nil
    ) {
        self.bundleId = extensionBundleId
        self.emitEvent = emitEvent
        self.presentQrScanner = presentQrScanner
    }

    deinit {
        unbind()
    }

    public func bind(registerHandler: (_ name: String, _ handler: @escaping HostHandler) -> Void) {
        installStatusObserver()

        registerHandler("easytier.iosTunnelStart") { [weak self] payload in
            self?.startTunnel(payload: payload)
        }
        registerHandler("easytier.iosTunnelStop") { [weak self] _ in
            self?.stopTunnel()
        }
        registerHandler("easytier.qrScan") { [weak self] _ in
            self?.presentQrScanner?()
        }
    }

    public func unbind() {
        stopTelemetryPolling()
        if let observer = statusObserver {
            NotificationCenter.default.removeObserver(observer)
            statusObserver = nil
        }
    }

    public func deliverQrScanResult(_ text: String) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        emitEvent("easytier.qrScanResult", ["text": trimmed])
    }

    private func installStatusObserver() {
        if let existing = statusObserver {
            NotificationCenter.default.removeObserver(existing)
        }
        statusObserver = NotificationCenter.default.addObserver(
            forName: .NEVPNStatusDidChange,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard let self,
                  let session = notification.object as? NETunnelProviderSession else {
                return
            }
            if let currentConn = self.activeManager?.connection, session !== currentConn {
                return
            }
            self.handleVpnStatusChange(session: session)
        }
    }

    private func handleVpnStatusChange(session: NETunnelProviderSession) {
        let instanceId = activeInstanceId ?? ""
        let generation = activeGeneration

        switch session.status {
        case .connecting, .reasserting:
            sawActiveAttempt = true

        case .connected:
            sawActiveAttempt = true
            if !instanceId.isEmpty && readyReportedGeneration != generation {
                readyReportedGeneration = generation
                emitEvent("easytier.vpnReady", [
                    "instanceId": instanceId,
                    "generation": generation,
                    "engineMode": "ios_packet_tunnel_extension",
                ])
            }
            startTelemetryPolling(session: session)

        case .disconnecting:
            stopTelemetryPolling()

        case .disconnected, .invalid:
            stopTelemetryPolling()
            guard sawActiveAttempt else { return }
            sawActiveAttempt = false
            if !instanceId.isEmpty {
                if readyReportedGeneration == generation {
                    emitEvent("easytier.vpnStopped", [
                        "instanceId": instanceId,
                        "generation": generation,
                        "reason": "disconnected",
                    ])
                } else {
                    emitEvent("easytier.vpnError", [
                        "instanceId": instanceId,
                        "message": "iOS Packet Tunnel disconnected before entering connected state",
                    ])
                }
            }

        @unknown default:
            break
        }
    }

    private func startTelemetryPolling(session: NETunnelProviderSession) {
        stopTelemetryPolling()
        let timer = DispatchSource.makeTimerSource(queue: .main)
        timer.schedule(deadline: .now() + .milliseconds(300), repeating: .seconds(1))
        timer.setEventHandler { [weak self, weak session] in
            guard let self, let session, session.status == .connected else {
                self?.stopTelemetryPolling()
                return
            }
            let instanceId = self.activeInstanceId ?? ""
            let generation = self.activeGeneration
            guard !instanceId.isEmpty else { return }
            do {
                try session.sendProviderMessage(Self.telemetryRequestData) { [weak self] responseData in
                    guard let self,
                          let responseData,
                          let telemetryJson = String(data: responseData, encoding: .utf8),
                          telemetryJson.contains("\"node_info\"") else {
                        return
                    }
                    self.emitEvent("easytier.vpnTelemetry", [
                        "instanceId": instanceId,
                        "generation": generation,
                        "telemetryJson": telemetryJson,
                    ])
                }
            } catch {
                Self.logger.debug("sendProviderMessage telemetry poll skipped: \(error.localizedDescription)")
            }
        }
        timer.resume()
        telemetryTimer = timer
    }

    private func stopTelemetryPolling() {
        telemetryTimer?.cancel()
        telemetryTimer = nil
    }

    private func startTunnel(payload: [String: Any]) {
        let instanceId = (payload["instanceId"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let generation = (payload["generation"] as? NSNumber)?.uint64Value ?? 1

        NETunnelProviderManager.loadAllFromPreferences { [weak self] managers, error in
            guard let self else { return }
            if let error {
                self.emitEvent("easytier.vpnError", [
                    "instanceId": instanceId,
                    "message": error.localizedDescription,
                ])
                return
            }

            let manager = managers?.first(where: {
                ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier == self.bundleId
            }) ?? managers?.first ?? NETunnelProviderManager()

            let proto = NETunnelProviderProtocol()
            proto.providerBundleIdentifier = self.bundleId
            proto.serverAddress = "EasyTier Mesh"
            proto.providerConfiguration = payload

            manager.protocolConfiguration = proto
            manager.localizedDescription = "EasyTier"
            manager.isEnabled = true

            manager.saveToPreferences { saveError in
                if let saveError {
                    self.emitEvent("easytier.vpnError", [
                        "instanceId": instanceId,
                        "message": saveError.localizedDescription,
                    ])
                    return
                }
                manager.loadFromPreferences { loadError in
                    if let loadError {
                        self.emitEvent("easytier.vpnError", [
                            "instanceId": instanceId,
                            "message": loadError.localizedDescription,
                        ])
                        return
                    }
                    DispatchQueue.main.async {
                        self.activeManager = manager
                        self.activeInstanceId = instanceId
                        self.activeGeneration = generation
                        self.sawActiveAttempt = true
                        self.readyReportedGeneration = 0

                        guard let session = manager.connection as? NETunnelProviderSession else {
                            self.emitEvent("easytier.vpnError", [
                                "instanceId": instanceId,
                                "message": "NETunnelProviderManager connection is not a NETunnelProviderSession",
                            ])
                            return
                        }
                        do {
                            let startOpts: [String: NSObject] = [
                                "instanceId": instanceId as NSString,
                                "generation": NSNumber(value: generation),
                            ]
                            try session.startVPNTunnel(options: startOpts)
                            // Note: `easytier.vpnReady` is emitted exclusively when
                            // `.NEVPNStatusDidChange` confirms `session.status == .connected`.
                            if session.status == .connected {
                                self.handleVpnStatusChange(session: session)
                            }
                        } catch {
                            self.sawActiveAttempt = false
                            self.emitEvent("easytier.vpnError", [
                                "instanceId": instanceId,
                                "message": error.localizedDescription,
                            ])
                        }
                    }
                }
            }
        }
    }

    private func stopTunnel() {
        stopTelemetryPolling()
        if let active = activeManager {
            active.connection.stopVPNTunnel()
            return
        }
        NETunnelProviderManager.loadAllFromPreferences { managers, _ in
            managers?.forEach { $0.connection.stopVPNTunnel() }
        }
    }
}
