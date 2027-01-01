package dev.natif

import android.graphics.BitmapFactory
import android.util.Log
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.layout.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

private fun Modifier.tap(node: Node) = clickable(role = Role.Button) { Natif.tap(node.id) }

internal fun Modifier.labeled(node: Node) =
    then(node.label?.let { Modifier.semantics { contentDescription = it } } ?: Modifier)

@Composable
private fun Modifier.box(node: Node, style: Style, tappable: Boolean): Modifier {
    val shape = RoundedCornerShape(style.radius)
    val elevation = when (style.shadow) {
        "Sm" -> 1.dp
        "Md" -> 4.dp
        "Lg" -> 10.dp
        else -> 0.dp
    }
    return shadow(elevation, shape)
        .then(if (style.radius > 0.dp) Modifier.clip(shape) else Modifier)
        .background(style.background?.now() ?: Color.Transparent)
        .then(style.gradient?.let { Modifier.background(it.brush()) } ?: Modifier)
        .then(style.stroke()?.let { Modifier.border(it, shape) } ?: Modifier)
        .then(if (tappable) Modifier.tap(node) else Modifier)
        .padding(style.padding)
}

@Composable
internal fun NodeView(node: Node, outer: Modifier, tappable: Boolean = node.tappable) {
    node.shown = true
    if (node.motion < 1f) Motion(node)
    val style = node.look
    val square = if (node.kind == "Icon") 24.dp else null
    val width = style.width ?: square.takeIf { style.percent == null }
    val height = style.height ?: square
    val moved = if (style.offset == DpOffset.Zero) outer else outer.offset(style.offset.x, style.offset.y)
    val placed = moved.zIndex(style.depth).rotate(style.rotate).scale(style.scale).alpha(style.opacity).boundedWidth(style)
        .then(if (width != null) Modifier.width(width) else Modifier)
    val sized = placed.boundedHeight(style)
        .then(if (height != null) Modifier.height(height) else Modifier)
        .then(if (node.kind == "Icon" && tappable) Modifier.minimumInteractiveComponentSize() else Modifier)
        .labeled(node)
    val spills = style.maxHeight != Dp.Infinity && !node.fills && node.kind in setOf("Col", "Row", "Grid", "Text")
    val box = sized.box(node, style, tappable).then(if (spills) Modifier.spilling() else Modifier)
    when (node.kind) {
        "Col" -> ColView(node.children, style, box)
        "Row" -> RowView(
            node.children,
            style,
            if (node.props["Scrolls"] == true) box.horizontalScroll(node.scroll) else box,
        )
        "Grid" -> GridView(node.children, style, box)
        "Layers" -> LayersView(node.children, box)
        "Text" -> TextView(node, style, box)
        "Button" -> ButtonView(node, style, sized)
        "Field" -> FieldView(node, style, placed)
        "Toggle" -> Switch(
            node.props["On"] == true,
            {
                node.props["On"] = it
                Natif.toggled(node.id, it)
            },
            sized,
            enabled = node.enabled,
        )
        "Slider" -> SliderView(node, style, sized)
        "Select" -> SelectView(node, style, placed)
        "Date" -> DateView(node, style, placed)
        "Native" -> NativeView(node, if (style.height == null) box.height(200.dp) else box)
        "Image" -> ImageView(node.props["Source"] as String, style, box)
        "Icon" -> Icon(icon(node.icon!!), null, box, style.color?.now() ?: LocalContentColor.current)
        "Spinner" -> CircularProgressIndicator(sized, style.color?.now() ?: MaterialTheme.colorScheme.primary)
        "List" -> ListView(node, sized)
    }
}

