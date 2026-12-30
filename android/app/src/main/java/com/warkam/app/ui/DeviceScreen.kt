package com.warkam.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.layout.PaddingValues
import com.warkam.app.runtime.LocalRuntimeState
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.warkam.app.data.AndroidDeviceTelemetry
import com.warkam.app.data.RuntimeMode
import com.warkam.app.theme.WarkamAccent
import com.warkam.app.theme.WarkamMuted
import com.warkam.app.theme.WarkamObsidian
import com.warkam.app.theme.WarkamSlate
import com.warkam.app.theme.WarkamText
import com.warkam.app.theme.WarkamVerified
import com.warkam.app.theme.WarkamWarn

@Composable
fun DeviceScreen(
    mode: RuntimeMode,
    localState: LocalRuntimeState,
    telemetry: AndroidDeviceTelemetry,
    logs: List<String>,
    onSelectMode: (RuntimeMode) -> Unit,
) {
    var showLogs by rememberSaveable { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(WarkamObsidian)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column {
            Text("Device", color = WarkamText, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
            Text("${telemetry.manufacturer} ${telemetry.model} · Android ${telemetry.androidRelease}", color = WarkamMuted, fontSize = 14.sp)
        }

        SurfaceCard("Connection") {
            Text(
                if (mode == RuntimeMode.STANDALONE) "The runtime runs on this phone."
                else "Connect to the desktop runtime over USB.",
                color = WarkamMuted,
                fontSize = 14.sp,
            )
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RuntimeMode.entries.forEach { option ->
                    val selected = option == mode
                    if (selected) {
                        Button(
                            onClick = { onSelectMode(option) },
                            contentPadding = PaddingValues(8.dp),
                            colors = ButtonDefaults.buttonColors(containerColor = WarkamAccent, contentColor = WarkamObsidian),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (option == RuntimeMode.STANDALONE) "On-device" else "PC Bridge", fontSize = 14.sp)
                        }
                    } else {
                        OutlinedButton(onClick = { onSelectMode(option) }, contentPadding = PaddingValues(8.dp), modifier = Modifier.weight(1f)) {
                            Text(if (option == RuntimeMode.STANDALONE) "On-device" else "PC Bridge", color = WarkamText, fontSize = 14.sp)
                        }
                    }
                }
            }
            StatusRow("Runtime address", mode.defaultUrl, WarkamAccent)
            if (mode == RuntimeMode.STANDALONE) {
                StatusRow("Local service", localState.name.lowercase(),
                    if (localState == LocalRuntimeState.RUNNING) WarkamVerified else WarkamWarn)
            }
            if (mode == RuntimeMode.PC_BRIDGE) {
                Text(
                    "PC command: adb reverse tcp:8787 tcp:8787",
                    color = WarkamMuted,
                    fontSize = 13.sp,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }

        SurfaceCard("Device details") {
            StatusRow("Model", telemetry.model, WarkamText)
            StatusRow("Manufacturer", telemetry.manufacturer, WarkamText)
            StatusRow("Android", "${telemetry.androidRelease} (API ${telemetry.sdkInt})", WarkamText)
            StatusRow("Primary ABI", telemetry.primaryAbi, WarkamVerified)
            StatusRow(
                "Root executable",
                if (telemetry.suBinaryPresent) "Detected" else "Not detected",
                if (telemetry.suBinaryPresent) WarkamWarn else WarkamVerified,
            )
            Text(
                "WARKAM checks for the executable without running it.",
                color = WarkamMuted,
                fontSize = 13.sp,
            )
        }

        SurfaceCard("Android shortcuts") {
            Text("Share selected text to WARKAM, or add its Quick Settings tile or home screen widget to open the workspace.", color = WarkamMuted, fontSize = 14.sp)
        }

        SurfaceCard("Runtime logs") {
            OutlinedButton(onClick = { showLogs = !showLogs }, modifier = Modifier.fillMaxWidth()) {
                Text(if (showLogs) "Hide logs" else "Show recent logs")
            }
            if (showLogs) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(1.dp, WarkamSlate, RoundedCornerShape(8.dp))
                        .background(WarkamObsidian, RoundedCornerShape(8.dp))
                        .padding(10.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    if (logs.isEmpty()) {
                        Text("No on-device logs yet.", color = WarkamMuted, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                    } else {
                        logs.takeLast(20).forEach { line ->
                            Text(line, color = WarkamMuted, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                        }
                    }
                }
            }
        }
    }
}
