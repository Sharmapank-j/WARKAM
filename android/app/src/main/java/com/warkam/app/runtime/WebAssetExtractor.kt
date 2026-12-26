package com.warkam.app.runtime

import android.content.Context
import android.content.res.AssetManager
import com.warkam.app.BuildConfig
import com.warkam.app.data.WarkamPrefs
import java.io.File
import java.security.MessageDigest

object WebAssetExtractor {
    private const val ASSET_ROOT = "web"

    fun ensureExtracted(context: Context): File {
        val targetRoot = File(context.filesDir, "web/dist")
        val indexFile = File(targetRoot, "index.html")
        val prefs = WarkamPrefs(context)
        val indexHash = runCatching {
            context.assets.open("$ASSET_ROOT/index.html").use { input ->
                val md = MessageDigest.getInstance("SHA-256")
                val bytes = input.readBytes()
                md.digest(bytes).joinToString("") { "%02x".format(it) }.take(16)
            }
        }.getOrDefault("none")
        val expectedVer = "${BuildConfig.VERSION_NAME}-${BuildConfig.VERSION_CODE}-$indexHash"

        if (indexFile.isFile && prefs.webBundleVersion == expectedVer) {
            return targetRoot
        }

        if (targetRoot.exists()) {
            targetRoot.deleteRecursively()
        }
        targetRoot.mkdirs()

        copyAssetTree(context.assets, ASSET_ROOT, targetRoot)
        prefs.webBundleVersion = expectedVer
        return targetRoot
    }

    private fun copyAssetTree(assets: AssetManager, assetPath: String, destDir: File) {
        val children = assets.list(assetPath) ?: return
        if (children.isEmpty()) {
            destDir.parentFile?.mkdirs()
            assets.open(assetPath).use { input ->
                destDir.outputStream().use { output -> input.copyTo(output) }
            }
            return
        }
        destDir.mkdirs()
        for (child in children) {
            copyAssetTree(assets, "$assetPath/$child", File(destDir, child))
        }
    }
}
