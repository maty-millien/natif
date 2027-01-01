package dev.natif

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.TemporalAdjusters.nextOrSame
import org.json.JSONObject

private const val MAIN = "natif"
private const val SOON = 600_000L

class NoticeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.identifier
        if (intent.action == null && id != null) Notices.ring(id) else Notices.restore()
    }
}

object Notices {
    internal var token: suspend () -> String = { throw Refusal("unavailable") }
    private val app get() = Native.app
    private val manager get() = app.getSystemService(NotificationManager::class.java)
    private val alarms get() = app.getSystemService(AlarmManager::class.java)
    private val planned get() = app.getSharedPreferences("natif-notifications", Context.MODE_PRIVATE)
    private val main = Handler(Looper.getMainLooper())

    internal fun channels(channels: List<JSONObject>) = channels.forEach {
        channel(it.getString("id"), it.getString("name"), it.getBoolean("is_urgent"))
    }

    private fun channel(id: String, name: String, isUrgent: Boolean) {
        val weight = if (isUrgent) NotificationManager.IMPORTANCE_HIGH else NotificationManager.IMPORTANCE_DEFAULT
        manager.createNotificationChannel(NotificationChannel(id, name, weight))
    }

    internal fun mainChannel() = channel(MAIN, app.applicationInfo.loadLabel(app.packageManager).toString(), true)

    internal fun address(id: Int) = Device.reply(id) { token() }

    internal fun notify(id: Int, notice: JSONObject) = Device.reply(id) {
        val isNow = notice.get("when") == "Now"
        val time = if (isNow) 0 else next(notice.getJSONObject("when"), System.currentTimeMillis())
        if (time == null) throw Refusal("past")
        Device.permit("Notifications")
        cancelPlan(notice.getString("id"))
        if (isNow) show(notice) else plan(notice, time)
        ""
    }

    internal fun cancel(id: String?) {
        if (id != null) {
            cancelPlan(id)
            return manager.cancel(id, 0)
        }
        planned.all.keys.toList().forEach(::cancelPlan)
        manager.cancelAll()
    }

    private fun next(rule: JSONObject, now: Long): Long? {
        val zone = ZoneId.systemDefault()
        fun millis(moment: LocalDateTime) = moment.atZone(zone).toInstant().toEpochMilli()
        fun first(day: LocalDate, time: String, step: Long): Long {
            val moment = day.atTime(LocalTime.parse(time))
            return millis(moment).takeIf { it > now } ?: millis(moment.plusDays(step))
        }
        val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        val weekly = rule.optJSONObject("Weekly")
        return when {
            rule.has("After") -> now + rule.getLong("After")
            rule.has("At") -> millis(LocalDateTime.parse(rule.getString("At"))).takeIf { it > now }
            weekly != null -> first(today.with(nextOrSame(DayOfWeek.of(weekly.getInt("day")))), weekly.getString("time"), 7)
            else -> first(today, rule.getString("Daily"), 1)
        }
    }

    private fun plan(notice: JSONObject, time: Long) {
        val id = notice.getString("id")
        planned.edit().putString(id, notice.put("time", time).toString()).apply()
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, alarm(id))
        val wait = time - System.currentTimeMillis()
        if (wait < SOON) main.postDelayed({ ring(id) }, wait)
    }

    private fun alarm(id: String): PendingIntent {
        val intent = Intent(app, NoticeReceiver::class.java).setIdentifier(id)
        return PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun cancelPlan(id: String) {
        planned.edit().remove(id).apply()
        alarms.cancel(alarm(id))
    }

    internal fun ring(id: String) {
        val notice = planned.getString(id, null)?.let(::JSONObject) ?: return
        val now = System.currentTimeMillis()
        if (notice.getLong("time") > now) return
        val rule = notice.getJSONObject("when")
        cancelPlan(id)
        show(notice)
        if (rule.has("Daily") || rule.has("Weekly")) plan(notice, next(rule, now)!!)
    }

    internal fun restore() = planned.all.forEach { (id, text) ->
        val notice = JSONObject(text as String)
        val rule = notice.getJSONObject("when")
        val now = System.currentTimeMillis()
        val time = if (rule.has("After")) notice.getLong("time") else next(rule, now) ?: now
        if (time > now) plan(notice, time) else ring(id)
    }

    private fun show(notice: JSONObject) = show(
        notice.getString("id"),
        notice.getString("title"),
        notice.getString("body"),
        notice.text("page"),
        notice.text("channel"),
    )

    @SuppressLint("MissingPermission")
    internal fun show(id: String, title: String, body: String, page: String?, channel: String?) {
        mainChannel()
        val known = channel?.takeIf { manager.getNotificationChannel(it) != null }
        if (channel != null && known == null) Log.w("natif", "No channel is named $channel. Add it with channels at start")
        val about = app.packageManager.getApplicationInfo(app.packageName, PackageManager.GET_META_DATA)
        val open = Intent(app, MainActivity::class.java).setIdentifier(id)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP).putExtra("page", page)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val notification = Notification.Builder(app, known ?: MAIN)
            .setSmallIcon(about.metaData.getInt("com.google.firebase.messaging.default_notification_icon"))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(PendingIntent.getActivity(app, 0, open, flags))
            .setAutoCancel(true)
            .build()
        manager.notify(id, 0, notification)
    }
}
