package dev.natif

import android.util.Log
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage

private fun Modifier.tap(node: Node) = clickable(role = Role.Button) { Natif.tap(node.id) }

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
    val width = style.width ?: square
    val height = style.height ?: square
    val moved = if (style.offset == DpOffset.Zero) outer else outer.offset(style.offset.x, style.offset.y)
    val sized = moved.rotate(style.rotate).scale(style.scale).alpha(style.opacity)
        .then(if (width != null) Modifier.width(width) else Modifier)
        .then(if (height != null) Modifier.height(height) else Modifier)
        .then(if (node.kind == "Icon" && tappable) Modifier.minimumInteractiveComponentSize() else Modifier)
        .then(node.label?.let { Modifier.semantics { contentDescription = it } } ?: Modifier)
    val box = sized.box(node, style, tappable)
    when (node.kind) {
        "Col" -> ColView(node.children, style, box)
        "Row" -> RowView(
            node.children,
            style,
            if (node.props["Scrolls"] == true) box.horizontalScroll(node.scroll) else box,
        )
        "Grid" -> GridView(node.children, style, box)
        "Layers" -> LayersView(node.children, box)
        "Text" -> Text(
            node.text,
            if (style.font == "Title" || style.font == "Display") box.semantics { heading() } else box,
            color = style.color?.now() ?: Color.Unspecified,
            style = font(style),
            maxLines = style.maxLines,
            overflow = TextOverflow.Ellipsis,
        )
        "Button" -> ButtonView(node, style, sized)
        "Field" -> FieldView(node, style, sized)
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
        "Select" -> SelectView(node, style, sized)
        "Date" -> DateView(node, style, sized)
        "Native" -> NativeView(node, if (style.height == null) box.height(200.dp) else box)
        "Image" -> AsyncImage(
            node.props["Source"],
            null,
            box.background(MaterialTheme.colorScheme.surfaceVariant),
            contentScale = ContentScale.Crop,
        )
        "Icon" -> Icon(icon(node.icon!!), null, box, style.color?.now() ?: LocalContentColor.current)
        "Spinner" -> CircularProgressIndicator(sized, style.color?.now() ?: MaterialTheme.colorScheme.primary)
        "List" -> ListView(node, sized)
    }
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
    fontWeight = when (style.weight) {
        "Regular" -> FontWeight.Normal
        "Medium" -> FontWeight.Medium
        "Semibold" -> FontWeight.SemiBold
        "Bold" -> FontWeight.Bold
        else -> null
    },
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
    val component = components[name]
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
    LazyColumn(modifier.fillMaxSize(), list.list) {
        items(keys.size, { keys[it] }) { index ->
            val row = remember { LiveRow(list, keys[index], index) }.node ?: return@items
            val tap = if (row.tappable) Modifier.tap(row) else Modifier
            Column(Modifier.animateItem().then(tap)) {
                Box(Modifier.heightIn(min = 56.dp).padding(16.dp, 12.dp), Alignment.CenterStart) {
                    NodeView(row, Modifier.fillMaxWidth(), tappable = false)
                }
                HorizontalDivider()
            }
        }
    }
}
