package dev.natif

import android.app.Application
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.*
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

object Natif {
    val tabs = mutableStateListOf<Tab>()
    val alerts = mutableStateListOf<JSONObject>()
    var tab by mutableIntStateOf(0)
    var theme by mutableStateOf(JSONObject())
    var mode by mutableStateOf("System")
    var panel by mutableStateOf<Sheet?>(null)
    var toast by mutableStateOf<JSONObject?>(null)
    var error by mutableStateOf<String?>(null)
    var wanted by mutableStateOf<Node?>(null)
    var blur = {}
    private val nodes = HashMap<Int, Node>()
    private val main = Handler(Looper.getMainLooper())
    private var asked = 0L

    init {
        System.loadLibrary("app")
    }

    @JvmStatic private external fun start()
    @JvmStatic external fun tap(id: Int)
    @JvmStatic external fun doubleTapped(id: Int)
    @JvmStatic external fun longPressed(id: Int)
    @JvmStatic external fun touched(id: Int, kind: Int, on: Boolean)
    @JvmStatic external fun dark(on: Boolean)
    @JvmStatic external fun input(id: Int, text: ByteArray)
    @JvmStatic external fun submitted(id: Int)
    @JvmStatic private external fun focused(id: Int, on: Boolean)
    @JvmStatic private external fun pulled(id: Int)
    @JvmStatic external fun swiped(row: Int, index: Int)
    @JvmStatic external fun toggled(id: Int, on: Boolean)
    @JvmStatic external fun chosen(id: Int, index: Int)
    @JvmStatic external fun slid(id: Int, value: Double)
    @JvmStatic external fun replied(id: Int, ok: Boolean, text: ByteArray)
    @JvmStatic external fun happened(id: Int, ok: Boolean, text: ByteArray)
    @JvmStatic private external fun woken(id: Int)
    @JvmStatic private external fun work(work: ByteArray): ByteArray
    @JvmStatic private external fun row(list: Int, index: Int): Int
    @JvmStatic private external fun freeRow(row: Int)
    @JvmStatic private external fun popped()
    @JvmStatic private external fun panelClosed()
    @JvmStatic private external fun leaving()
    @JvmStatic private external fun selected(tab: Int)
    @JvmStatic external fun open(path: ByteArray)
    @JvmStatic external fun resized(width: Float, height: Float, top: Float, end: Float, bottom: Float, start: Float, density: Float)
    @JvmStatic external fun network(kind: Int)
    @JvmStatic external fun active(on: Boolean)
    @JvmStatic external fun located(locale: ByteArray)
    @JvmStatic private external fun fetched(id: Int, status: Int, headers: ByteArray, body: ByteArray)
    @JvmStatic private external fun answered(alert: Int, button: Int)

    fun launch(app: Application): Boolean {
        if (Storage.app != null) return false
        Storage.app = app
        Device.photos.deleteRecursively()
        Files.picked.deleteRecursively()
        Network.prepareImages(app)
        start()
        Device.watchNetwork()
        return true
    }

    fun back() {
        if (tabs[tab].stack.last().node.guarded) return leave()
        tabs[tab].stack.run { if (size > 1) removeAt(lastIndex) else return }
        popped()
    }

    fun leave() {
        val now = SystemClock.uptimeMillis()
        if (now - asked > 500) main.post { leaving() }
        asked = now
    }

    fun select(index: Int) {
        if (index == tab) return
        tab = index
        selected(index)
    }

    fun closePanel(closed: Sheet) {
        if (panel !== closed) return
        panel = null
        panelClosed()
    }

    fun answer(alert: JSONObject, button: Int) {
        if (alerts.remove(alert)) answered(alert.getInt("id"), button)
    }

    fun endToast(ended: JSONObject, button: Int) {
        if (toast === ended) toast = null
        answered(ended.getInt("id"), button)
    }

    fun focus(node: Node, on: Boolean) {
        if (node.focused == on) return
        node.focused = on
        if (!node.alive) return
        node.typed()
        if (node.kind == "Field") focused(node.id, on)
    }

    fun pull(page: Node) {
        page.props["Refreshing"] = true
        main.postDelayed({ if (page.alive) pulled(page.id) }, 50)
    }

    fun build(list: Node, key: Long, index: Int): Node? {
        if (!list.alive) return null
        val row = list.rows[key]?.takeIf { it.alive } ?: nodes[row(list.id, index)] ?: return null
        list.rows[key] = row
        if (!list.seen.add(key)) settle(row)
        row.uses++
        return row
    }

    private fun settle(node: Node) {
        node.motion = 1f
        node.children.forEach(::settle)
    }

    fun release(list: Node, key: Long, row: Node) {
        if (--row.uses > 0 || !row.alive) return
        list.rows.remove(key)
        freeRow(row.id)
    }

    @JvmStatic fun stop(text: ByteArray) {
        error = text.decodeToString()
    }

    @JvmStatic fun device() = Device.describe().toString().encodeToByteArray()

    @JvmStatic fun format(language: ByteArray, question: ByteArray) =
        Languages.format(language.decodeToString(), question.decodeToString()).encodeToByteArray()

    @JvmStatic fun wake(id: Int) {
        main.post { woken(id) }
    }

