package com.warkam.app.runtime

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.warkam.app.MainActivity
import com.warkam.app.R
import com.warkam.app.integrations.WarkamWidgetProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.io.BufferedReader
import java.io.File
import java.io.InputStreamReader
import java.util.concurrent.CopyOnWriteArrayList

enum class LocalRuntimeState {
    STOPPED,
    STARTING,
    RUNNING,
    FAILED,
}

class WarkamRuntimeService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    @Volatile private var generation = 0L
    @Volatile private var serverProcess: Process? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ensureChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopLocalServer()
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_RESTART -> {
                stopLocalServer()
                startForeground(NOTIF_ID, buildNotification("Restarting local runtime…"))
                startLocalServer()
                return START_STICKY
            }
            else -> {
                startForeground(NOTIF_ID, buildNotification("Local runtime starting…"))
                if (serverProcess?.isAlive != true) {
                    startLocalServer()
                }
                return START_STICKY
            }
        }
    }

    private fun startLocalServer() {
        if (_state.value == LocalRuntimeState.STARTING) return
        val ticket = ++generation
        _state.value = LocalRuntimeState.STARTING
        appendLog("[android] Preparing local WARKAM runtime on $BIND_ADDR")
        WarkamWidgetProvider.refreshAll(this, "Starting…")

        scope.launch {
            try {
                val bin = File(applicationInfo.nativeLibraryDir, BINARY_NAME)
                if (!bin.exists()) {
                    throw IllegalStateException("Bundled binary missing: ${bin.absolutePath}")
                }
                val dataDir = File(filesDir, "warkam_data").apply { mkdirs() }
                val webDir = WebAssetExtractor.ensureExtracted(applicationContext)

                val pb = ProcessBuilder(
                    bin.absolutePath,
                    "--data-dir",
                    dataDir.absolutePath,
                    "serve",
                    "--bind",
                    BIND_ADDR,
                    "--web-dir",
                    webDir.absolutePath,
                )
                pb.directory(filesDir)
                pb.redirectErrorStream(true)
                pb.environment()["WARKAM_WEB_DIR"] = webDir.absolutePath

                // Load only APK-installed executables. Model files stay in project storage.
                val nativeDir = applicationInfo.nativeLibraryDir
                val engines = mapOf(
                    "WARKAM_LLAMA_CPP_BIN" to "libllama_completion.so",
                    "WARKAM_POCKETNPU_BIN" to "libpocketnpu.so",
                )
                engines.forEach { (key, name) ->
                    val runner = File(nativeDir, name)
                    if (runner.isFile && runner.canExecute()) {
                        pb.environment()[key] = runner.absolutePath
                    }
                }
                pb.environment()["LD_LIBRARY_PATH"] = nativeDir

                val proc = synchronized(this@WarkamRuntimeService) {
                    if (generation != ticket) return@launch
                    pb.start().also { serverProcess = it }
                }
                _lastError.value = null
                launch {
                    val endpoint = "http://$BIND_ADDR"
                    while (generation == ticket && proc.isAlive) {
                        if (com.warkam.app.data.WarkamApiClient.pingHealth(endpoint)) {
                            if (generation == ticket && proc.isAlive) {
                                _state.value = LocalRuntimeState.RUNNING
                                updateNotification("Running locally on $BIND_ADDR")
                                WarkamWidgetProvider.refreshAll(this@WarkamRuntimeService, "Running on device")
                            }
                            break
                        }
                        kotlinx.coroutines.delay(500)
                    }
                }

                BufferedReader(InputStreamReader(proc.inputStream)).use { reader ->
                    var line: String? = reader.readLine()
                    while (line != null) {
                        appendLog(line)
                        line = reader.readLine()
                    }
                }

                val code = proc.waitFor()
                if (generation == ticket && _state.value != LocalRuntimeState.STOPPED) {
                    _state.value = if (code == 0) LocalRuntimeState.STOPPED else LocalRuntimeState.FAILED
                    if (code != 0) {
                        _lastError.value = "Server exited with code $code"
                    }
                    appendLog("[android] Process exited with code $code")
                    WarkamWidgetProvider.refreshAll(
                        this@WarkamRuntimeService,
                        if (code == 0) "Stopped" else "Stopped (exit $code)"
                    )
                }
            } catch (e: Exception) {
                if (generation != ticket) return@launch
                _state.value = LocalRuntimeState.FAILED
                _lastError.value = e.message ?: e::class.java.simpleName
                appendLog("[error] ${_lastError.value}")
                updateNotification("Runtime failed to start")
                WarkamWidgetProvider.refreshAll(this@WarkamRuntimeService, "Failed")
            }
        }
    }

    @Synchronized private fun stopLocalServer() {
        generation++
        _state.value = LocalRuntimeState.STOPPED
        serverProcess?.let { proc ->
            proc.destroy()
            runCatching { proc.destroyForcibly() }
        }
        serverProcess = null
        appendLog("[android] Local runtime stopped")
        WarkamWidgetProvider.refreshAll(this, "Tap to open local workspace")
    }

    override fun onDestroy() {
        stopLocalServer()
        scope.cancel()
        super.onDestroy()
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = getSystemService(NotificationManager::class.java)
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notif_channel_name),
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = getString(R.string.notif_channel_desc)
            }
            nm.createNotificationChannel(channel)
        }
    }

    private fun updateNotification(text: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm.notify(NOTIF_ID, buildNotification(text))
    }

    private fun buildNotification(content: String): Notification {
        val openIntent = Intent(this, MainActivity::class.java)
        val openPi = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = Intent(this, WarkamRuntimeService::class.java).apply { action = ACTION_STOP }
        val stopPi = PendingIntent.getService(
            this,
            1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_warkam_tile)
            .setContentTitle("warkam local runtime")
            .setContentText(content)
            .setOngoing(true)
            .setContentIntent(openPi)
            .addAction(0, "Stop", stopPi)
            .build()
    }

    companion object {
        const val BINARY_NAME = "libwarkam_server.so"
        const val BIND_ADDR = "127.0.0.1:18787"
        const val ACTION_START = "com.warkam.app.START"
        const val ACTION_STOP = "com.warkam.app.STOP"
        const val ACTION_RESTART = "com.warkam.app.RESTART"
        private const val CHANNEL_ID = "warkam_runtime"
        private const val NOTIF_ID = 1001

        private val _state = MutableStateFlow(LocalRuntimeState.STOPPED)
        val state: StateFlow<LocalRuntimeState> = _state.asStateFlow()

        private val _lastError = MutableStateFlow<String?>(null)
        val lastError: StateFlow<String?> = _lastError.asStateFlow()

        private val logRing = CopyOnWriteArrayList<String>()
        private val _logs = MutableStateFlow<List<String>>(emptyList())
        val logs: StateFlow<List<String>> = _logs.asStateFlow()

        private fun appendLog(line: String) {
            logRing.add(line)
            while (logRing.size > 120) {
                logRing.removeAt(0)
            }
            _logs.value = logRing.toList()
        }

        fun start(context: Context) {
            val intent = Intent(context, WarkamRuntimeService::class.java).apply { action = ACTION_START }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun restart(context: Context) {
            val intent = Intent(context, WarkamRuntimeService::class.java).apply { action = ACTION_RESTART }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun stop(context: Context) {
            context.startService(Intent(context, WarkamRuntimeService::class.java).apply { action = ACTION_STOP })
        }
    }
}
