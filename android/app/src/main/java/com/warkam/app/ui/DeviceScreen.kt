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
    telemetry: AndroidDeviceTelemetry,
    logs: List<String>,
    onSelectMode: (RuntimeMode) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(WarkamObsidian)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column {
            Text("Device & Connection", color = WarkamText, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            Text("Standalone ARM64 runtime, PC bridge, and platform boundaries", color = WarkamMuted, fontSize = 12.sp)
        }

        SurfaceCard("Connection Mode") {
            Text(
                "Choose whether this phone runs its embedded Rust runtime directly on-device or connects to your PC over USB (adb reverse tcp:8787 tcp:8787).",
                color = WarkamMuted,
                fontSize = 12.sp,
            )
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RuntimeMode.entries.forEach { option ->
                    val selected = option == mode
                    if (selected) {
                        Button(
                            onClick = { onSelectMode(option) },
                            colors = ButtonDefaults.buttonColors(containerColor = WarkamAccent, contentColor = WarkamObsidian),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (option == RuntimeMode.STANDALONE) "On-device" else "PC Bridge", fontSize = 12.sp)
                        }
                    } else {
                        OutlinedButton(onClick = { onSelectMode(option) }, modifier = Modifier.weight(1f)) {
                            Text(if (option == RuntimeMode.STANDALONE) "On-device" else "PC Bridge", color = WarkamText, fontSize = 12.sp)
                        }
                    }
                }
            }
            StatusRow("Active URL", mode.defaultUrl, WarkamAccent)
            if (mode == RuntimeMode.PC_BRIDGE) {
                Text(
                    "PC command: adb reverse tcp:8787 tcp:8787",
                    color = WarkamMuted,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }

        SurfaceCard("Device Environment") {
            StatusRow("Model", telemetry.model, WarkamText)
            StatusRow("Manufacturer", telemetry.manufacturer, WarkamText)
            StatusRow("Android", "${telemetry.androidRelease} (API ${telemetry.sdkInt})", WarkamText)
            StatusRow("Primary ABI", telemetry.primaryAbi, WarkamVerified)
            StatusRow(
                "su binary present",
                if (telemetry.suBinaryPresent) "yes (info only — not invoked)" else "no (standard non-root)",
                if (telemetry.suBinaryPresent) WarkamWarn else WarkamVerified,
            )
            Text(
                "WARKAM never requests unrestricted root/su access. Any future elevated lab action must pass through the PrivilegedExecutionBroker.",
                color = WarkamMuted,
                fontSize = 11.sp,
            )
        }

        SurfaceCard("Android OS Integrations") {
            StatusRow("Share Sheet (text/plain)", "active", WarkamVerified)
            StatusRow("Quick Settings Tile", "available", WarkamVerified)
            StatusRow("Home-Screen Widget", "available", WarkamVerified)
            StatusRow("Local Foreground Service", "active", WarkamVerified)
            StatusRow("Global Cleartext HTTP", "blocked (loopback only)", WarkamVerified)
            StatusRow("Inference Backends", "model-agnostic loopback", WarkamAccent)
        }

        SurfaceCard("Embedded Runtime Log Tail (${logs.size})") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .border(1.dp, WarkamSlate, RoundedCornerShape(8.dp))
                    .background(WarkamObsidian, RoundedCornerShape(8.dp))
                    .padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                if (logs.isEmpty()) {
                    Text("No on-device logs yet.", color = WarkamMuted, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                } else {
                    logs.takeLast(20).forEach { line ->
                        Text(line, color = WarkamMuted, fontSize = 10.sp, fontFamily = FontFamily.Monospace)
                    }
                }
            }
        }
    }
}