    @JvmStatic fun apply(batch: ByteArray) {
        JSONArray(batch.decodeToString()).items<Any>().forEach { op ->
            if (op is JSONObject) op.entry(::apply) else apply(op as String, op)
        }
    }

    private fun apply(name: String, data: Any) {
        val fields = data as? JSONObject ?: JSONObject()
        val items = (data as? JSONArray)?.items<Any>().orEmpty()
        val node = nodes[items.firstOrNull() ?: data]
        when (name) {
            "Theme" -> theme = fields
            "Language" -> Languages.speak(data as String)
            "Words" -> Languages.learn((data as JSONArray).items())
            "Title" -> tabs[items[0] as Int].title = items[1] as String
            "Mode" -> if (mode != data) {
                mode = data as String
                Device.force(mode)
                main.post { Device.activity?.dress() }
            }
            "Create" -> (items[0] as Int).let { nodes[it] = Node(it, items[1] as String) }
            "Orientation" -> Device.turn(data as String)
            "Channels" -> Notices.channels((data as JSONArray).items())
            "Notify" -> Notices.notify(items[0] as Int, items[1] as JSONObject)
            "CancelNotification" -> Notices.cancel(data as? String)
            "PushToken" -> Notices.address(data as Int)
            "Set" -> node?.let { (items[1] as JSONObject).entry(it::set) }
            "Insert" -> nodes.getValue(fields.getInt("child")).let {
                it.parent = nodes.getValue(fields.getInt("parent"))
                it.parent!!.children.add(fields.getInt("index"), it)
            }
            "Remove" -> node?.let {
                it.parent?.children?.remove(it)
                forget(it)
            }
            "Rows" -> node?.run {
                keys = (items[1] as JSONArray).items<Number>().map { it.toLong() }
                seen.retainAll(keys.toSet())
            }
            "Scroll" -> node?.jump = Jump(items[1])
            "Tabs" -> (data as JSONArray).items<JSONObject>().mapTo(tabs) {
                Tab(it.getString("title"), it.get("icon"), page(it))
            }
            "Badge" -> tabs[items[0] as Int].badge = items[1] as? String
            "Select" -> tab = data as Int
            "Push" -> tabs[tab].stack.add(page(fields))
            "Replace" -> tabs[tab].stack.run { set(lastIndex, page(fields, last().full)) }
            "Pop" -> tabs[tab].stack.run { removeAt(lastIndex) }
            "Panel" -> panel = Sheet(node!!, items[1] as JSONObject)
            "ClosePanel" -> panel = null
            "Alert" -> alerts.add(fields)
            "Sheet" -> alerts.add(fields.put("isSheet", true))
            "Toast" -> {
                toast?.let { old -> main.post { endToast(old, 1) } }
                toast = fields
            }
            "Ask" -> Device.ask(items[0] as Int, items[1] as String)
            "Check" -> Device.check(items[0] as Int, items[1] as String)
            "Settings" -> Device.settings(data as Int)
            "Disk" -> (items[1] as JSONObject).entry { action, it -> Files.disk(items[0] as Int, action, it) }
            "Pick" -> Files.pick(items[0] as Int, items[1] as JSONObject)
            "Share" -> Files.share(items[0] as Int, items[1] as JSONObject)
            "Copy" -> (items[1] as JSONObject).entry { kind, it -> Files.copy(items[0] as Int, kind, it as String) }
            "Paste" -> Files.paste(data as Int)
            "Photo" -> Device.photo(items[0] as Int, items[1] as String)
            "Locate" -> Device.locate(data as Int)
            "Link" -> Device.link(items[0] as Int, items[1] as String)
            "Focus" -> {
                wanted = node
                if (data == JSONObject.NULL) main.post { blur() }
            }
            "Wait" -> main.postDelayed({ replied(items[0] as Int, true, ByteArray(0)) }, (items[1] as Number).toLong())
            "Work" -> thread {
                val result = work(items[1].toString().encodeToByteArray())
                main.post { replied(items[0] as Int, true, result) }
            }
            "Call" -> Native.call(items[0] as Int, items[1] as String, items[2] as String)
            "Listen" -> Native.listen(items[0] as Int, items[1] as String, items[2] as String)
            "Unlisten" -> Native.stop(data as Int)
            "Fetch" -> Network.fetch(items[0] as Int, items[1] as JSONObject) { status, headers, body ->
                main.post { fetched(items[0] as Int, status, headers, body) }
            }
            "Abort" -> Network.abort(data as Int)
        }
    }

    private fun page(json: JSONObject, full: Boolean = json.optBoolean("full")) =
        Page(nodes.getValue(json.getInt("screen")), json.getString("path"), full)

    private fun forget(node: Node) {
        nodes.remove(node.id)
        node.alive = false
        (node.children + node.rows.values).forEach(::forget)
    }
}

@Suppress("UNCHECKED_CAST")
internal fun <T> JSONArray.items() = List(length()) { get(it) as T }

internal fun JSONObject.text(name: String) = if (isNull(name)) null else getString(name)

internal fun JSONObject.entry(action: (String, Any) -> Unit) = keys().next().let { action(it, get(it)) }