@Composable
private fun TextView(node: Node, style: Style, modifier: Modifier) {
    val spans = (node.props["Spans"] as JSONArray?)?.items<JSONObject>().orEmpty()
    val color = style.color?.now() ?: LocalContentColor.current
    val looks = spans.map { span ->
        val look = Style(span.getJSONObject("style"))
        val sized = look.font != null || look.textSize != null
        SpanStyle(
            look.color?.now() ?: Color.Unspecified,
            if (sized) font(look).fontSize else TextUnit.Unspecified,
            weight(look),
            fontFamily = family(look.family),
        )
    }
    val icons = spans.indices.filter { !spans[it].isNull("icon") }.associate { index ->
        "$index" to InlineTextContent(Placeholder(1.2.em, 1.2.em, PlaceholderVerticalAlign.TextCenter)) {
            Icon(icon(spans[index].get("icon")), null, Modifier.fillMaxSize(), looks[index].color.takeOrElse { color })
        }
    }
    val content = buildAnnotatedString {
        append(node.text)
        spans.forEachIndexed { index, span ->
            val write: AnnotatedString.Builder.() -> Unit = {
                if ("$index" in icons) appendInlineContent("$index")
                append(span.getString("text"))
            }
            if (span.getBoolean("tappable")) {
                val link = LinkAnnotation.Clickable("$index", TextLinkStyles(looks[index])) { Natif.chosen(node.id, index) }
                withLink(link) { write() }
            } else {
                withStyle(looks[index]) { write() }
            }
        }
    }
    val font = font(style)
    Text(
        content,
        if (style.font == "Title" || style.font == "Display") modifier.semantics { heading() } else modifier,
        color = color,
        style = if (looks.any { it.fontSize.isSpecified }) font.copy(lineHeight = TextUnit.Unspecified) else font,
        maxLines = style.maxLines,
        overflow = TextOverflow.Ellipsis,
        inlineContent = icons,
    )
}

@Composable
private fun ImageView(source: String, style: Style, modifier: Modifier) {
    val context = LocalContext.current
    val inside = style.fit == "Inside"
    val natural = style.fit == "Natural"
    val scale = if (inside) ContentScale.Fit else if (natural) ContentScale.None else ContentScale.Crop
    if (source.startsWith("asset:")) {
        val name = source.removePrefix("asset:")
        val image = remember(name) {
            images[name]?.let { BitmapFactory.decodeResource(context.resources, it) }?.asImageBitmap()
        }
        if (image != null) {
            val room = if (inside) modifier.ratio(image.width.toFloat() / image.height) else modifier
            return Image(image, null, room, contentScale = scale)
        }
        LaunchedEffect(name) {
            Log.e("natif", "No image is named $name in assets/images. Write the name without its end, such as .png or @2x")
        }
        return Box(modifier)
    }
    var size by remember(source) { mutableStateOf(Size.Unspecified) }
    val waiting = if (style.fit in setOf(null, "Fill")) modifier.background(MaterialTheme.colorScheme.surfaceVariant) else modifier
    val request = ImageRequest.Builder(context)
    if (source.startsWith("app:")) {
        val file = Files.file(source)
        request.data(file).memoryCacheKey("$file ${file.lastModified()}")
    } else {
        request.data(source)
    }
    if (natural) request.size(coil3.size.Size.ORIGINAL)
    AsyncImage(
        request.build(),
        null,
        if (inside && size.isSpecified) waiting.ratio(size.width / size.height) else waiting,
        onSuccess = { size = it.painter.intrinsicSize },
        contentScale = if (natural) FixedScale(LocalDensity.current.density) else scale,
    )
}

private fun Modifier.ratio(ratio: Float) = layout { image, limits ->
    val height = (limits.maxWidth / ratio).roundToInt().coerceIn(limits.minHeight, limits.maxHeight)
    val room = if (limits.hasFixedWidth) limits.copy(minHeight = height, maxHeight = height) else limits
    val placed = image.measure(room)
    layout(placed.width, placed.height) { placed.place(0, 0) }
}

private fun weight(style: Style) = when (style.weight) {
    "Regular" -> FontWeight.Normal
    "Medium" -> FontWeight.Medium
    "Semibold" -> FontWeight.SemiBold
    "Bold" -> FontWeight.Bold
    else -> null
}

