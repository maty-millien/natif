package dev.natif

import android.graphics.BitmapFactory
import android.util.Log
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.layout.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import coil3.compose.AsyncImage
import coil3.network.NetworkHeaders
import coil3.network.httpHeaders
import coil3.request.ImageRequest
import coil3.request.crossfade
import java.util.Locale
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

@Composable
internal fun Modifier.sides(line: Line?, shape: Shape, color: Color? = line?.color?.now()): Modifier {
    if (line == null || line.isEven || color == null) return this
    return drawWithContent {
        drawContent()
        val outer = when (val outline = shape.createOutline(size, layoutDirection, this)) {
            is Outline.Rounded -> outline.roundRect
            else -> RoundRect(outline.bounds)
        }
        val (top, end, bottom, start) = line.widths.map { it.toPx() }
        val (left, right) = if (layoutDirection == LayoutDirection.Ltr) start to end else end to start
        fun less(corner: CornerRadius, x: Float, y: Float) = CornerRadius(max(0f, corner.x - x), max(0f, corner.y - y))
        val inner = RoundRect(
            outer.left + left, outer.top + top, outer.right - right, outer.bottom - bottom,
            less(outer.topLeftCornerRadius, left, top),
            less(outer.topRightCornerRadius, right, top),
            less(outer.bottomRightCornerRadius, right, bottom),
            less(outer.bottomLeftCornerRadius, left, bottom),
        )
        val ring = Path().apply {
            fillType = PathFillType.EvenOdd
            addRoundRect(outer)
            addRoundRect(inner)
        }
        drawPath(ring, color)
    }
}

@Composable
private fun Modifier.box(node: Node, style: Style, tappable: Boolean): Modifier {
    val shape = style.shape
    val elevation = when (style.shadow) {
        "Sm" -> 1.dp
        "Md" -> 4.dp
        "Lg" -> 10.dp
        else -> 0.dp
    }
    return shadow(elevation, shape)
        .then(if (style.isRounded || style.clip) Modifier.clip(shape) else Modifier)
        .background(style.background?.now() ?: Color.Transparent)
        .then(style.gradient?.let { Modifier.background(it.brush()) } ?: Modifier)
        .then(style.stroke()?.let { Modifier.border(it, shape) } ?: Modifier)
        .sides(style.border, shape)
        .then(if (tappable) Modifier.touchable(node) else Modifier)
        .padding(style.padding)
}

@Composable
internal fun NodeView(node: Node, outer: Modifier, tappable: Boolean = node.touchable) {
    if ("Badge" !in node.props) return BareView(node, outer, tappable)
    Box(outer, propagateMinConstraints = true) {
        BareView(node, Modifier, tappable)
        (node.props["Badge"] as? String)?.let {
            val out = if (it.isEmpty()) 2.dp else 6.dp
            Box(Modifier.matchParentSize().wrapContentSize(Alignment.TopEnd, unbounded = true).offset(out, -out)) { CountBadge(it) }
        }
    }
}

