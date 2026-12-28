package com.eazytier.eazytier

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.system.Os
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

/**
 * Android native VPN Service & NSH Host Bridge for EasyTier (`platform/android/EasyTierVpnService.kt`).
 *
 * Implements the exact JSON host channel emitted by `src/platform/mobile.rs` (`AndroidBridge`):
 * - `easytier.androidVpnStart`  -> Requests `VpnService.prepare()`, establishes `VpnService.Builder`
 *   TUN interface using the real configured/DHCP-leased IPv4/IPv6 + explicit masked subnet route +
 *   advertised proxy routes + Magic DNS (`100.100.100.101`) / custom / fallback DNS (`223.5.5.5`,
 *   `8.8.8.8`) + App Split Tunneling (`addDisallowedApplication` / `addAllowedApplication`),
 *   starts foreground service with `FOREGROUND_SERVICE_TYPE_SPECIAL_USE` on Android 14+ (API 34+),
 *   and hands `tunFd` to EasyTier core via `easytier.vpnReady`.
 * - `easytier.androidVpnStop`   -> Tears down the matching instance cleanly and emits `easytier.vpnStopped`.
 * - `easytier.androidQuickTile` -> Syncs live status to `EasyTierQuickTileService`.
 * - `easytier.qrScan`           -> Triggers host camera scanner and emits `easytier.qrScanResult`.
 */
class EasyTierVpnService : VpnService() {

    companion object {
        private const val TAG = "EasyTierVpnService"
        private const val CHANNEL_ID = "easytier_vpn_tunnel"
        private const val NOTIFICATION_ID = 27202
        private const val MAGIC_DNS_IP = "100.100.100.101"
        private const val FALLBACK_DNS_PRIMARY = "223.5.5.5"
        private const val FALLBACK_DNS_SECONDARY = "8.8.8.8"

        const val ACTION_START = "com.eazytier.eazytier.ACTION_VPN_START"
        const val ACTION_STOP = "com.eazytier.eazytier.ACTION_VPN_STOP"
        const val EXTRA_PAYLOAD_JSON = "payload_json"

        @Volatile
        var lastTileSummary: String = "EasyTier · Disconnected"

        @Volatile
        var activeInstanceCount: Int = 0

        internal fun parseIpv4ToUInt32(ip: String): Long? {
            val parts = ip.trim().split(".")
            if (parts.size != 4) return null
            var acc = 0L
            for (part in parts) {
                if (part.isEmpty() || part.length > 3) return null
                val octet = part.toIntOrNull() ?: return null
                if (octet !in 0..255) return null
                acc = (acc shl 8) or octet.toLong()
            }
            return acc
        }

        internal fun formatUInt32ToIpv4(bits: Long): String {
            val b0 = (bits ushr 24) and 0xFF
            val b1 = (bits ushr 16) and 0xFF
            val b2 = (bits ushr 8) and 0xFF
            val b3 = bits and 0xFF
            return "$b0.$b1.$b2.$b3"
        }

        internal fun computeIpv4NetworkBase(ip: String, prefix: Int): String? {
            val ipBits = parseIpv4ToUInt32(ip) ?: return null
            val clamped = prefix.coerceIn(0, 32)
            val mask = if (clamped == 0) 0L else (0xFFFFFFFFL shl (32 - clamped)) and 0xFFFFFFFFL
            return formatUInt32ToIpv4(ipBits and mask)
        }

        internal fun parseIpv4AddressAndPrefix(raw: String, fallbackPrefix: Int): Pair<String, Int>? {
            val trimmed = raw.trim()
            if (trimmed.isEmpty()) return null
            val slashIdx = trimmed.indexOf('/')
            val addr = if (slashIdx >= 0) trimmed.substring(0, slashIdx).trim() else trimmed
            if (parseIpv4ToUInt32(addr) == null) return null
            val prefix = if (slashIdx >= 0) {
                trimmed.substring(slashIdx + 1).trim().toIntOrNull() ?: fallbackPrefix
            } else {
                fallbackPrefix
            }
            return addr to prefix.coerceIn(1, 32)
        }

        internal fun isValidDnsAddress(addr: String): Boolean {
            val trimmed = addr.trim()
            if (trimmed.isEmpty()) return false
            if (parseIpv4ToUInt32(trimmed) != null) return true
            return trimmed.contains(":") && !trimmed.contains(" ") && !trimmed.contains("/")
        }
    }

