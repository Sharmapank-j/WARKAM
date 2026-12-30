package com.warkam.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.warkam.app.data.AndroidDeviceTelemetry
import com.warkam.app.data.RuntimeMode
import com.warkam.app.data.RuntimeStatusSnapshot
import com.warkam.app.data.TaskSummary
import com.warkam.app.runtime.LocalRuntimeState
import com.warkam.app.theme.WarkamAccent
import com.warkam.app.theme.WarkamDanger
import com.warkam.app.theme.WarkamGraphite
import com.warkam.app.theme.WarkamMuted
import com.warkam.app.theme.WarkamObsidian
import com.warkam.app.theme.WarkamSlate
import com.warkam.app.theme.WarkamText
import com.warkam.app.theme.WarkamVerified
import com.warkam.app.theme.WarkamWarn

@Composable
fun PulseScreen(
    mode: RuntimeMode,
    localState: LocalRuntimeState,
    status: RuntimeStatusSnapshot,
    telemetry: AndroidDeviceTelemetry,
    tasks: List<TaskSummary>,
    onRefresh: () -> Unit,
    onToggleEmergencyStop: (Boolean) -> Unit,
    onStartRuntime: () -> Unit,
    onRestartRuntime: () -> Unit,
    onStopRuntime: () -> Unit,
) {
    val ramUsedPct = if (telemetry.ramTotalMb > 0) {
        ((telemetry.ramTotalMb - telemetry.ramFreeMb).toFloat() / telemetry.ramTotalMb.toFloat()).coerceIn(0f, 1f)
    } else 0f

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(WarkamObsidian)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text("Pulse", color = WarkamText, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                Text(if (status.online) "Connected" else "Waiting for runtime",
                    color = if (status.online) WarkamVerified else WarkamWarn, fontSize = 14.sp)
            }
            OutlinedButton(onClick = onRefresh) {
                Text("Refresh", color = WarkamAccent, fontSize = 13.sp)
            }
        }

        // Runtime & Safety Control Card
        SurfaceCard("Runtime and safety") {
            StatusRow("Mode", mode.label, WarkamText)
            StatusRow(
                "Backend",
                if (status.online) "v${status.version}" else status.error ?: "Offline",
                if (status.online) WarkamVerified else WarkamWarn,
            )
            if (mode == RuntimeMode.STANDALONE) {
                StatusRow("Local service", localState.name.lowercase(), WarkamAccent)
            }
            StatusRow("Audit entries", if (status.online) "${status.auditEntries}" else "—", WarkamText)
            StatusRow("Tools / memories", if (status.online) "${status.capabilitiesCount} / ${status.memoryCount}" else "—", WarkamText)
            StatusRow("Network policy", if (!status.online) "Unknown" else if (status.offlineOnly) "offline-only (loopback)" else "external permitted", WarkamAccent)

            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(
                    onClick = { onToggleEmergencyStop(!status.emergencyStopActive) },
                    enabled = status.online,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (status.emergencyStopActive) WarkamVerified else WarkamDanger,
                        contentColor = WarkamObsidian,
                    ),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        if (status.emergencyStopActive) "Release Emergency Stop" else "Emergency Stop",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            if (mode == RuntimeMode.STANDALONE) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
                    val compact = PaddingValues(horizontal = 4.dp, vertical = 10.dp)
                    OutlinedButton(onClick = onStartRuntime, contentPadding = compact, modifier = Modifier.weight(1f),
                        enabled = localState in setOf(LocalRuntimeState.STOPPED, LocalRuntimeState.FAILED)) {
                        Text("Start", fontSize = 13.sp)
                    }
                    OutlinedButton(onClick = onRestartRuntime, contentPadding = compact, modifier = Modifier.weight(1f), enabled = localState != LocalRuntimeState.STARTING) {
                        Text("Restart", fontSize = 13.sp)
                    }
                    OutlinedButton(onClick = onStopRuntime, contentPadding = compact, modifier = Modifier.weight(1f), enabled = localState != LocalRuntimeState.STOPPED) {
                        Text("Stop", fontSize = 13.sp)
                    }
                }
            }
        }

        // Native Android Sensors Card
        SurfaceCard("Device health") {
            StatusRow("Device", "${telemetry.manufacturer} ${telemetry.model}", WarkamText)
            StatusRow("RAM available", "${telemetry.ramFreeMb} MB / ${telemetry.ramTotalMb} MB", WarkamText)
            LinearProgressIndicator(
                progress = { ramUsedPct },
                modifier = Modifier.fillMaxWidth().height(6.dp),
                color = if (ramUsedPct > 0.85f) WarkamWarn else WarkamAccent,
                trackColor = WarkamSlate,
            )
            StatusRow(
                "Battery",
                telemetry.batteryPct?.let { "$it%${if (telemetry.charging) " (charging)" else ""}" } ?: "unavailable",
                WarkamVerified,
            )
            StatusRow(
                "Battery Temp",
                telemetry.batteryTempC?.let { "%.1f °C".format(it) } ?: "unavailable",
                if ((telemetry.batteryTempC ?: 0f) >= 42f) WarkamWarn else WarkamText,
            )
            StatusRow("Thermal Status", telemetry.thermalStatusLabel, WarkamAccent)
            StatusRow("App Storage Free", "${telemetry.storageFreeMb / 1024} GB", WarkamText)
        }

        // Active Inference Engines Card
        SurfaceCard("Available providers") {
            if (!status.online) {
                Text("Start or connect to the WARKAM backend to inspect ready engines.", color = WarkamMuted, fontSize = 13.sp)
            } else if (status.readyProviders.isEmpty()) {
                Text("No ready inference engines reported.", color = WarkamWarn, fontSize = 13.sp)
            } else {
                status.readyProviders.forEach { label ->
                    Text("• $label", color = WarkamText, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                }
            }
        }

        // Recent Durable Tasks
        SurfaceCard("Recent tasks (${tasks.size})") {
            if (tasks.isEmpty()) {
                Text("No tasks persisted yet. Open Workspace to execute an objective.", color = WarkamMuted, fontSize = 13.sp)
            } else {
                tasks.forEach { t ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, WarkamSlate, RoundedCornerShape(8.dp))
                            .background(WarkamObsidian, RoundedCornerShape(8.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Text(t.objective, color = WarkamText, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(
                            "${t.state} · risk:${t.risk} · ${t.id.take(12)}",
                            color = WarkamMuted,
                            fontSize = 12.sp,
                            fontFamily = FontFamily.Monospace,
                        )
                    }
                }
            }
        }
    }
}

@Composable
internal fun SurfaceCard(title: String, content: @Composable () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, WarkamSlate, RoundedCornerShape(20.dp))
            .background(WarkamGraphite, RoundedCornerShape(20.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, color = WarkamText, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
        content()
    }
}

@Composable
internal fun StatusRow(label: String, value: String, valueColor: Color) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(label, modifier = Modifier.weight(0.45f), color = WarkamMuted, fontSize = 14.sp)
        Text(value, modifier = Modifier.weight(0.55f), textAlign = TextAlign.End,
            color = valueColor, fontWeight = FontWeight.Medium, fontSize = 14.sp)
    }
}
