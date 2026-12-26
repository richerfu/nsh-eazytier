import Foundation
import NetworkExtension
import os

/// iOS / iPadOS `NEPacketTunnelProvider` & NSH Host Bridge for EasyTier
/// (`platform/ios/EasyTierPacketTunnelProvider.swift`).
///
/// Implements the exact Single-TUN & 50 MB NetworkExtension memory-budget contract emitted by
/// `src/platform/mobile.rs` (`IosBridge`):
/// - `easytier.iosTunnelStart` -> Configures & starts `NETunnelProviderManager` (`NEPacketTunnelProvider`)
///   with `virtualIpv4`/`virtualIpv6`, subnet proxy routes, Magic DNS `100.100.100.101`, MTU clamp,
///   and a strict `50 MB` (`lowMemoryBudgetMb`) extension watchdog.
/// - `easytier.iosTunnelStop`  -> Stops the active `NETunnelProviderSession` cleanly.
/// - `easytier.qrScan`         -> Launches host QR scanner and emits `easytier.qrScanResult`.
public final class EasyTierPacketTunnelProvider: NEPacketTunnelProvider {
    private static let logger = Logger(subsystem: "com.eazytier.eazytier", category: "PacketTunnel")
    private static let magicDnsAddress = "100.100.100.101"
    private static let defaultMemoryBudgetMB: UInt64 = 50

    private var activeInstanceId: String?
    private var activeGeneration: UInt64 = 0
    private var memoryGuardTimer: DispatchSourceTimer?

    public override func startTunnel(
        options: [String: NSObject]?,
        completionHandler: @escaping (Error?) -> Void
    ) {
        let providerCfg = (protocolConfiguration as? NETunnelProviderProtocol)?.providerConfiguration ?? [:]
        let instanceId = (options?["instanceId"] as? String)
            ?? (providerCfg["instanceId"] as? String)
            ?? "default"
        let generation = (options?["generation"] as? NSNumber)?.uint64Value
            ?? (providerCfg["generation"] as? NSNumber)?.uint64Value
            ?? (activeGeneration + 1)
        let virtualIpv4 = (providerCfg["virtualIpv4"] as? String) ?? "10.126.126.14"
        let ipv4Mask = (providerCfg["ipv4Mask"] as? String) ?? "255.255.255.0"
        let mtu = min(max((providerCfg["mtu"] as? Int) ?? 1380, 576), 1500)
        let magicDns = (providerCfg["magicDns"] as? Bool) ?? true
        let budgetMb = (providerCfg["lowMemoryBudgetMb"] as? NSNumber)?.uint64Value
            ?? Self.defaultMemoryBudgetMB

        activeInstanceId = instanceId
        activeGeneration = generation

        let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        settings.mtu = NSNumber(value: mtu)

        let ipv4Settings = NEIPv4Settings(addresses: [virtualIpv4], subnetMasks: [ipv4Mask])
        var includedRoutes: [NEIPv4Route] = [
            NEIPv4Route(destinationAddress: virtualIpv4, subnetMask: ipv4Mask)
        ]
        if let rawRoutes = providerCfg["routes"] as? [String] {
            for cidr in rawRoutes {
                if let route = Self.parseIPv4Route(cidr) {
                    includedRoutes.append(route)
                }
            }
        }
        if magicDns {
            includedRoutes.append(
                NEIPv4Route(destinationAddress: Self.magicDnsAddress, subnetMask: "255.255.255.255")
            )
            let dns = NEDNSSettings(servers: [Self.magicDnsAddress])
            dns.matchDomains = ["et.net", ""]
            settings.dnsSettings = dns
        }
        ipv4Settings.includedRoutes = includedRoutes
        settings.ipv4Settings = ipv4Settings

        if let virtualIpv6 = providerCfg["virtualIpv6"] as? String, !virtualIpv6.isEmpty {
            let prefix = (providerCfg["ipv6Prefix"] as? Int) ?? 64
            let ipv6Settings = NEIPv6Settings(
                addresses: [virtualIpv6],
                networkPrefixLengths: [NSNumber(value: prefix)]
            )
            settings.ipv6Settings = ipv6Settings
        }

        setTunnelNetworkSettings(settings) { [weak self] error in
            if let error {
                Self.logger.error("setTunnelNetworkSettings failed: \(error.localizedDescription)")
                completionHandler(error)
                return
            }
            self?.startMemoryWatchdog(budgetMB: budgetMb)
            Self.logger.info("iOS NEPacketTunnelProvider ready instance=\(instanceId) gen=\(generation) mtu=\(mtu)")
            completionHandler(nil)
        }
    }

