package dev.natif

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.lerp
import androidx.compose.ui.util.lerp
import org.json.JSONArray
import org.json.JSONObject

class Rgb(val light: Color, val dark: Color) {
    constructor(json: JSONObject) : this(color(json, "light"), color(json, "dark"))

    val clear get() = Rgb(light.copy(alpha = 0f), dark.copy(alpha = 0f))

    @Composable fun now() = if (isDark()) dark else light
}

@Composable
internal fun isDark() = if (Natif.mode == "System") isSystemInDarkTheme() else Natif.mode == "Dark"

private fun color(json: JSONObject, name: String) = Color(json.getLong(name) or (json.getLong("alpha") shl 24))

class Gradient(val from: Rgb, val to: Rgb, private val direction: String) {
    constructor(json: JSONObject) :
        this(Rgb(json.getJSONObject("from")), Rgb(json.getJSONObject("to")), json.getString("direction"))

    val clear get() = mix(from.clear, to.clear)

    fun mix(from: Rgb, to: Rgb) = Gradient(from, to, direction)

    @Composable fun brush(): Brush {
        val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl && direction != "Down"
        val far = Float.POSITIVE_INFINITY
        val end = if (direction == "Down" || rtl) 0f else far
        val bottom = if (direction == "End") 0f else far
        return Brush.linearGradient(
            listOf(from.now(), to.now()),
            Offset(if (rtl) far else 0f, 0f),
            Offset(end, bottom),
        )
    }
}

class Line(val widths: List<Dp>, val color: Rgb) {
    constructor(json: JSONObject) : this(
        json.getJSONObject("widths").let { widths -> listOf("top", "end", "bottom", "start").map { widths.getDouble(it).dp } },
        Rgb(json.getJSONObject("color")),
    )

    val isEven = widths.distinct().size == 1
}

class Style(private val json: JSONObject = JSONObject()) : Cloneable {
    val padding = json.optJSONObject("padding").let { edges ->
        fun edge(name: String) = (edges?.getDouble(name) ?: 0.0).dp
        PaddingValues(edge("start"), edge("top"), edge("end"), edge("bottom"))
    }
    val gap = (number("gap") ?: 0f).dp
    private val length = json.optJSONObject("width")
    val ratio = number("ratio")
    var width = length?.let { number("Points", it) }?.dp ?: tall(ratio.takeIf { length == null })
        private set
    var percent = length?.let { number("Percent", it) }
        private set
    var height = number("height")?.dp
        private set
    val minWidth = (number("min_width") ?: 0f).dp
    val maxWidth = (number("max_width")?.dp ?: Dp.Infinity).coerceAtLeast(minWidth)
    val minHeight = (number("min_height") ?: 0f).dp
    val maxHeight = (number("max_height")?.dp ?: Dp.Infinity).coerceAtLeast(minHeight)
    val grow = number("grow")?.takeIf { it > 0f }
    val wrap = json.optBoolean("wrap")
    val top = number("top")?.dp
    val end = number("end")?.dp
    val bottom = number("bottom")?.dp
    val start = number("start")?.dp
    val depth = number("depth") ?: 0f
    val pinned = json.optBoolean("pinned")
    val align = json.text("align")
    val justify = json.text("justify")
    var background = color("background")
        private set
    var color = color("color")
        private set
    var corners = json.optJSONObject("corners").let { corners ->
        listOf("top_start", "top_end", "bottom_end", "bottom_start").map { (corners?.getDouble(it) ?: 0.0).dp }
    }
        private set
    var border = json.optJSONObject("border")?.let(::Line)
        private set
    val clip = json.optBoolean("clip")
    val stretch = json.optBoolean("stretch")
    val disabled = json.optBoolean("disabled")
    val italic = json.optBoolean("italic")
    val underline = json.optBoolean("underline")
    val strike = json.optBoolean("strike")
    val uppercase = json.optBoolean("uppercase")
    val lineHeight = number("line_height")
    val letterSpacing = number("letter_spacing")
    val shadow = json.text("shadow")
    val font = json.text("font")
    val weight = json.text("weight")
    val textAlign = json.text("text_align")
    val maxLines = number("max_lines")?.toInt() ?: Int.MAX_VALUE
    val place = when (json.text("place")) {
        "TopStart" -> Alignment.TopStart
        "Top" -> Alignment.TopCenter
        "TopEnd" -> Alignment.TopEnd
        "Start" -> Alignment.CenterStart
        "Center" -> Alignment.Center
        "End" -> Alignment.CenterEnd
        "BottomStart" -> Alignment.BottomStart
        "Bottom" -> Alignment.BottomCenter
        "BottomEnd" -> Alignment.BottomEnd
        else -> null
    }

