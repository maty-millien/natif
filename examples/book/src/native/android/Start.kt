package dev.natif

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager

fun start(native: Native) {
    val battery = native.app.getSystemService(BatteryManager::class.java)
    fun level() = battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) / 100.0
    native.function("batteryLevel") { _: Unit -> level() }
    native.events("batteryChanges") { _: Unit, send: (Double) -> Unit ->
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) = send(level())
        }
        native.app.registerReceiver(receiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val stop = { native.app.unregisterReceiver(receiver) }
        stop
    }
}
