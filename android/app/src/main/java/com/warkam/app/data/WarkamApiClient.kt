package com.warkam.app.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.HttpURLConnection
import java.net.URL

data class RuntimeStatusSnapshot(
    val online: Boolean,
    val version: String = "",
    val generation: String = "",
    val auditEntries: Int = 0,
    val tasksCount: Int = 0,
    val capabilitiesCount: Int = 0,
    val memoryCount: Int = 0,
    val emergencyStopActive: Boolean = false,
    val offlineOnly: Boolean = true,
    val readyProviders: List<String> = emptyList(),
    val error: String? = null,
)

data class TaskSummary(
    val id: String,
    val objective: String,
    val state: String,
    val risk: String,
)

object WarkamApiClient {
    private fun request(
        baseUrl: String,
        path: String,
        method: String = "GET",
        jsonBody: String? = null,
        timeoutMs: Int = 2500,
    ): String {
        val url = URL("${baseUrl.trimEnd('/')}$path")
        val conn = (url.openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = timeoutMs
            readTimeout = timeoutMs
            setRequestProperty("Accept", "application/json")
            if (jsonBody != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
        }
        return try {
            if (jsonBody != null) {
                conn.outputStream.use { it.write(jsonBody.toByteArray(Charsets.UTF_8)) }
            }
            val stream = if (conn.responseCode in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.let {
                BufferedReader(InputStreamReader(it, Charsets.UTF_8)).use(BufferedReader::readText)
            } ?: ""
            if (conn.responseCode !in 200..299) {
                throw IllegalStateException("HTTP ${conn.responseCode}: ${text.take(180)}")
            }
            text
        } finally {
            conn.disconnect()
        }
    }

    suspend fun pingHealth(baseUrl: String): Boolean = withContext(Dispatchers.IO) {
        try {
            val body = request(baseUrl, "/api/health", timeoutMs = 1200)
            JSONObject(body).let { it.optString("status") == "ok" && it.optString("product") == "WARKAM" }
        } catch (_: Exception) {
            false
        }
    }

    suspend fun fetchStatus(baseUrl: String): RuntimeStatusSnapshot = withContext(Dispatchers.IO) {
        try {
            val obj = JSONObject(request(baseUrl, "/api/status"))
            val provs = obj.optJSONArray("providers") ?: JSONArray()
            val ready = buildList {
                for (i in 0 until provs.length()) {
                    val p = provs.optJSONObject(i) ?: continue
                    if (p.optBoolean("available", false)) {
                        val name = p.optString("display_name", p.optString("id"))
                        val model = p.optString("model_name", "")
                        add(if (model.isNotEmpty()) "$name ($model)" else name)
                    }
                }
            }
            RuntimeStatusSnapshot(
                online = true,
                version = obj.optString("version"),
                generation = obj.optString("generation"),
                auditEntries = obj.optInt("audit_chain_entries"),
                tasksCount = obj.optInt("tasks_count"),
                capabilitiesCount = obj.optInt("capabilities_count"),
                memoryCount = obj.optInt("memory_count"),
                emergencyStopActive = obj.optBoolean("emergency_stop_active"),
                offlineOnly = obj.optBoolean("offline_only", true),
                readyProviders = ready,
            )
        } catch (e: Exception) {
            RuntimeStatusSnapshot(online = false, error = e.message ?: "Unreachable")
        }
    }

    suspend fun fetchTasks(baseUrl: String): List<TaskSummary> = withContext(Dispatchers.IO) {
        try {
            val arr = JSONArray(request(baseUrl, "/api/tasks"))
            buildList {
                for (i in 0 until minOf(arr.length(), 10)) {
                    val t = arr.optJSONObject(i) ?: continue
                    add(
                        TaskSummary(
                            id = t.optString("id"),
                            objective = t.optString("objective"),
                            state = t.optString("current_state"),
                            risk = t.optString("risk_classification"),
                        )
                    )
                }
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    suspend fun setEmergencyStop(baseUrl: String, active: Boolean): Result<Boolean> =
        withContext(Dispatchers.IO) {
            try {
                val payload = JSONObject().put("active", active).toString()
                val res = JSONObject(request(baseUrl, "/api/security/emergency-stop", "POST", payload))
                Result.success(
                    if (res.has("active")) res.optBoolean("active", active)
                    else res.optBoolean("emergency_stop_active", active)
                )
            } catch (e: Exception) {
                Result.failure(e)
            }
        }
}
