package com.warkam.app.data

import android.content.Context

enum class RuntimeMode(val id: String, val label: String, val defaultUrl: String) {
    STANDALONE("standalone", "On-device (Standalone)", "http://127.0.0.1:18787"),
    PC_BRIDGE("bridge", "PC Bridge (adb reverse)", "http://127.0.0.1:8787"),
}

class WarkamPrefs(context: Context) {
    private val prefs = context.getSharedPreferences("warkam_android_prefs", Context.MODE_PRIVATE)

    var mode: RuntimeMode
        get() = when (prefs.getString("mode", RuntimeMode.STANDALONE.id)) {
            RuntimeMode.PC_BRIDGE.id -> RuntimeMode.PC_BRIDGE
            else -> RuntimeMode.STANDALONE
        }
        set(value) {
            prefs.edit().putString("mode", value.id).apply()
        }

    var webBundleVersion: String
        get() = prefs.getString("web_bundle_version", "") ?: ""
        set(value) {
            prefs.edit().putString("web_bundle_version", value).apply()
        }

    fun activeBaseUrl(): String = mode.defaultUrl
}