    val columns = number("columns")?.toInt() ?: 1
    val family = json.text("family")
    val textSize = number("text_size")
    val animate = number("animate")?.toInt()
    val fit = json.text("fit")
    var gradient = json.optJSONObject("gradient")?.let(::Gradient)
        private set
    var opacity = number("opacity") ?: 1f
        private set
    var scale = number("scale") ?: 1f
        private set
    var rotate = number("rotate") ?: 0f
        private set
    var offset = json.optJSONArray("offset")?.let { DpOffset(it.getDouble(0).dp, it.getDouble(1).dp) } ?: DpOffset.Zero
        private set

    fun over(base: Style): Style {
        val merged = JSONObject(base.json.toString())
        json.keys().forEach { if (!json.isNull(it) && (it != "corners" || isRounded)) merged.put(it, json.get(it)) }
        return Style(merged)
    }

    fun after(old: Style, part: Float, still: Boolean) = (clone() as Style).apply {
        opacity = lerp(old.opacity, opacity, part)
        if (still) return@apply
        scale = lerp(old.scale, scale, part)
        rotate = lerp(old.rotate, rotate, part)
        offset = lerp(old.offset, offset, part)
        corners = old.corners.zip(corners) { a, b -> lerp(a, b, part) }
        width = both(old.width, width) { a, b -> lerp(a, b, part) }
        percent = both(old.percent, percent) { a, b -> lerp(a, b, part) }
        height = both(old.height, height) { a, b -> lerp(a, b, part) }
        color = both(old.color, color) { a, b -> mix(a, b, part) }
        border = both(old.border, border) { a, b ->
            Line(a.widths.zip(b.widths) { from, to -> lerp(from, to, part) }, mix(a.color, b.color, part))
        }
        background = both(old.background ?: background?.clear, background ?: old.background?.clear) { a, b -> mix(a, b, part) }
        gradient = both(old.gradient ?: gradient?.clear, gradient ?: old.gradient?.clear) { a, b ->
            b.mix(mix(a.from, b.from, part), mix(a.to, b.to, part))
        }
    }

    private fun mix(a: Rgb, b: Rgb, part: Float) = Rgb(lerp(a.light, b.light, part), lerp(a.dark, b.dark, part))
    private fun <T> both(a: T?, b: T?, mix: (T, T) -> T) = if (a == null || b == null) b else mix(a, b)

    fun paddingOr(default: PaddingValues) = if (padding == PaddingValues()) default else padding
    val isRounded get() = corners.any { it > 0.dp }
    val shape get() = corners.let { (topStart, topEnd, bottomEnd, bottomStart) ->
        RoundedCornerShape(topStart, topEnd, bottomEnd, bottomStart)
    }
    fun whenDisabled(color: Color?) = color?.takeIf { disabled } ?: Color.Unspecified
    fun shapeOr(default: Shape) = if (isRounded) shape else default
    @Composable fun stroke() = border?.takeIf { it.isEven }?.let { BorderStroke(it.widths[0], it.color.now()) }

    private fun tall(ratio: Float?) = ratio?.let { number("height")?.times(it)?.dp }
    private fun number(name: String, from: JSONObject = json) = from.optDouble(name).takeUnless { it.isNaN() }?.toFloat()
    private fun color(name: String) = json.optJSONObject(name)?.let(::Rgb)
}

internal val screenStyle =
    Style(JSONObject("""{"gap":12,"padding":{"top":16,"end":16,"bottom":16,"start":16}}"""))