    private data class ActiveTunnel(
        val instanceId: String,
        val generation: Long,
        val pfd: ParcelFileDescriptor
    )

    private val tunnels = ConcurrentHashMap<String, ActiveTunnel>()
    private val latestGeneration = AtomicLong(0)

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action ?: return START_NOT_STICKY
        val rawJson = intent.getStringExtra(EXTRA_PAYLOAD_JSON) ?: "{}"
        val payload = runCatching { JSONObject(rawJson) }.getOrElse { JSONObject() }

        when (action) {
            ACTION_START -> handleStart(payload)
            ACTION_STOP -> handleStop(payload)
        }
        return START_STICKY
    }

    override fun onRevoke() {
        Log.w(TAG, "System revoked Android VPN permission; tearing down all tunnels")
        teardownAll("system_revoked")
        super.onRevoke()
    }

    override fun onDestroy() {
        teardownAll("service_destroyed")
        super.onDestroy()
    }

    private fun handleStart(payload: JSONObject) {
        val instanceId = payload.optString("instanceId", "").trim()
        if (instanceId.isEmpty()) {
            EasyTierAndroidHostBridge.emitVpnError(null, "Missing instanceId in androidVpnStart")
            return
        }
        val generation = payload.optLong("generation", latestGeneration.incrementAndGet())
        if (generation < latestGeneration.get()) {
            Log.w(TAG, "Ignoring stale androidVpnStart gen=$generation")
            return
        }
        latestGeneration.set(generation)

        val rawIpv4 = payload.optString("virtualIpv4", "").trim()
        val requestedPrefix = payload.optInt("ipv4Prefix", 24)
        val parsedIpv4 = parseIpv4AddressAndPrefix(rawIpv4, requestedPrefix)
        if (parsedIpv4 == null) {
            val msg = if (rawIpv4.isEmpty()) {
                "Missing virtualIpv4 in androidVpnStart; a DHCP lease or static IPv4 is required before creating TUN"
            } else {
                "Invalid virtualIpv4 '$rawIpv4' in androidVpnStart"
            }
            Log.e(TAG, msg)
            EasyTierAndroidHostBridge.emitVpnError(instanceId, msg)
            return
        }
        val (ipv4, ipv4Prefix) = parsedIpv4
        val ipv4NetworkBase = computeIpv4NetworkBase(ipv4, ipv4Prefix)
            ?: run {
                EasyTierAndroidHostBridge.emitVpnError(
                    instanceId,
                    "Failed to compute subnet base for $ipv4/$ipv4Prefix"
                )
                return
            }

        try {
            ensureForegroundNotification("EasyTier Tunnel Active")
            val builder = Builder()
                .setSession("EasyTier ($instanceId)")
                .setMtu(payload.optInt("mtu", 1380).coerceIn(576, 1500))

            builder.addAddress(ipv4, ipv4Prefix)

            // Explicitly route the virtual IPv4 subnet into tun0: on Android, addAddress()
            // alone does NOT install a subnet route for peer traffic.
            val installedRoutes = LinkedHashSet<String>()
            fun addUniqueIpv4Route(baseAddr: String, prefix: Int) {
                val masked = computeIpv4NetworkBase(baseAddr, prefix) ?: return
                val clamped = prefix.coerceIn(0, 32)
                val key = "$masked/$clamped"
                if (installedRoutes.add(key)) {
                    runCatching { builder.addRoute(masked, clamped) }
                        .onFailure { Log.w(TAG, "Failed to add IPv4 route $key", it) }
                }
            }
            fun addUniqueIpv6Route(addr: String, prefix: Int) {
                val trimmed = addr.trim()
                val clamped = prefix.coerceIn(0, 128)
                val key = "$trimmed/$clamped"
                if (trimmed.isNotEmpty() && installedRoutes.add(key)) {
                    runCatching { builder.addRoute(trimmed, clamped) }
                        .onFailure { Log.w(TAG, "Failed to add IPv6 route $key", it) }
                }
            }

            addUniqueIpv4Route(ipv4NetworkBase, ipv4Prefix)

            val rawIpv6 = payload.optString("virtualIpv6", "").trim()
            if (rawIpv6.isNotEmpty()) {
                val slashIdx = rawIpv6.indexOf('/')
                val ipv6Addr = if (slashIdx >= 0) rawIpv6.substring(0, slashIdx).trim() else rawIpv6
                val ipv6Prefix = if (slashIdx >= 0) {
                    rawIpv6.substring(slashIdx + 1).trim().toIntOrNull()
                        ?: payload.optInt("ipv6Prefix", 64)
                } else {
                    payload.optInt("ipv6Prefix", 64)
                }.coerceIn(1, 128)
                if (ipv6Addr.isNotEmpty()) {
                    builder.addAddress(ipv6Addr, ipv6Prefix)
                    addUniqueIpv6Route(ipv6Addr, ipv6Prefix)
                }
            }

            // Install advertised subnet routes (supports both CIDR and "real->mapped" syntax)
            val routes = payload.optJSONArray("routes")
            if (routes != null) {
                for (i in 0 until routes.length()) {
                    val rawEntry = routes.optString(i, "").trim()
                    if (rawEntry.isEmpty()) continue
                    val target = if (rawEntry.contains("->")) {
                        rawEntry.substringAfterLast("->").trim()
                    } else {
                        rawEntry
                    }
                    val parts = target.split("/")
                    if (parts.size == 2) {
                        val addr = parts[0].trim()
                        val prefix = parts[1].trim().toIntOrNull() ?: continue
                        if (addr.contains(":")) {
                            addUniqueIpv6Route(addr, prefix)
                        } else {
                            addUniqueIpv4Route(addr, prefix)
                        }
                    }
                }
            }

            if (payload.optBoolean("enableExitNode", false) &&
                payload.optBoolean("forceGlobal", false)
            ) {
                addUniqueIpv4Route("0.0.0.0", 0)
            }

            // DNS configuration: Magic DNS + custom `dns`/`dnsAddresses`, with fallback DNS
            // (`223.5.5.5`, `8.8.8.8`) when custom DNS is empty and Magic DNS is disabled.
            val magicDns = payload.optBoolean("magicDns", false)
            val dnsServers = LinkedHashSet<String>()
            if (magicDns) {
                addUniqueIpv4Route(MAGIC_DNS_IP, 32)
                dnsServers.add(MAGIC_DNS_IP)
            }
            val customDns = payload.optJSONArray("dns") ?: payload.optJSONArray("dnsAddresses")
            if (customDns != null) {
                for (i in 0 until customDns.length()) {
                    val dns = customDns.optString(i, "").trim()
                    if (isValidDnsAddress(dns)) {
                        dnsServers.add(dns)
                    }
                }
            }
            if (dnsServers.isEmpty() && !magicDns) {
                dnsServers.add(FALLBACK_DNS_PRIMARY)
                dnsServers.add(FALLBACK_DNS_SECONDARY)
            }
            for (dns in dnsServers) {
                runCatching { builder.addDnsServer(dns) }
                    .onFailure { Log.w(TAG, "Failed to add DNS server $dns", it) }
            }

            // App Split Tunneling (`off` | `disallow` | `allow`)
            val splitMode = payload.optString("splitMode", "off")
            val packages = payload.optJSONArray("packages") ?: JSONArray()
            when (splitMode) {
                "allow" -> {
                    for (i in 0 until packages.length()) {
                        val pkg = packages.optString(i, "").trim()
                        if (pkg.isNotEmpty() && pkg != packageName) {
                            runCatching { builder.addAllowedApplication(pkg) }
                        }
                    }
                }
                else -> {
                    // Always bypass self to prevent EasyTier control socket routing loops
                    runCatching { builder.addDisallowedApplication(packageName) }
                    if (splitMode == "disallow") {
                        for (i in 0 until packages.length()) {
                            val pkg = packages.optString(i, "").trim()
                            if (pkg.isNotEmpty()) {
                                runCatching { builder.addDisallowedApplication(pkg) }
                            }
                        }
                    }
                }
            }

            // Close prior fd for this instance if restarting
            tunnels.remove(instanceId)?.pfd?.close()

            val tunPfd = builder.establish()
                ?: throw IllegalStateException("VpnService.Builder.establish() returned null (consent required)")

            tunnels[instanceId] = ActiveTunnel(instanceId, generation, tunPfd)
            activeInstanceCount = tunnels.size
            lastTileSummary = "EasyTier · Connected ($activeInstanceCount)"

            Log.i(
                TAG,
                "Android TUN established instance=$instanceId ip=$ipv4/$ipv4Prefix subnet=$ipv4NetworkBase/$ipv4Prefix fd=${tunPfd.fd} gen=$generation dns=$dnsServers"
            )
            EasyTierAndroidHostBridge.emitVpnReady(instanceId, generation, tunPfd.fd, ipv4)
        } catch (t: Throwable) {
            Log.e(TAG, "Failed to establish Android VPN tunnel", t)
            EasyTierAndroidHostBridge.emitVpnError(instanceId, t.message ?: t.toString())
        }
    }

    private fun handleStop(payload: JSONObject) {
        val instanceId = payload.optString("instanceId", "").trim()
        if (instanceId.isEmpty()) {
            teardownAll("stop_all")
            return
        }
        val removed = tunnels.remove(instanceId)
        removed?.pfd?.close()
        activeInstanceCount = tunnels.size
        EasyTierAndroidHostBridge.emitVpnStopped(
            instanceId = instanceId,
            generation = removed?.generation ?: payload.optLong("generation", latestGeneration.get()),
            reason = "stopped"
        )
        if (tunnels.isEmpty()) {
            lastTileSummary = "EasyTier · Disconnected"
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun teardownAll(reason: String) {
        val snapshot = tunnels.values.toList()
        tunnels.clear()
        snapshot.forEach { tunnel ->
            runCatching { tunnel.pfd.close() }
            EasyTierAndroidHostBridge.emitVpnStopped(
                instanceId = tunnel.instanceId,
                generation = tunnel.generation,
                reason = reason
            )
        }
        activeInstanceCount = 0
        lastTileSummary = "EasyTier · Disconnected"
        Log.i(TAG, "Tore down all Android VPN tunnels ($reason)")
    }

    private fun ensureForegroundNotification(contentText: String) {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                CHANNEL_ID,
                "EasyTier VPN",
                NotificationManager.IMPORTANCE_LOW
            )
            nm.createNotificationChannel(ch)
        }
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        val notification = builder
            .setContentTitle("EasyTier")
            .setContentText(contentText)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }
}

