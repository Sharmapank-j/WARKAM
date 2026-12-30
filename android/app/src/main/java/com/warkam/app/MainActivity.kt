package com.warkam.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ChatBubbleOutline
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.Smartphone
import androidx.compose.material3.Icon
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
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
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
                var activeTab by rememberSaveable { mutableIntStateOf(0) }
                var mode by remember { mutableStateOf(prefs.mode) }
                var backendReady by remember { mutableStateOf(false) }
                var status by remember { mutableStateOf(RuntimeStatusSnapshot(online = false)) }
                var tasks by remember { mutableStateOf<List<TaskSummary>>(emptyList()) }
                var telemetry by remember { mutableStateOf(DeviceTelemetry.collect(this)) }
                val localState by WarkamRuntimeService.state.collectAsState()
                val runtimeError by WarkamRuntimeService.lastError.collectAsState()
                val logs by WarkamRuntimeService.logs.collectAsState()
                val sharedText by sharedTextState

                val focusManager = LocalFocusManager.current
                var checkedConnection by remember(mode) { mutableStateOf(false) }
                LaunchedEffect(sharedText) {
                    if (!sharedText.isNullOrBlank()) activeTab = 0
                }
                BackHandler(enabled = activeTab != 0) { activeTab = 0 }

                suspend fun refreshAll() {
                    val url = mode.defaultUrl
                    val ok = WarkamApiClient.pingHealth(url)
                    if (mode.defaultUrl != url) return
                    checkedConnection = true
                    backendReady = ok
                    telemetry = DeviceTelemetry.collect(this@MainActivity)
                    if (ok) {
                        val snapshot = WarkamApiClient.fetchStatus(url)
                        val recent = if (activeTab == 1) WarkamApiClient.fetchTasks(url) else emptyList()
                        if (mode.defaultUrl != url) return
                        status = snapshot
                        if (activeTab == 1) tasks = recent
                    } else {
                        status = RuntimeStatusSnapshot(
                            online = false,
                            error = if (mode == RuntimeMode.STANDALONE) {
                                runtimeError ?: "The on-device runtime is not responding."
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

                val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
                Column(
                    Modifier.fillMaxSize().background(WarkamObsidian)
                        .windowInsetsPadding(WindowInsets.safeDrawing)
                ) {
                    Box(Modifier.weight(1f).fillMaxWidth()) {
                        // Retain the WebView and running transfers when inspecting native tabs.
                        // Recreate it on a connection change to isolate the two origins.
                        key(mode) {
                            WorkspaceWebView(
                                visible = activeTab == 0,
                                onLeaveWorkspace = { moveTaskToBack(true) },
                                baseUrl = mode.defaultUrl,
                                backendReady = backendReady,
                                runtimeError = when {
                                    !checkedConnection || backendReady -> null
                                    mode == RuntimeMode.PC_BRIDGE -> status.error
                                    localState == LocalRuntimeState.STOPPED -> "The local runtime is stopped."
                                    localState == LocalRuntimeState.STARTING -> null
                                    else -> status.error
                                },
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
                        }
                        if (activeTab == 1) {
                            PulseScreen(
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
                        } else if (activeTab == 2) {
                            DeviceScreen(
                                localState = localState,
                                mode = mode,
                                telemetry = telemetry,
                                logs = logs,
                                onSelectMode = { next ->
                                    if (mode == next) return@DeviceScreen
                                    tasks = emptyList()
                                    status = RuntimeStatusSnapshot(online = false)
                                    prefs.mode = next
                                    mode = next
                                    backendReady = false
                                    if (next == RuntimeMode.STANDALONE) {
                                        WarkamRuntimeService.start(this@MainActivity)
                                    } else {
                                        WarkamRuntimeService.stop(this@MainActivity)
                                    }
                                },
                            )
                        }
                    }
                    if (!typing) {
                        WorkspaceTabs(activeTab) { next ->
                            focusManager.clearFocus(force = true)
                            activeTab = next
                            if (next == 1) scope.launch { refreshAll() }
                            if (next == 2) telemetry = DeviceTelemetry.collect(this@MainActivity)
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

@Composable
private fun WorkspaceTabs(current: Int, onSelect: (Int) -> Unit) {
    val tabs = listOf(
        "Workspace" to Icons.Outlined.ChatBubbleOutline,
        "Pulse" to Icons.Outlined.Memory,
        "Device" to Icons.Outlined.Smartphone,
    )
    Row(
        Modifier.fillMaxWidth().background(WarkamGraphite).selectableGroup()
            .padding(horizontal = 8.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        tabs.forEachIndexed { index, (name, icon) ->
            val selected = index == current
            val tint = if (selected) WarkamAccent else WarkamMuted
            Column(
                Modifier.weight(1f).clip(RoundedCornerShape(16.dp))
                    .selectable(selected = selected, role = Role.Tab, onClick = { onSelect(index) })
                    .heightIn(min = 56.dp).padding(vertical = 3.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    Modifier.size(54.dp, 28.dp).background(
                        WarkamAccent.copy(alpha = if (selected) 0.16f else 0f), RoundedCornerShape(16.dp)
                    ),
                    contentAlignment = Alignment.Center,
                ) { Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(21.dp)) }
                Text(name, color = tint, fontSize = 12.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium)
            }
        }
    }
}
