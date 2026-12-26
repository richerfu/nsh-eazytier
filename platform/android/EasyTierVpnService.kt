package com.eazytier.eazytier

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

/**
 * Android native VPN Service & NSH Host Bridge for EasyTier (`platform/android/EasyTierVpnService.kt`).
 *
 * Implements the exact JSON host channel emitted by `src/platform/mobile.rs` (`AndroidBridge`):
 * - `easytier.androidVpnStart`  -> Requests `VpnService.prepare()`, establishes `VpnService.Builder`
 *   TUN interface (IPv4/IPv6 + Subnet Proxy Routes + Magic DNS `100.100.100.101` + App Split Tunneling
 *   via `addDisallowedApplication` / `addAllowedApplication`), and hands `tunFd` to EasyTier core.
 * - `easytier.androidVpnStop`   -> Tears down the matching instance generation cleanly.
 * - `easytier.androidQuickTile` -> Syncs live status to `EasyTierQuickTileService`.
 * - `easytier.qrScan`           -> Triggers host camera scanner and emits `easytier.qrScanResult`.
 */
class EasyTierVpnService : VpnService() {

    companion object {
        private const val TAG = "EasyTierVpnService"
        private const val CHANNEL_ID = "easytier_vpn_tunnel"
        private const val NOTIFICATION_ID = 27202
        private const val MAGIC_DNS_IP = "100.100.100.101"

        const val ACTION_START = "com.eazytier.eazytier.ACTION_VPN_START"
        const val ACTION_STOP = "com.eazytier.eazytier.ACTION_VPN_STOP"
        const val EXTRA_PAYLOAD_JSON = "payload_json"

        @Volatile
        var lastTileSummary: String = "EasyTier · Disconnected"

        @Volatile
        var activeInstanceCount: Int = 0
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
        val instanceId = payload.optString("instanceId", "")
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

        try {
            ensureForegroundNotification("EasyTier Tunnel Active")
            val builder = Builder()
                .setSession("EasyTier ($instanceId)")
                .setMtu(payload.optInt("mtu", 1380).coerceIn(576, 1500))

            val ipv4 = payload.optString("virtualIpv4", "10.126.126.14")
            val ipv4Prefix = payload.optInt("ipv4Prefix", 24)
            builder.addAddress(ipv4, ipv4Prefix)

            val ipv6 = payload.optString("virtualIpv6", "")
            if (ipv6.isNotBlank()) {
                builder.addAddress(ipv6, payload.optInt("ipv6Prefix", 64))
            }

            // Install advertised subnet routes
            val routes = payload.optJSONArray("routes")
            if (routes != null) {
                for (i in 0 until routes.length()) {
                    val cidr = routes.optString(i, "").trim()
                    val parts = cidr.split("/")
                    if (parts.size == 2) {
                        val prefix = parts[1].toIntOrNull()
                        if (prefix != null) {
                            runCatching { builder.addRoute(parts[0], prefix) }
                        }
                    }
                }
            }

            // Magic DNS route + resolver
            if (payload.optBoolean("magicDns", true)) {
                builder.addRoute(MAGIC_DNS_IP, 32)
                builder.addDnsServer(MAGIC_DNS_IP)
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

            Log.i(TAG, "Android TUN established instance=$instanceId fd=${tunPfd.fd} gen=$generation")
            EasyTierAndroidHostBridge.emitVpnReady(instanceId, generation, tunPfd.fd)
        } catch (t: Throwable) {
            Log.e(TAG, "Failed to establish Android VPN tunnel", t)
            EasyTierAndroidHostBridge.emitVpnError(instanceId, t.message ?: t.toString())
        }
    }

    private fun handleStop(payload: JSONObject) {
        val instanceId = payload.optString("instanceId", "")
        if (instanceId.isEmpty()) {
            teardownAll("stop_all")
            return
        }
        tunnels.remove(instanceId)?.pfd?.close()
        activeInstanceCount = tunnels.size
        if (tunnels.isEmpty()) {
            lastTileSummary = "EasyTier · Disconnected"
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun teardownAll(reason: String) {
        tunnels.values.forEach { runCatching { it.pfd.close() } }
        tunnels.clear()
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
        startForeground(NOTIFICATION_ID, notification)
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
            startActivityAndCollapse(launch)
        }
    }
}

/**
 * Host channel coordinator registering `src/platform/mobile.rs` (`AndroidBridge`) events.
 */
object EasyTierAndroidHostBridge {
    private var eventEmitter: ((name: String, payload: JSONObject) -> Unit)? = null

    fun bind(
        context: Context,
        registerHandler: (name: String, handler: (JSONObject) -> Unit) -> Unit,
        emitEvent: (name: String, payload: JSONObject) -> Unit,
        launchQrScanner: (() -> Unit)? = null
    ) {
        eventEmitter = emitEvent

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
    }

    fun emitVpnReady(instanceId: String, generation: Long, tunFd: Int) {
        eventEmitter?.invoke(
            "easytier.vpnReady",
            JSONObject()
                .put("instanceId", instanceId)
                .put("generation", generation)
                .put("tunFd", tunFd)
        )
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
