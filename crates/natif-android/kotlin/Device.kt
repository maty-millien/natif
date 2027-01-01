package dev.natif

import android.Manifest.permission.*
import android.annotation.SuppressLint
import android.app.ActivityManager
import android.app.UiModeManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ActivityInfo
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.location.Location
import android.location.LocationManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Log
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.location.LocationManagerCompat
import java.io.File
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.math.max
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject

private const val LONGEST = 2048f

internal class Refusal(message: String) : Exception(message)

object Device {
    var activity: MainActivity? = null
    var result = CompletableDeferred<Any?>()
    private val scope = MainScope()
    private val turn = Mutex()
    private var network: Int? = null
    private var active: Boolean? = null
    private var orientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    internal val app get() = Storage.app!!
    val photos get() = File(app.cacheDir, "photos")

    fun shown(on: Boolean) {
        if (on == active || !on && turn.isLocked) return
        active = on
        Natif.active(on)
    }

    @SuppressLint("HardwareIds")
    fun describe(): JSONObject {
        val about = app.packageManager.getPackageInfo(app.packageName, 0)
        val memory = ActivityManager.MemoryInfo()
        app.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
        val kind = when {
            app.packageManager.hasSystemFeature(PackageManager.FEATURE_PC) -> "Computer"
            app.resources.configuration.smallestScreenWidthDp >= 600 -> "Tablet"
            else -> "Phone"
        }
        return JSONObject(
            mapOf(
                "system_version" to Build.VERSION.RELEASE,
                "kind" to kind,
                "model" to Build.MODEL,
                "memory" to memory.totalMem,
                "id" to Settings.Secure.getString(app.contentResolver, Settings.Secure.ANDROID_ID),
                "app_version" to about.versionName,
                "app_build" to "${about.longVersionCode}",
            ),
        )
    }

    fun force(mode: String) {
        if (Build.VERSION.SDK_INT < 31) {
            activity?.recreate()
            return
        }
        val night = when (mode) {
            "Dark" -> UiModeManager.MODE_NIGHT_YES
            "Light" -> UiModeManager.MODE_NIGHT_NO
            else -> UiModeManager.MODE_NIGHT_AUTO
        }
        app.getSystemService(UiModeManager::class.java).setApplicationNightMode(night)
    }

