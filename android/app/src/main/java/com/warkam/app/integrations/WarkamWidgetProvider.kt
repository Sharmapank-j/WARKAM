package com.warkam.app.integrations

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import com.warkam.app.MainActivity
import com.warkam.app.R

class WarkamWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) {
            updateWidget(context, manager, id, "Tap to open local workspace")
        }
    }

    companion object {
        fun refreshAll(context: Context, statusText: String) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, WarkamWidgetProvider::class.java))
            for (id in ids) {
                updateWidget(context, manager, id, statusText)
            }
        }

        private fun updateWidget(
            context: Context,
            manager: AppWidgetManager,
            widgetId: Int,
            statusText: String,
        ) {
            val views = RemoteViews(context.packageName, R.layout.warkam_widget)
            views.setTextViewText(R.id.widget_status, statusText)
            val pi = PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            views.setOnClickPendingIntent(R.id.widget_root, pi)
            manager.updateAppWidget(widgetId, views)
        }
    }
}
