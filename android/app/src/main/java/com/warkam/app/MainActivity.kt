package com.warkam.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ChatBubbleOutline
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.Smartphone
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import com.warkam.app.data.DeviceTelemetry
import com.warkam.app.data.RuntimeMode
import com.warkam.app.data.RuntimeStatusSnapshot
import com.warkam.app.data.TaskSummary
import com.warkam.app.data.WarkamApiClient
import com.warkam.app.data.WarkamPrefs
import com.warkam.app.runtime.LocalRuntimeState
import com.warkam.app.runtime.WarkamRuntimeService
import com.warkam.app.theme.WarkamAccent
import com.warkam.app.theme.WarkamGraphite
import com.warkam.app.theme.WarkamMuted
import com.warkam.app.theme.WarkamObsidian
import com.warkam.app.theme.WarkamTheme
import com.warkam.app.ui.DeviceScreen
import com.warkam.app.ui.PulseScreen
import com.warkam.app.ui.WorkspaceWebView
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val sharedTextState = mutableStateOf<String?>(null)

    private val notifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { /* Notification denial still allows running the local runtime. */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        extractSharedText(intent)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        val prefs = WarkamPrefs(this)
        if (prefs.mode == RuntimeMode.STANDALONE) {
            WarkamRuntimeService.start(this)
        }

        setContent {
            WarkamTheme {
                val scope = rememberCoroutineScope()
                var activeTab by remember { mutableIntStateOf(0) }
                var mode by remember { mutableStateOf(prefs.mode) }
                var backendReady by remember { mutableStateOf(false) }
                var status by remember { mutableStateOf(RuntimeStatusSnapshot(online = false)) }
                var tasks by remember { mutableStateOf<List<TaskSummary>>(emptyList()) }
                var telemetry by remember { mutableStateOf(DeviceTelemetry.collect(this)) }
                val localState by WarkamRuntimeService.state.collectAsState()
                val runtimeError by WarkamRuntimeService.lastError.collectAsState()
                val logs by WarkamRuntimeService.logs.collectAsState()
                val sharedText by sharedTextState

                suspend fun refreshAll() {
                    val url = mode.defaultUrl
                    val ok = WarkamApiClient.pingHealth(url)
                    backendReady = ok
                    telemetry = DeviceTelemetry.collect(this@MainActivity)
                    if (ok) {
                        status = WarkamApiClient.fetchStatus(url)
                        tasks = WarkamApiClient.fetchTasks(url)
                    } else {
                        status = RuntimeStatusSnapshot(
                            online = false,
                            error = if (mode == RuntimeMode.STANDALONE) {
                                runtimeError ?: "Starting local server on $url"
                            } else {
                                "Run `adb reverse tcp:8787 tcp:8787` on PC"
                            },
                        )
                        tasks = emptyList()
                    }
                }

                LaunchedEffect(mode) {
                    while (true) {
                        refreshAll()
                        if (backendReady) {
                            delay(5000)
                        } else {
                            delay(800)
                        }
                    }
                }

                Scaffold(
                    containerColor = WarkamObsidian,
                    bottomBar = {
                        NavigationBar(containerColor = WarkamGraphite) {
                            NavigationBarItem(
                                selected = activeTab == 0,
                                onClick = { activeTab = 0 },
                                icon = { Icon(Icons.Outlined.ChatBubbleOutline, contentDescription = "Workspace") },
                                label = { Text("Workspace") },
                                colors = NavigationBarItemDefaults.colors(
                                    selectedIconColor = WarkamAccent,
                                    selectedTextColor = WarkamAccent,
                                    unselectedIconColor = WarkamMuted,
                                    unselectedTextColor = WarkamMuted,
                                ),
                            )
                            NavigationBarItem(
                                selected = activeTab == 1,
                                onClick = {
                                    activeTab = 1
                                    scope.launch { refreshAll() }
                                },
                                icon = { Icon(Icons.Outlined.Memory, contentDescription = "Pulse") },
                                label = { Text("Pulse") },
                                colors = NavigationBarItemDefaults.colors(
                                    selectedIconColor = WarkamAccent,
                                    selectedTextColor = WarkamAccent,
                                    unselectedIconColor = WarkamMuted,
                                    unselectedTextColor = WarkamMuted,
                                ),
                            )
                            NavigationBarItem(
                                selected = activeTab == 2,
                                onClick = {
                                    activeTab = 2
                                    telemetry = DeviceTelemetry.collect(this@MainActivity)
                                },
                                icon = { Icon(Icons.Outlined.Smartphone, contentDescription = "Device") },
                                label = { Text("Device") },
                                colors = NavigationBarItemDefaults.colors(
                                    selectedIconColor = WarkamAccent,
                                    selectedTextColor = WarkamAccent,
                                    unselectedIconColor = WarkamMuted,
                                    unselectedTextColor = WarkamMuted,
                                ),
                            )
                        }
                    },
                ) { padding ->
                    Box(modifier = Modifier.fillMaxSize().padding(padding)) {
                        when (activeTab) {
                            0 -> WorkspaceWebView(
                                baseUrl = mode.defaultUrl,
                                backendReady = backendReady,
                                runtimeError = if (!backendReady && (localState == LocalRuntimeState.FAILED || mode == RuntimeMode.PC_BRIDGE)) status.error else null,
                                sharedText = sharedText,
                                onClearSharedText = { sharedTextState.value = null },
                                onRetryStart = {
                                    if (mode == RuntimeMode.STANDALONE) {
                                        WarkamRuntimeService.restart(this@MainActivity)
                                    }
                                    scope.launch { refreshAll() }
                                },
                                onOpenDeviceTab = { activeTab = 2 },
                            )
                            1 -> PulseScreen(
                                mode = mode,
                                localState = localState,
                                status = status,
                                telemetry = telemetry,
                                tasks = tasks,
                                onRefresh = { scope.launch { refreshAll() } },
                                onToggleEmergencyStop = { next ->
                                    scope.launch {
                                        WarkamApiClient.setEmergencyStop(mode.defaultUrl, next)
                                        refreshAll()
                                    }
                                },
                                onStartRuntime = { WarkamRuntimeService.start(this@MainActivity) },
                                onRestartRuntime = { WarkamRuntimeService.restart(this@MainActivity) },
                                onStopRuntime = { WarkamRuntimeService.stop(this@MainActivity) },
                            )
                            else -> DeviceScreen(
                                mode = mode,
                                telemetry = telemetry,
                                logs = logs,
                                onSelectMode = { next ->
                                    prefs.mode = next
                                    mode = next
                                    backendReady = false
                                    if (next == RuntimeMode.STANDALONE) {
                                        WarkamRuntimeService.start(this@MainActivity)
                                    } else {
                                        WarkamRuntimeService.stop(this@MainActivity)
                                    }
                                    scope.launch { refreshAll() }
                                },
                            )
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        extractSharedText(intent)
    }

    private fun extractSharedText(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            val shared = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!shared.isNullOrBlank()) {
                sharedTextState.value = shared
            }
        }
    }
}