/**
 * Android Quick Settings Tile synchronized with `easytier.androidQuickTile`.
 */
class EasyTierQuickTileService : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        qsTile?.apply {
            state = if (EasyTierVpnService.activeInstanceCount > 0) {
                Tile.STATE_ACTIVE
            } else {
                Tile.STATE_INACTIVE
            }
            label = EasyTierVpnService.lastTileSummary
            updateTile()
        }
    }

    override fun onClick() {
        super.onClick()
        val launch = packageManager.getLaunchIntentForPackage(packageName)
        if (launch != null) {
            launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                val pi = PendingIntent.getActivity(
                    this,
                    0,
                    launch,
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                )
                startActivityAndCollapse(pi)
            } else {
                @Suppress("DEPRECATION")
                startActivityAndCollapse(launch)
            }
        }
    }
}

/**
 * Host channel coordinator registering `src/platform/mobile.rs` (`AndroidBridge`) events.
 */
object EasyTierAndroidHostBridge {
    private const val TAG = "EasyTierAndroidBridge"
    private var eventEmitter: ((name: String, payload: JSONObject) -> Unit)? = null

    fun bind(
        context: Context,
        registerHandler: (name: String, handler: (JSONObject) -> Unit) -> Unit,
        emitEvent: (name: String, payload: JSONObject) -> Unit,
        launchQrScanner: (() -> Unit)? = null
    ) {
        eventEmitter = emitEvent

        // Ensure Rust `ProfileStorage` writes into Android's app-private sandbox directory
        // (APK processes do not populate $HOME, so `dirs::data_dir()` would otherwise fail).
        runCatching {
            val dataDir = File(context.filesDir, "easytier-gui")
            dataDir.mkdirs()
            Os.setenv("EASYTIER_DATA_DIR", dataDir.absolutePath, true)
        }.onFailure { err ->
            Log.w(TAG, "Failed to export EASYTIER_DATA_DIR for Android sandbox storage", err)
        }

        registerHandler("easytier.androidVpnStart") { payload ->
            val prepareIntent = VpnService.prepare(context)
            if (prepareIntent != null) {
                prepareIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                context.startActivity(prepareIntent)
                emitVpnError(
                    payload.optString("instanceId", ""),
                    "VPN permission requested; please confirm and retry"
                )
                return@registerHandler
            }
            val intent = Intent(context, EasyTierVpnService::class.java).apply {
                action = EasyTierVpnService.ACTION_START
                putExtra(EasyTierVpnService.EXTRA_PAYLOAD_JSON, payload.toString())
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        registerHandler("easytier.androidVpnStop") { payload ->
            val intent = Intent(context, EasyTierVpnService::class.java).apply {
                action = EasyTierVpnService.ACTION_STOP
                putExtra(EasyTierVpnService.EXTRA_PAYLOAD_JSON, payload.toString())
            }
            context.startService(intent)
        }

        registerHandler("easytier.androidQuickTile") { payload ->
            val count = payload.optInt("activeCount", 0)
            val label = payload.optString("label", "EasyTier")
            EasyTierVpnService.activeInstanceCount = count
            EasyTierVpnService.lastTileSummary = if (count > 0) {
                "$label ($count)"
            } else {
                "EasyTier · Disconnected"
            }
        }

        registerHandler("easytier.qrScan") { _ ->
            launchQrScanner?.invoke()
        }

        registerHandler("easytier.listInstalledApps") { _ ->
            val apps = runCatching { queryInstalledApps(context) }.getOrElse { err ->
                Log.w(TAG, "queryInstalledApps restricted or failed", err)
                emptyList()
            }
            val arr = JSONArray()
            for ((pkg, label) in apps) {
                arr.put(JSONObject().put("bundleName", pkg).put("label", label))
            }
            val reply = JSONObject()
                .put("apps", arr)
                .put("restricted", apps.isEmpty())
            if (apps.isEmpty()) {
                reply.put("reason", "android_package_visibility")
            }
            emitEvent("easytier.installedAppsResult", reply)
        }
    }

    fun emitVpnReady(
        instanceId: String,
        generation: Long,
        tunFd: Int,
        virtualIpv4: String? = null
    ) {
        val obj = JSONObject()
            .put("instanceId", instanceId)
            .put("generation", generation)
            .put("tunFd", tunFd)
        if (!virtualIpv4.isNullOrBlank()) {
            obj.put("virtualIpv4", virtualIpv4)
        }
        eventEmitter?.invoke("easytier.vpnReady", obj)
    }

    fun emitVpnStopped(instanceId: String?, generation: Long? = null, reason: String = "stopped") {
        val obj = JSONObject().put("reason", reason)
        if (!instanceId.isNullOrEmpty()) {
            obj.put("instanceId", instanceId)
        }
        if (generation != null) {
            obj.put("generation", generation)
        }
        eventEmitter?.invoke("easytier.vpnStopped", obj)
    }

    fun emitVpnError(instanceId: String?, message: String) {
        val obj = JSONObject().put("message", message)
        if (!instanceId.isNullOrEmpty()) {
            obj.put("instanceId", instanceId)
        }
        eventEmitter?.invoke("easytier.vpnError", obj)
    }

    fun emitQrScanResult(text: String) {
        if (text.isNotBlank()) {
            eventEmitter?.invoke("easytier.qrScanResult", JSONObject().put("text", text.trim()))
        }
    }

    fun queryInstalledApps(context: Context): List<Pair<String, String>> {
        val pm = context.packageManager
        val apps = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getInstalledApplications(PackageManager.ApplicationInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.getInstalledApplications(0)
        }
        return apps
            .filter { it.packageName != context.packageName }
            .map { it.packageName to pm.getApplicationLabel(it).toString() }
            .sortedBy { it.second }
    }
}
