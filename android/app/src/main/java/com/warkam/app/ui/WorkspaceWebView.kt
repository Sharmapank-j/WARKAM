package com.warkam.app.ui

import android.widget.Toast
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL
import android.Manifest
import android.app.Activity
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.webkit.ConsoleMessage
import android.webkit.PermissionRequest
import android.util.Log
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.warkam.app.theme.WarkamAccent
import com.warkam.app.theme.WarkamGraphite
import com.warkam.app.theme.WarkamMuted
import com.warkam.app.theme.WarkamObsidian
import com.warkam.app.theme.WarkamSlate
import com.warkam.app.theme.WarkamText
import com.warkam.app.theme.WarkamWarn
import org.json.JSONObject

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun WorkspaceWebView(
    visible: Boolean,
    onLeaveWorkspace: () -> Unit,
    baseUrl: String,
    backendReady: Boolean,
    runtimeError: String?,
    sharedText: String?,
    onClearSharedText: () -> Unit,
    onRetryStart: () -> Unit,
    onOpenDeviceTab: () -> Unit,
) {
    val context = LocalContext.current
    var webViewRef by remember { mutableStateOf<WebView?>(null) }
    var opened by remember { mutableStateOf(false) }
    var pageError by remember { mutableStateOf<String?>(null) }
    var pageLoading by remember { mutableStateOf(true) }
    var pendingFileCallback by remember { mutableStateOf<ValueCallback<Array<Uri>>?>(null) }
    var pendingAudioRequest by remember { mutableStateOf<PermissionRequest?>(null) }

    androidx.compose.runtime.LaunchedEffect(backendReady) {
        if (backendReady) opened = true
    }
    val scope = rememberCoroutineScope()
    var exportUrl by remember { mutableStateOf<String?>(null) }
    val exportPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { destination ->
        val source = exportUrl
        if (destination == null || source == null) {
            exportUrl = null
        } else {
            scope.launch {
                try {
                    withContext(Dispatchers.IO) {
                        val conn = URL(source).openConnection() as HttpURLConnection
                        try {
                            conn.instanceFollowRedirects = false
                            conn.connectTimeout = 5000
                            conn.readTimeout = 60000
                            check(conn.responseCode == 200)
                            conn.inputStream.use { input ->
                                checkNotNull(context.contentResolver.openOutputStream(destination, "wt")).use { output ->
                                    check(input.copyTo(output, 128 * 1024) == conn.contentLengthLong)
                                }
                            }
                        } finally {
                            conn.disconnect()
                        }
                    }
                    Toast.makeText(context, "Model copy saved", Toast.LENGTH_SHORT).show()
                } catch (_: Exception) {
                    Toast.makeText(context, "Export incomplete. Check storage and retry.", Toast.LENGTH_LONG).show()
                } finally {
                    exportUrl = null
                }
            }
        }
    }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val data = result.data
        val callback = pendingFileCallback
        pendingFileCallback = null
        val uris = if (result.resultCode == Activity.RESULT_OK && data != null) {
            val items = data.clipData
            val selected = if (items != null) {
                List(items.itemCount) { items.getItemAt(it).uri }
            } else {
                listOf(data.data)
            }
            selected.filterNotNull()
                .filter { it.scheme == "content" }
                .distinct()
                .toTypedArray()
                .takeIf { it.isNotEmpty() }
        } else null
        callback?.onReceiveValue(uris)
    }

    val micPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission()
    ) { granted ->
        pendingAudioRequest?.let { req ->
            if (granted) req.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE)) else req.deny()
        }
        pendingAudioRequest = null
    }

    BackHandler(enabled = visible) {
        val web = webViewRef
        if (web == null) {
            onLeaveWorkspace()
        } else {
            // A handled back event closes a dialog, drawer or secondary screen first.
            web.evaluateJavascript("!window.dispatchEvent(new Event('warkam:back',{cancelable:true}))") { handled ->
                if (handled != "true" && web === webViewRef && web.isShown) {
                    if (web.canGoBack()) web.goBack() else onLeaveWorkspace()
                }
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            pendingFileCallback?.onReceiveValue(null)
            pendingFileCallback = null
            pendingAudioRequest?.deny()
            pendingAudioRequest = null
            webViewRef?.destroy()
            webViewRef = null
        }
    }

    if (!backendReady && !opened) {
        if (!visible) return
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(WarkamObsidian)
                .verticalScroll(rememberScrollState()).padding(24.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .border(1.dp, WarkamSlate, RoundedCornerShape(14.dp))
                    .background(WarkamGraphite, RoundedCornerShape(14.dp))
                    .padding(20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (runtimeError == null) {
                    CircularProgressIndicator(
                        color = WarkamAccent,
                        strokeWidth = 2.5.dp,
                        modifier = Modifier.size(32.dp),
                    )
                    Text(
                        text = "Opening WARKAM…",
                        color = WarkamText,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "Connecting to your workspace",
                        color = WarkamMuted,
                        fontSize = 12.sp,
                    )
                } else {
                    Text(
                        text = "Workspace unavailable",
                        color = WarkamWarn,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = runtimeError,
                        color = WarkamMuted,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                        Button(
                            modifier = Modifier.fillMaxWidth(),
                            onClick = onRetryStart,
                            colors = ButtonDefaults.buttonColors(containerColor = WarkamAccent, contentColor = WarkamObsidian),
                        ) {
                            Text("Retry")
                        }
                        OutlinedButton(onClick = onOpenDeviceTab) {
                            Text("Connection", color = WarkamText)
                        }
                    }
                }
            }
        }
        return
    }

    Column(modifier = Modifier.fillMaxSize().background(WarkamObsidian)) {
        if (visible && !backendReady && runtimeError != null) {
            Row(
                Modifier.fillMaxWidth().background(WarkamGraphite).padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Connection lost", modifier = Modifier.weight(1f), color = WarkamWarn, fontSize = 14.sp)
                OutlinedButton(onClick = onRetryStart) { Text("Reconnect") }
            }
        }
        if (visible && !sharedText.isNullOrBlank()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(WarkamGraphite)
                    .border(1.dp, WarkamSlate)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Shared text ready (${sharedText.length} chars)",
                    color = WarkamAccent,
                    fontSize = 12.sp,
                    modifier = Modifier.weight(1f),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    OutlinedButton(
                        onClick = {
                            val quoted = JSONObject.quote(sharedText)
                            val script = """
                                (function() {
                                  var txt = $quoted;
                                  var el = document.querySelector('textarea[aria-label="Objective composer"]');
                                  if (!el || el.disabled) return false;
                                  var setter = Object.getOwnPropertyDescriptor(window.HTMLTextAreaElement.prototype, 'value').set;
                                  setter.call(el, el.value ? el.value + '\n' + txt : txt);
                                  el.dispatchEvent(new Event('input', { bubbles: true }));
                                  el.focus();
                                  return true;
                                })();
                            """.trimIndent()
                            webViewRef?.evaluateJavascript(script) { inserted ->
                                if (inserted == "true") onClearSharedText()
                                else Toast.makeText(context, "Open Chat to insert shared text", Toast.LENGTH_SHORT).show()
                            }
                        }
                    ) {
                        Text("Insert", color = WarkamText, fontSize = 11.sp)
                    }
                    OutlinedButton(onClick = onClearSharedText) {
                        Text("Dismiss", color = WarkamMuted, fontSize = 11.sp)
                    }
                }
            }
        }

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    WebView(ctx).apply {
                        layoutParams = ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        setBackgroundColor(android.graphics.Color.parseColor("#101114"))
                        WebView.setWebContentsDebuggingEnabled(false)
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        settings.allowFileAccess = false
                        settings.allowContentAccess = true
                        settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                        settings.mediaPlaybackRequiresUserGesture = true
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            settings.isAlgorithmicDarkeningAllowed = false
                        }

                        setDownloadListener { url, _, _, _, _ ->
                            val target = Uri.parse(url)
                            val origin = Uri.parse(baseUrl)
                            val name = target.lastPathSegment.orEmpty()
                            if (target.scheme == origin.scheme && target.authority == origin.authority &&
                                target.pathSegments.dropLast(1) == listOf("api", "models", "download") &&
                                name.endsWith(".gguf", ignoreCase = true) && !name.contains('/') &&
                                exportUrl == null
                            ) {
                                exportUrl = url
                                exportPicker.launch(name)
                            }
                        }

                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(
                                view: WebView?,
                                request: WebResourceRequest?,
                            ): Boolean {
                                val target = request?.url ?: return false
                                val origin = Uri.parse(baseUrl)
                                if (target.scheme == origin.scheme && target.authority == origin.authority) {
                                    return false
                                }
                                if (request.isForMainFrame && request.hasGesture() &&
                                    target.scheme in setOf("https", "http")
                                ) {
                                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, target)) }
                                }
                                return true
                            }

                            override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                                pageLoading = true
                                pageError = null
                            }

                            override fun onPageFinished(view: WebView?, url: String?) {
                                pageLoading = false
                                if (pageError == null) opened = true
                            }

                            override fun onReceivedError(
                                view: WebView?,
                                request: WebResourceRequest?,
                                error: WebResourceError?,
                            ) {
                                if (request?.isForMainFrame == true) {
                                    pageError = error?.description?.toString() ?: "Failed to load local workspace"
                                    pageLoading = false
                                }
                            }

                            override fun onReceivedHttpError(
                                view: WebView?,
                                request: WebResourceRequest?,
                                errorResponse: WebResourceResponse?,
                            ) {
                                if (request?.isForMainFrame == true) {
                                    pageError = "Workspace could not load (HTTP ${errorResponse?.statusCode})"
                                    pageLoading = false
                                }
                                Log.w(
                                    "WarkamWebView",
                                    "HTTP response status=" + errorResponse?.statusCode
                                )
                            }
                        }

                        webChromeClient = object : WebChromeClient() {
                            override fun onConsoleMessage(consoleMessage: ConsoleMessage?): Boolean {
                                return true
                            }

                            override fun onShowFileChooser(
                                view: WebView?,
                                filePathCallback: ValueCallback<Array<Uri>>?,
                                fileChooserParams: FileChooserParams?,
                            ): Boolean {
                                if (filePathCallback == null || pendingFileCallback != null) return false
                                pendingFileCallback = filePathCallback
                                return try {
                                    val intent = fileChooserParams?.createIntent()
                                        ?: Intent(Intent.ACTION_GET_CONTENT).apply { type = "*/*" }
                                    // Mixed extensions (source, subtitles, GGUF) may have no MIME mapping.
                                    val types = fileChooserParams?.acceptTypes.orEmpty()
                                        .flatMap { it.split(',') }.map { it.trim() }.filter { it.isNotEmpty() }
                                    if (types.any { !it.contains('/') || it.contains("gguf", true) }) {
                                        intent.type = "*/*"
                                        intent.removeExtra(Intent.EXTRA_MIME_TYPES)
                                    } else if (types.size > 1) {
                                        intent.type = "*/*"
                                        intent.putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
                                    }
                                    val multiple = fileChooserParams?.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE
                                    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
                                    intent.addCategory(Intent.CATEGORY_OPENABLE)
                                    filePicker.launch(intent)
                                    true
                                } catch (_: Exception) {
                                    pendingFileCallback = null
                                    false
                                }
                            }

                            override fun onPermissionRequest(request: PermissionRequest?) {
                                val req = request ?: return
                                val needsAudio = req.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
                                val origin = Uri.parse(baseUrl)
                                if (req.origin.scheme != origin.scheme || req.origin.authority != origin.authority || !needsAudio || pendingAudioRequest != null) {
                                    req.deny()
                                    return
                                }
                                val granted = ContextCompat.checkSelfPermission(
                                    context,
                                    Manifest.permission.RECORD_AUDIO,
                                ) == PackageManager.PERMISSION_GRANTED
                                if (granted) {
                                    req.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
                                } else {
                                    pendingAudioRequest = req
                                    micPermLauncher.launch(Manifest.permission.RECORD_AUDIO)
                                }
                            }
                        }

                        tag = baseUrl
                        webViewRef = this
                        loadUrl(baseUrl)
                    }
                },
                update = { view ->
                    if (!visible) view.clearFocus()
                    view.visibility = if (visible) View.VISIBLE else View.INVISIBLE
                    if (view.tag != baseUrl) {
                        view.tag = baseUrl
                        view.loadUrl(baseUrl)
                    }
                },
            )

            if (visible && pageLoading && pageError == null) {
                Box(
                    modifier = Modifier.fillMaxSize().background(WarkamObsidian.copy(alpha = 0.65f)),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = WarkamAccent, strokeWidth = 2.dp)
                }
            }

            if (visible && pageError != null) {
                Column(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .padding(24.dp)
                        .border(1.dp, WarkamSlate, RoundedCornerShape(12.dp))
                        .background(WarkamGraphite, RoundedCornerShape(12.dp))
                        .padding(16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(pageError ?: "Load error", color = WarkamWarn, fontSize = 13.sp)
                    Spacer(Modifier.height(10.dp))
                    Button(
                        onClick = {
                            pageError = null
                            webViewRef?.loadUrl(baseUrl)
                        },
                        colors = ButtonDefaults.buttonColors(containerColor = WarkamAccent, contentColor = WarkamObsidian),
                    ) {
                        Text("Reload Workspace")
                    }
                }
            }
        }
    }
}
