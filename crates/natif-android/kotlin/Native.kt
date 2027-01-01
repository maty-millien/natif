package dev.natif

import android.app.Activity
import android.app.Application
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json

internal typealias Component = @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit

@Serializable(BytesSerializer::class)
class Bytes(val value: ByteArray)

internal object BytesSerializer : KSerializer<Bytes> {
    override val descriptor = String.serializer().descriptor
    override fun serialize(encoder: Encoder, value: Bytes) =
        encoder.encodeString(Base64.encodeToString(value.value, Base64.NO_WRAP))
    override fun deserialize(decoder: Decoder) = Bytes(Base64.decode(decoder.decodeString(), Base64.DEFAULT))
}

class NatifApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        startPackages(Native.also { it.app = this })
    }
}

object Native {
    lateinit var app: Application
        internal set
    val activity: Activity? get() = Device.activity
    internal val components = HashMap<String, Component>()
    private val functions = HashMap<String, suspend (String) -> String>()
    private val sources = HashMap<String, (String, (Result<String>) -> Unit) -> () -> Unit>()
    private val stops = HashMap<Int, () -> Unit>()
    private val scope = MainScope()
    private val main = Handler(Looper.getMainLooper())

    inline fun <reified Input, reified Output> function(name: String, noinline action: suspend (Input) -> Output) =
        add(name) { encode(action(decode<Input>(it))) }

    inline fun <reified Input, reified Event> events(
        name: String,
        noinline start: (Input, send: (Event) -> Unit) -> () -> Unit,
    ) = addSource(name) { input, send -> start(decode<Input>(input)) { send(runCatching { encode(it) }) } }

    @PublishedApi internal fun add(name: String, function: suspend (String) -> String) = unique(functions, name, function)

    @PublishedApi internal fun addSource(name: String, source: (String, (Result<String>) -> Unit) -> () -> Unit) =
        unique(sources, name, source)

    @PublishedApi internal inline fun <reified T> decode(text: String): T =
        if (T::class == Unit::class) Unit as T else Json.decodeFromString(text)

    @PublishedApi internal inline fun <reified T> encode(value: T) =
        if (value == Unit) "null" else Json.encodeToString(value)

    internal fun add(components: Map<String, Component>) = components.forEach { unique(this.components, it.key, it.value) }

    private fun <T> unique(all: HashMap<String, T>, name: String, value: T) =
        check(all.put(name, value) == null) { "Two native components, functions or events are named $name" }

    internal fun call(id: Int, name: String, input: String) {
        scope.launch {
            val answer = runCatching { (functions[name] ?: missing(name))(input) }
            Natif.replied(id, answer.isSuccess, text(answer))
        }
    }

    internal fun listen(id: Int, name: String, input: String) {
        fun happened(event: Result<String>) {
            main.post { Natif.happened(id, event.isSuccess, text(event)) }
        }
        runCatching { stops[id] = (sources[name] ?: missing(name))(input, ::happened) }
            .onFailure { happened(Result.failure(it)) }
    }

    internal fun stop(id: Int) {
        stops.remove(id)?.invoke()
    }

    private fun missing(name: String): Nothing = error("No native function or event is named $name")

    private fun text(result: Result<String>) = result.getOrElse {
        Log.w("natif", "The native code failed", it)
        it.message ?: it.toString()
    }.encodeToByteArray()
}
