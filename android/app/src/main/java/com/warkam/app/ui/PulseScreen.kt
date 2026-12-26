package com.warkam.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
            Column {
                Text("System Pulse", color = WarkamText, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
                Text("Live backend status & native Android sensors", color = WarkamMuted, fontSize = 12.sp)
            }
            OutlinedButton(onClick = onRefresh) {
                Text("Refresh", color = WarkamAccent, fontSize = 12.sp)
            }
        }

        // Runtime & Safety Control Card
        SurfaceCard("Runtime & Safety") {
            StatusRow("Mode", mode.label, WarkamText)
            StatusRow(
                "Backend",
                if (status.online) "Online · ${status.generation} v${status.version}" else "Offline (${status.error ?: "unreachable"})",
                if (status.online) WarkamVerified else WarkamWarn,
            )
            if (mode == RuntimeMode.STANDALONE) {
                StatusRow("On-device Service", localState.name.lowercase(), WarkamAccent)
            }
            StatusRow("Audit Entries", if (status.online) "${status.auditEntries}" else "—", WarkamText)
            StatusRow("Capabilities / Memory", if (status.online) "${status.capabilitiesCount} / ${status.memoryCount}" else "—", WarkamText)
            StatusRow("Network Policy", if (status.offlineOnly) "offline-only (loopback)" else "external permitted", WarkamAccent)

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
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            if (mode == RuntimeMode.STANDALONE) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    OutlinedButton(onClick = onStartRuntime, modifier = Modifier.weight(1f)) {
                        Text("Start", color = WarkamText, fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onRestartRuntime, modifier = Modifier.weight(1f)) {
                        Text("Restart", color = WarkamAccent, fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onStopRuntime, modifier = Modifier.weight(1f)) {
                        Text("Stop", color = WarkamWarn, fontSize = 12.sp)
                    }
                }
            }
        }

        // Native Android Sensors Card
        SurfaceCard("Native Android Sensors") {
            StatusRow("Device", "${telemetry.manufacturer} ${telemetry.model}", WarkamText)
            StatusRow("RAM Free", "${telemetry.ramFreeMb} MB / ${telemetry.ramTotalMb} MB", WarkamText)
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
        SurfaceCard("Ready Inference Engines") {
            if (!status.online) {
                Text("Start or connect to the WARKAM backend to inspect ready engines.", color = WarkamMuted, fontSize = 12.sp)
            } else if (status.readyProviders.isEmpty()) {
                Text("No ready inference engines reported.", color = WarkamWarn, fontSize = 12.sp)
            } else {
                status.readyProviders.forEach { label ->
                    Text("• $label", color = WarkamText, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                }
            }
        }

        // Recent Durable Tasks
        SurfaceCard("Recent Tasks (${tasks.size})") {
            if (tasks.isEmpty()) {
                Text("No tasks persisted yet. Open Workspace to execute an objective.", color = WarkamMuted, fontSize = 12.sp)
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
                        Text(t.objective, color = WarkamText, fontSize = 12.sp, maxLines = 2)
                        Text(
                            "${t.state} · risk:${t.risk} · ${t.id.take(12)}",
                            color = WarkamMuted,
                            fontSize = 10.sp,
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
            .border(1.dp, WarkamSlate, RoundedCornerShape(14.dp))
            .background(WarkamGraphite, RoundedCornerShape(14.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, color = WarkamAccent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        content()
    }
}

@Composable
internal fun StatusRow(label: String, value: String, valueColor: Color) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = WarkamMuted, fontSize = 12.sp)
        Text(value, color = valueColor, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
    }
}