    fun turn(way: String) {
        orientation = when (way) {
            "Portrait" -> ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT
            "Landscape" -> ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE
            else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        hold()
    }

    fun hold() {
        activity?.requestedOrientation = orientation
    }

    fun watchNetwork() {
        val manager = app.getSystemService(ConnectivityManager::class.java)
        fun tell(now: NetworkCapabilities?) {
            val kind = when {
                now == null -> 3
                now.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> 0
                now.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> 1
                else -> 2
            }
            if (kind == network) return
            network = kind
            Natif.network(kind)
        }
        tell(manager.getNetworkCapabilities(manager.activeNetwork))
        manager.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: android.net.Network, now: NetworkCapabilities) = tell(now)
            override fun onLost(network: android.net.Network) = tell(null)
        }, Handler(Looper.getMainLooper()))
    }

    fun ask(id: Int, name: String) = reply(id) {
        permit(name)
        ""
    }

    fun check(id: Int, name: String) = reply(id) { state(name) }

    fun link(id: Int, address: String) = reply(id) { show(Intent(Intent.ACTION_VIEW, Uri.parse(address).normalizeScheme())) }

    fun settings(id: Int) = reply(id) {
        show(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", app.packageName, null)))
    }

    internal fun show(screen: Intent): String {
        try {
            (activity ?: throw Refusal("unavailable")).startActivity(screen)
        } catch (_: ActivityNotFoundException) {
            throw Refusal("unavailable")
        }
        return ""
    }

    fun photo(id: Int, source: String) = reply(id) {
        val uri = if (source == "Camera") {
            permit("Camera")
            photos.mkdirs()
            val target = FileProvider.getUriForFile(app, "${app.packageName}.natif", File(photos, "camera"))
            target.takeIf { launch({ camera }, target) == true }
        } else {
            launch({ library }, PickVisualMediaRequest(ImageOnly)) as Uri?
        }
        withContext(Dispatchers.IO) { shrink(uri ?: throw Refusal("cancelled")) }
    }

    @SuppressLint("MissingPermission")
    fun locate(id: Int) = reply(id) {
        permit("Location")
        val manager = app.getSystemService(LocationManager::class.java)
        val providers = manager.getProviders(true) - LocationManager.PASSIVE_PROVIDER
        if (providers.isEmpty()) throw Refusal("unavailable")
        val place = withTimeoutOrNull(15_000) {
            suspendCancellableCoroutine<Location> { waiting ->
                val signal = CancellationSignal()
                waiting.invokeOnCancellation { signal.cancel() }
                providers.forEach { provider ->
                    LocationManagerCompat.getCurrentLocation(manager, provider, signal, app.mainExecutor) {
                        if (it != null && waiting.isActive) waiting.resume(it)
                    }
                }
            }
        } ?: throw Refusal("unavailable")
        "${place.latitude},${place.longitude}"
    }

    internal fun reply(id: Int, action: suspend () -> String) = scope.launch {
        val answer = runCatching { action() }
        val error = answer.exceptionOrNull()
        if (error != null && error !is Refusal) Log.e("natif", "The request to the phone failed", error)
        val text = answer.getOrNull() ?: (error as? Refusal)?.message ?: "unavailable"
        Natif.replied(id, answer.isSuccess, text.encodeToByteArray())
    }

    internal suspend fun <T> launch(launcher: MainActivity.() -> ActivityResultLauncher<T>, input: T) = turn.withLock {
        result = CompletableDeferred()
        try {
            (activity ?: throw Refusal("unavailable")).launcher().launch(input)
        } catch (_: ActivityNotFoundException) {
            throw Refusal("unavailable")
        }
        result.await()
    }

    private fun wanted(name: String) = when (name) {
        "Camera" -> arrayOf(CAMERA)
        "Microphone" -> arrayOf(RECORD_AUDIO)
        "Location" -> arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)
        else -> arrayOf(POST_NOTIFICATIONS)
    }

    private fun refused(name: String) = "refused $name".encodeToByteArray()

    private fun state(name: String): String {
        val wanted = wanted(name)
        val declared = app.packageManager.getPackageInfo(app.packageName, PackageManager.GET_PERMISSIONS).requestedPermissions
        if (declared?.contains(wanted[0]) != true) {
            Log.e("natif", "Add ${name.lowercase()} to [package.metadata.natif.permissions] in Cargo.toml")
            return "undeclared"
        }
        if (name == "Notifications" && Build.VERSION.SDK_INT < 33) {
            return if (NotificationManagerCompat.from(app).areNotificationsEnabled()) "granted" else "blocked"
        }
        return when {
            wanted.any { ContextCompat.checkSelfPermission(app, it) == PackageManager.PERMISSION_GRANTED } -> "granted"
            activity?.shouldShowRequestPermissionRationale(wanted[0]) == true -> "denied"
            Storage.load(true, refused(name)) == null -> "unasked"
            else -> "blocked"
        }
    }

    internal suspend fun permit(name: String) {
        val before = state(name)
        if (before == "granted") return
        val system = name == "Notifications" && Build.VERSION.SDK_INT < 33
        if (before == "undeclared" || system) throw Refusal(before)
        launch({ permissions }, wanted(name))
        val after = state(name)
        if (after == "granted") return
        if (after == "denied") Storage.save(true, refused(name), refused(name))
        throw Refusal(if (after == "blocked") after else "denied")
    }

    private fun shrink(uri: Uri): String {
        val source = ImageDecoder.createSource(app.contentResolver, uri)
        val bitmap = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            val scale = LONGEST / max(info.size.width, info.size.height)
            if (scale < 1) decoder.setTargetSize((info.size.width * scale).toInt(), (info.size.height * scale).toInt())
        }
        photos.mkdirs()
        val photo = File(photos, "${UUID.randomUUID()}.jpg")
        photo.outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, 90, it) }
        return Uri.fromFile(photo).toString()
    }
}