@Composable
internal fun font(style: Style) = when (style.font) {
    "Small" -> MaterialTheme.typography.bodyMedium
    "Large" -> MaterialTheme.typography.titleLarge
    "Title" -> MaterialTheme.typography.headlineSmall
    "Display" -> MaterialTheme.typography.displaySmall
    else -> MaterialTheme.typography.bodyLarge
}.merge(
    fontFamily = family(style.family),
    fontSize = style.textSize?.sp ?: TextUnit.Unspecified,
    lineHeight = style.textSize?.let { (it * 1.3f).sp } ?: TextUnit.Unspecified,
    fontWeight = weight(style),
    textAlign = when (style.textAlign) {
        "Center" -> TextAlign.Center
        "End" -> TextAlign.End
        else -> TextAlign.Start
    },
)

@Composable
private fun ButtonView(node: Node, style: Style, modifier: Modifier) {
    val color = style.color?.now()
    val background = (style.background ?: style.gradient?.from)?.now()
    val shape = style.shapeOr(ButtonDefaults.shape)
    val readable = if ((background ?: Color.Black).luminance() > 0.18f) Color.Black else Color.White
    val target = if (style.gradient == null) LocalMinimumInteractiveComponentSize.current else 0.dp
    CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides target) {
        Button(
            { Natif.tap(node.id) },
            style.gradient?.let { modifier.minimumInteractiveComponentSize().background(it.brush(), shape) } ?: modifier,
            node.enabled,
            shape,
            when {
                background != null -> ButtonDefaults.buttonColors(
                    if (style.gradient == null) background else Color.Transparent,
                    color ?: readable,
                )
                color != null -> ButtonDefaults.textButtonColors(contentColor = color)
                else -> ButtonDefaults.buttonColors()
            },
            border = style.stroke(),
            contentPadding = style.paddingOr(
                when {
                    node.text.isEmpty() -> PaddingValues(8.dp)
                    background == null && color != null -> ButtonDefaults.TextButtonContentPadding
                    else -> ButtonDefaults.ContentPadding
                },
            ),
        ) {
            node.icon?.let { Icon(icon(it), null) }
            if (node.icon != null && node.text.isNotEmpty()) Spacer(Modifier.width(8.dp))
            if (node.text.isNotEmpty()) Text(node.text)
        }
    }
}

@Composable
private fun NativeView(node: Node, modifier: Modifier) {
    val name = node.props["Native"] as String
    val component = Native.components[name]
    if (component == null) {
        LaunchedEffect(name) { Log.e("natif", "No native component is named $name in src/native/android/*.kt") }
        Box(modifier)
    } else {
        component(node.props["Value"] as String? ?: "", { Natif.input(node.id, it.encodeToByteArray()) }, modifier)
    }
}

private class LiveRow(val list: Node, val key: Long, index: Int) : RememberObserver {
    val node = Natif.build(list, key, index)

    override fun onRemembered() = Unit
    override fun onAbandoned() = onForgotten()
    override fun onForgotten() {
        node?.let { Natif.release(list, key, it) }
    }
}

@Composable
private fun ListView(list: Node, modifier: Modifier) {
    val keys = list.keys
    val sized = modifier.then(ListSize)
    if (list.flows) return FlowingList(list, sized)
    LazyColumn(sized.fillMaxSize(), list.list) {
        items(keys.size, { keys[it] }) { ListRow(list, keys[it], it, Modifier.animateItem()) }
    }
}

@Composable
internal fun ListRow(list: Node, key: Long, index: Int, modifier: Modifier = Modifier) {
    val row = remember { LiveRow(list, key, index) }.node ?: return
    Column(if (row.tappable) modifier.tap(row) else modifier) {
        Box(Modifier.heightIn(min = 56.dp).padding(16.dp, 12.dp), Alignment.CenterStart) {
            NodeView(row, Modifier.fillMaxWidth(), tappable = false)
        }
        HorizontalDivider()
    }
}