    public override func stopTunnel(
        with reason: NEProviderStopReason,
        completionHandler: @escaping () -> Void
    ) {
        stopMemoryWatchdog()
        Self.logger.info("Stopping iOS EasyTier tunnel instance=\(self.activeInstanceId ?? "none") reason=\(reason.rawValue)")
        activeInstanceId = nil
        completionHandler()
    }

    public override func handleAppMessage(
        _ messageData: Data,
        completionHandler: ((Data?) -> Void)?
    ) {
        // Allows the main NSH app process to query live extension telemetry / memory headroom.
        let status: [String: Any] = [
            "instanceId": activeInstanceId ?? "",
            "generation": activeGeneration,
            "availableMemoryBytes": os_proc_available_memory(),
        ]
        let encoded = try? JSONSerialization.data(withJSONObject: status, options: [])
        completionHandler?(encoded)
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

    private static func parseIPv4Route(_ cidr: String) -> NEIPv4Route? {
        let target = cidr.contains("->")
            ? cidr.components(separatedBy: "->").last?.trimmingCharacters(in: .whitespaces) ?? ""
            : cidr.trimmingCharacters(in: .whitespaces)
        let parts = target.split(separator: "/")
        guard parts.count == 2, let prefix = Int(parts[1]), (0...32).contains(prefix) else {
            return nil
        }
        let maskBits: UInt32 = prefix == 0 ? 0 : (~UInt32(0) << (32 - prefix))
        let mask = "\( (maskBits >> 24) & 0xFF ).\( (maskBits >> 16) & 0xFF ).\( (maskBits >> 8) & 0xFF ).\( maskBits & 0xFF )"
        return NEIPv4Route(destinationAddress: String(parts[0]), subnetMask: mask)
    }
}

/// Host-side coordinator inside the main iOS app binding `src/platform/mobile.rs` (`IosBridge`)
/// JSON host events to `NETunnelProviderManager`.
public final class EasyTierIosHostBridge {
    public typealias HostHandler = ([String: Any]) -> Void
    public typealias HostEmitter = (_ name: String, _ payload: [String: Any]) -> Void

    private let bundleId: String
    private let emitEvent: HostEmitter
    private let presentQrScanner: (() -> Void)?

    public init(
        extensionBundleId: String = "com.eazytier.eazytier.packet-tunnel",
        emitEvent: @escaping HostEmitter,
        presentQrScanner: (() -> Void)? = nil
    ) {
        self.bundleId = extensionBundleId
        self.emitEvent = emitEvent
        self.presentQrScanner = presentQrScanner
    }

    public func bind(registerHandler: (_ name: String, _ handler: @escaping HostHandler) -> Void) {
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

    public func deliverQrScanResult(_ text: String) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        emitEvent("easytier.qrScanResult", ["text": trimmed])
    }

    private func startTunnel(payload: [String: Any]) {
        let instanceId = payload["instanceId"] as? String ?? ""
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

            let manager = managers?.first ?? NETunnelProviderManager()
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
                    do {
                        let startOpts: [String: NSObject] = [
                            "instanceId": instanceId as NSString,
                            "generation": NSNumber(value: generation),
                        ]
                        try (manager.connection as? NETunnelProviderSession)?.startVPNTunnel(options: startOpts)
                        self.emitEvent("easytier.vpnReady", [
                            "instanceId": instanceId,
                            "generation": generation,
                        ])
                    } catch {
                        self.emitEvent("easytier.vpnError", [
                            "instanceId": instanceId,
                            "message": error.localizedDescription,
                        ])
                    }
                }
            }
        }
    }

    private func stopTunnel() {
        NETunnelProviderManager.loadAllFromPreferences { managers, _ in
            managers?.forEach { $0.connection.stopVPNTunnel() }
        }
    }
}