class Node(val id: Int, val kind: String) {
    var parent: Node? = null
    var alive = true
    var uses = 0
    val rows = HashMap<Long, Node>()
    val seen = HashSet<Long>()
    val children = mutableStateListOf<Node>()
    val props = mutableStateMapOf<String, Any>()
    var keys by mutableStateOf<List<Long>>(emptyList())
    val field = TextFieldState()
    var list = LazyListState()
    var scroll = ScrollState(0)
    val heights = HashMap<Long, Int>()
    var content: LayoutCoordinates? = null
    var top by mutableStateOf<Int?>(null)
    var typical = 0
    var titleHeight = 0
    var opened by mutableStateOf<Node?>(null)
    var jump by mutableStateOf<Jump?>(null)
    var shown = false
    var focused by mutableStateOf(false)
    var motion by mutableFloatStateOf(1f)
    private var old = Style()
    private val touches = HashSet<Int>()

    val text get() = props["Text"] as String? ?: ""
    val placeholder get() = props["Placeholder"] as String? ?: ""
    val icon get() = props["Icon"]
    val label get() = props["Label"] as String?
    val enabled get() = props["Enabled"] != false
    val error get() = props["Error"] as? String
    val guarded get() = props["Guarded"] == true
    val groups get() = (props["Groups"] as JSONArray?)?.items<JSONObject>().orEmpty()
    val tappable get() = props["Tappable"] == true
    val doubleTappable get() = props["DoubleTappable"] == true
    val longPressable get() = props["LongPressable"] == true
    val touchable get() = tappable || doubleTappable || longPressable
    val style get() = props["Style"] as Style?
    val look: Style get() {
        val target = style ?: Style()
        return if (motion == 1f) target else target.after(old, motion, still)
    }
    val page: Node get() = parent?.page ?: this
    val flows get() = page.props["Scrolls"] != false
    val hasList: Boolean get() = kind == "List" || kind in setOf("Col", "Row", "Layers") && children.any { it.hasList }
    val fills get() = hasList && !flows

    fun set(prop: String, value: Any) {
        if (prop == "Search" && value == JSONObject.NULL) {
            props.remove("Search")
            props.remove("Value")
            return field.clearText()
        }
        val style = if (prop == "Style" || prop == "Enter") Style(value as JSONObject) else null
        if (prop == "Enter") {
            motion = 0f
        } else if (style != null && !shown) {
            old = (props["Enter"] as Style?)?.over(style) ?: style
        } else if (style != null) {
            old = look
            motion = if (style.animate == null) 1f else 0f
        }
        props[prop] = style ?: value
        if (prop == "Value" && !field.text.contentEquals(value as String)) {
            field.setTextAndPlaceCursorAtEnd(value)
        }
    }

    fun start(row: Int): Int {
        val titles = groups.count { it.getInt("start") <= row }
        return keys.take(row).sumOf { heights[it] ?: typical } + titles * titleHeight
    }

    fun typed() {
        val text = field.text.toString()
        if (text != (props["Value"] ?: "")) change(text)
    }

    fun touch(kind: Int, on: Boolean) {
        val changed = if (on) touches.add(kind) else touches.remove(kind)
        if (changed && alive) Natif.touched(id, kind, on)
    }

    fun change(text: String) {
        props["Value"] = text
        Natif.input(id, text.encodeToByteArray())
    }
}

class Jump(val goal: Any) {
    private var isNew = true
    val row get() = (goal as? JSONObject)?.getInt("Row")

    fun take() = isNew.also { isNew = false }
}

class Page(val node: Node, val path: String, val full: Boolean)

class Sheet(val node: Node, shape: JSONObject) {
    val sizes = shape.getJSONArray("sizes").items<Any>().ifEmpty { listOf(JSONObject("""{"Share":0.5}"""), "Full") }
    val locked = shape.getBoolean("locked")
}

class Tab(title: String, val icon: Any, root: Page) {
    var title by mutableStateOf(title)
    var badge by mutableStateOf<String?>(null)
    val stack = mutableStateListOf(root)
}