@Composable
private fun BareView(node: Node, outer: Modifier, tappable: Boolean) {
    node.shown = true
    if (node.motion < 1f) Motion(node)
    val style = node.look
    val square = if (node.kind == "Icon") 24.dp else null
    val width = style.width ?: square.takeIf { style.percent == null }
    val height = style.height ?: square
    val moved = if (style.offset == DpOffset.Zero) outer else outer.offset(style.offset.x, style.offset.y)
    val placed = moved.zIndex(style.depth).rotate(style.rotate).scale(style.scale).alpha(style.opacity).boundedWidth(style)
        .then(if (width != null) Modifier.width(width) else Modifier)
    val sized = placed.then(style.ratio?.takeIf { height == null }?.let(::Ratio) ?: Modifier).boundedHeight(style)
        .then(if (height != null) Modifier.height(height) else Modifier)
        .then(if (node.kind == "Icon" && tappable) Modifier.minimumInteractiveComponentSize() else Modifier)
        .about(node)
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
        "Title" -> RowView(node.children, style, box)
        "Button" -> ButtonView(node, style, sized, clicks(node))
        "Menu" -> MenuView(node, style, sized)
        "Checkbox" -> CheckboxView(node, style, placed)
        "Radio" -> RadioView(node, style, placed)
        "Segments" -> SegmentsView(node, sized)
        "Progress" -> ProgressView(node, style, sized)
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
        "Image" -> ImageView(node.props["Source"] as String, node.props["Loading"] as JSONObject?, style, box)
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
            if (look.italic) FontStyle.Italic else null,
            fontFamily = family(look.family),
            letterSpacing = look.letterSpacing?.sp ?: TextUnit.Unspecified,
            textDecoration = decoration(look),
        )
    }
    val capitals = spans.map { style.uppercase || it.getJSONObject("style").optBoolean("uppercase") }
    val icons = spans.indices.filter { !spans[it].isNull("icon") }.associate { index ->
        "$index" to InlineTextContent(Placeholder(1.2.em, 1.2.em, PlaceholderVerticalAlign.TextCenter)) {
            Icon(icon(spans[index].get("icon")), null, Modifier.fillMaxSize(), looks[index].color.takeOrElse { color })
        }
    }
    val content = buildAnnotatedString {
        append(shown(node.text, style.uppercase))
        spans.forEachIndexed { index, span ->
            val write: AnnotatedString.Builder.() -> Unit = {
                if ("$index" in icons) appendInlineContent("$index")
                append(shown(span.getString("text"), capitals[index]))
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
    val original = if (style.uppercase || true in capitals) node.text + spans.joinToString("") { it.getString("text") } else null
    val heading = style.font == "Title" || style.font == "Display"
    val read = if (original == null && !heading) Modifier else Modifier.semantics {
        if (heading) heading()
        if (node.label == null && original != null) contentDescription = original
    }
    val isLoose = style.lineHeight == null && looks.any { it.fontSize.isSpecified }
    val selectable = node.props["Selectable"] == true
    val view = @Composable { outer: Modifier ->
        Text(
            content,
            outer.then(read),
            color = color,
            style = if (isLoose) font.copy(lineHeight = TextUnit.Unspecified) else font,
            maxLines = style.maxLines,
            overflow = TextOverflow.Ellipsis,
            inlineContent = icons,
        )
    }
    if (selectable) SelectionContainer(modifier) { view(Modifier) } else view(modifier)
}

private fun shown(text: String, uppercase: Boolean) = if (uppercase) text.uppercase(Locale.getDefault()) else text

private fun decoration(style: Style): TextDecoration? {
    val lines = listOfNotNull(
        TextDecoration.Underline.takeIf { style.underline },
        TextDecoration.LineThrough.takeIf { style.strike },
    )
    return if (lines.isEmpty()) null else TextDecoration.combine(lines)
}

private fun TextStyle.dressed(style: Style) = merge(
    fontStyle = if (style.italic) FontStyle.Italic else null,
    letterSpacing = style.letterSpacing?.sp ?: TextUnit.Unspecified,
    textDecoration = decoration(style),
    lineHeight = style.lineHeight?.let { fontSize * it } ?: TextUnit.Unspecified,
)

@Composable
private fun ShippedImage(source: String, style: Style, modifier: Modifier) {
    val context = LocalContext.current
    val name = source.removePrefix("asset:")
    val image = remember(name) {
        drawings[name]?.invoke(context)
            ?: images[name]?.let { BitmapFactory.decodeResource(context.resources, it) }?.let { BitmapPainter(it.asImageBitmap()) }
    }
    if (image != null) {
        val room = if (style.fit == "Inside") modifier.ratio(image.intrinsicSize.width / image.intrinsicSize.height) else modifier
        return Image(image, null, room, contentScale = scale(style))
    }
    LaunchedEffect(name) {
        Log.e("natif", "No image is named $name in assets/images. Write the name without its end, such as .png or @2x")
    }
    Box(modifier)
}

private fun scale(style: Style) = when (style.fit) {
    "Inside" -> ContentScale.Fit
    "Natural" -> ContentScale.None
    else -> ContentScale.Crop
}

@Composable
private fun ImageView(source: String, loading: JSONObject?, style: Style, modifier: Modifier) {
    if (source.startsWith("asset:")) return ShippedImage(source, style, modifier)
    val placeholder = loading?.text("placeholder")
    val preview = loading?.text("preview")
    val failed = loading?.text("failed")
    val fades = loading?.optBoolean("fade") == true
    if (placeholder == null && preview == null && failed == null) return LoadedImage(source, loading, fades, style, modifier)
    var state by remember(source, "${loading.get("headers")}") { mutableStateOf("loading") }
    LaunchedEffect(state) {
        if (state != "loaded") return@LaunchedEffect
        if (fades) delay(300)
        state = "done"
    }
    Box(modifier, propagateMinConstraints = true) {
        when {
            state == "failed" -> if (failed != null) ShippedImage(failed, style, Modifier)
            state == "done" -> Unit
            preview != null -> AsyncImage(preview, null, Modifier.blur(16.dp), contentScale = scale(style))
            placeholder != null -> ShippedImage(placeholder, style, Modifier)
        }
        if (state != "failed") LoadedImage(source, loading, fades, style, Modifier, preview == null && placeholder == null) { state = it }
    }
}

@Composable
private fun LoadedImage(
    source: String,
    loading: JSONObject?,
    fades: Boolean,
    style: Style,
    modifier: Modifier,
    hasBackground: Boolean = true,
    tell: (String) -> Unit = {},
) {
    val context = LocalContext.current
    val inside = style.fit == "Inside"
    val natural = style.fit == "Natural"
    var size by remember(source) { mutableStateOf(Size.Unspecified) }
    val waiting = if (hasBackground && style.fit in setOf(null, "Fill")) modifier.background(MaterialTheme.colorScheme.surfaceVariant) else modifier
    val request = ImageRequest.Builder(context)
    if (source.startsWith("app:")) {
        val file = Files.file(source)
        request.data(file).memoryCacheKey("$file ${file.lastModified()}")
    } else {
        request.data(source)
    }
    val headers = loading?.getJSONArray("headers")?.items<JSONArray>().orEmpty()
    if (source.startsWith("http") && headers.isNotEmpty()) {
        val sent = NetworkHeaders.Builder().apply { headers.forEach { add(it.getString(0), it.getString(1)) } }.build()
        val key = "$source $headers"
        request.httpHeaders(sent).memoryCacheKey(key).diskCacheKey(key)
    }
    if (fades) request.crossfade(300)
    if (natural) request.size(coil3.size.Size.ORIGINAL)
    AsyncImage(
        request.build(),
        null,
        if (inside && size.isSpecified) waiting.ratio(size.width / size.height) else waiting,
        onSuccess = {
            size = it.painter.intrinsicSize
            tell("loaded")
        },
        onError = { tell("failed") },
        contentScale = if (natural) FixedScale(LocalDensity.current.density) else scale(style),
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
).dressed(style)

@Composable
internal fun ButtonView(node: Node, style: Style, modifier: Modifier, tap: () -> Unit) {
    val color = style.color?.now()
    val background = (style.background ?: style.gradient?.from)?.now()
    val shape = style.shapeOr(ButtonDefaults.shape)
    val readable = if ((background ?: Color.Black).luminance() > 0.18f) Color.Black else Color.White
    val isSpecial = style.gradient != null || style.border?.isEven == false
    val target = if (isSpecial) 0.dp else LocalMinimumInteractiveComponentSize.current
    val special = if (isSpecial) Modifier.minimumInteractiveComponentSize().sides(style.border, shape) else Modifier
    val held = modifier.holdable(node).then(special)
    CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides target) {
        Button(
            tap,
            style.gradient?.let { held.background(it.brush(), shape) } ?: held,
            node.enabled,
            shape,
            when {
                background != null -> {
                    val container = if (style.gradient == null) background else Color.Transparent
                    val content = color ?: readable
                    ButtonDefaults.buttonColors(container, content, style.whenDisabled(container), style.whenDisabled(content))
                }
                color != null -> ButtonDefaults.textButtonColors(contentColor = color, disabledContentColor = style.whenDisabled(color))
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
            if (node.text.isNotEmpty()) {
                val read = if (style.uppercase && node.label == null) Modifier.semantics { contentDescription = node.text } else Modifier
                Text(shown(node.text, style.uppercase), read, style = LocalTextStyle.current.dressed(style))
            }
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
