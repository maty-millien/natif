package dev.natif

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.dropWhile
import kotlinx.coroutines.flow.first
import org.json.JSONArray
import org.json.JSONObject

@Composable
internal fun SearchField(page: Node, placeholder: String) {
    Typing(page)
    TextField(
        state = page.field,
        modifier = Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 8.dp).tracked(page),
        placeholder = { Text(placeholder) },
        leadingIcon = { Icon(icon("Search"), null) },
        trailingIcon = {
            if (page.field.text.isNotEmpty()) IconButton(page.field::clearText) { Icon(icon("Close"), "Clear") }
        },
        lineLimits = TextFieldLineLimits.SingleLine,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
        ),
    )
}

@Composable
private fun Typing(node: Node) {
    LaunchedEffect(node) { snapshotFlow { node.field.text.toString() }.collect { node.typed() } }
}

@Composable
private fun Modifier.tracked(node: Node): Modifier {
    val target = remember { FocusRequester() }
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val window = LocalWindowInfo.current
    val ime = WindowInsets.ime
    val density = LocalDensity.current
    val wanted = Natif.wanted === node
    LaunchedEffect(wanted) {
        if (!wanted) return@LaunchedEffect
        snapshotFlow { window.isWindowFocused }.first { it }
        target.requestFocus()
        keyboard?.show()
        Natif.wanted = null
    }
    LaunchedEffect(node.focused) {
        if (!node.focused) return@LaunchedEffect
        snapshotFlow { ime.getBottom(density) > 0 }.dropWhile { !it }.first { !it }
        focus.clearFocus()
    }
    DisposableEffect(node) { onDispose { Natif.focus(node, false) } }
    return focusRequester(target).onFocusChanged {
        if (it.hasFocus) Natif.blur = { focus.clearFocus() }
        Natif.focus(node, it.hasFocus)
    }
}

@Composable
private fun Described(node: Node, style: Style, modifier: Modifier, box: @Composable (Modifier) -> Unit) {
    val inner = Modifier.boundedHeight(style)
        .then(style.height?.let { Modifier.height(it) } ?: Modifier)
        .about(node)
        .then(node.error?.let { Modifier.semantics { error(it) } } ?: Modifier)
    Layout({
        box(inner)
        Note(node)
    }, modifier) { parts, limits ->
        fun note(width: Int) = parts.getOrNull(1)?.measure(Constraints.fixedWidth(width))
        val early = if (limits.hasFixedWidth) note(limits.maxWidth) else null
        val used = early?.height ?: 0
        val most = if (limits.hasBoundedHeight) max(0, limits.maxHeight - used) else Constraints.Infinity
        val field = parts[0].measure(limits.copy(minHeight = max(0, limits.minHeight - used), maxHeight = most))
        val note = early ?: note(field.width)
        layout(field.width, field.height + (note?.height ?: 0)) {
            field.place(0, 0)
            note?.place(0, field.height)
        }
    }
}

private fun CharSequence.letters() = Character.codePointCount(this, 0, length)

@Composable
private fun Note(node: Node) {
    val error = node.error
    val text = error ?: node.props["Help"] as String?
    val most = node.props["MaxLength"]
    val counted = node.props["Counter"] == true
    if (text == null && !counted) return
    val theme = MaterialTheme.colorScheme
    val style = MaterialTheme.typography.bodySmall
    Row(Modifier.padding(16.dp, 4.dp, 16.dp, 0.dp), Arrangement.spacedBy(16.dp)) {
        Text(
            text.orEmpty(),
            if (error == null) Modifier.weight(1f) else Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            if (error == null) theme.onSurfaceVariant else theme.error,
            style = style,
        )
        if (counted) {
            val count = node.field.text.letters()
            Text(if (most == null) "$count" else "$count/$most", color = theme.onSurfaceVariant, style = style)
        }
    }
}

private class Limits(val whole: Boolean, val most: Int?) : InputTransformation {
    override fun TextFieldBuffer.transformInput() {
        if (whole) (length - 1 downTo 0).forEach { if (charAt(it) !in '0'..'9') replace(it, it + 1, "") }
        val extra = asCharSequence().letters() - (most ?: return)
        if (extra <= 0 || changes.changeCount == 0) return
        val added = changes.getRange(changes.changeCount - 1)
        val cut = min(extra, asCharSequence().subSequence(added.min, added.max).letters())
        replace(Character.offsetByCodePoints(asCharSequence(), added.max, -cut), added.max, "")
    }
}

@Composable
internal fun FieldView(node: Node, style: Style, modifier: Modifier) {
    Typing(node)
    val input = node.props["Input"]
    val multiline = input == "Multiline"
    val returnKey = node.props["ReturnKey"]
    val controller = LocalSoftwareKeyboardController.current
    val submit = KeyboardActionHandler {
        node.typed()
        Natif.submitted(node.id)
        if (returnKey != "Next" && Natif.wanted == null) controller?.hide()
    }
    val keyboard = when (input) {
        "Email" -> KeyboardType.Email
        "Number" -> KeyboardType.Decimal
        "Url" -> KeyboardType.Uri
        "Password" -> KeyboardType.Password
        "Phone" -> KeyboardType.Phone
        "Whole", "Code" -> KeyboardType.Number
        else -> KeyboardType.Text
    }
    val filled = when (node.props["Autofill"] ?: input) {
        "Username" -> ContentType.Username
        "Password" -> ContentType.Password
        "NewPassword" -> ContentType.NewPassword
        "Name" -> ContentType.PersonFullName
        "FirstName" -> ContentType.PersonFirstName
        "LastName" -> ContentType.PersonLastName
        "Email" -> ContentType.EmailAddress
        "Phone" -> ContentType.PhoneNumber
        "Street" -> ContentType.AddressStreet
        "City" -> ContentType.AddressLocality
        "PostalCode" -> ContentType.PostalCode
        "Country" -> ContentType.AddressCountry
        "Code" -> ContentType.SmsOtpCode
        else -> null
    }
    val options = KeyboardOptions(
        capitalization = when (node.props["Capitals"]) {
            "Never" -> KeyboardCapitalization.None
            "Sentences" -> KeyboardCapitalization.Sentences
            "Words" -> KeyboardCapitalization.Words
            "All" -> KeyboardCapitalization.Characters
            else -> KeyboardCapitalization.Unspecified
        },
        autoCorrectEnabled = node.props["Correction"] as Boolean?,
        keyboardType = keyboard,
        imeAction = when {
            multiline -> ImeAction.Default
            returnKey == "Next" -> ImeAction.Next
            returnKey == "Go" -> ImeAction.Go
            returnKey == "Search" -> ImeAction.Search
            returnKey == "Send" -> ImeAction.Send
            else -> ImeAction.Done
        },
    )
    val limits = Limits(input == "Whole", (node.props["MaxLength"] as Number?)?.toInt())
    val focused = node.focused
    val visible = remember { BringIntoViewRequester() }
    val keyboardHeight = WindowInsets.ime.getBottom(LocalDensity.current)
    LaunchedEffect(focused, keyboardHeight) { if (focused) visible.bringIntoView() }
    val shape = style.shapeOr(OutlinedTextFieldDefaults.shape)
    val danger = MaterialTheme.colorScheme.error.takeIf { node.error != null }
    val line = style.border?.takeUnless { it.isEven }
    val side = danger ?: if (focused) MaterialTheme.colorScheme.primary else line?.color?.now()
    val stroke = style.stroke()?.takeUnless { focused && node.props["Watched"] != true }?.marked(danger)
    val color = style.color?.now() ?: Color.Unspecified
    val background = style.background?.now() ?: Color.Unspecified
    val border = if (stroke == null && line == null) danger ?: Color.Unspecified else Color.Transparent
    val colors = OutlinedTextFieldDefaults.colors(
        focusedTextColor = color,
        unfocusedTextColor = color,
        disabledTextColor = style.whenDisabled(color),
        focusedContainerColor = background,
        unfocusedContainerColor = background,
        disabledContainerColor = background,
        focusedBorderColor = border,
        unfocusedBorderColor = border,
        disabledBorderColor = border,
    )
    val padding = style.paddingOr(OutlinedTextFieldDefaults.contentPadding())
    Described(node, style, modifier.bringIntoViewRequester(visible)) { inner ->
        val box = inner.tracked(node)
            .then(if (stroke == null) Modifier else Modifier.border(stroke, shape))
            .sides(line, shape, side)
            .then(filled?.let { Modifier.semantics { contentType = it } } ?: Modifier)
        if (keyboard == KeyboardType.Password) {
            OutlinedSecureTextField(
                node.field,
                box,
                node.enabled,
                textStyle = font(style),
                placeholder = { Text(node.placeholder) },
                inputTransformation = limits,
                keyboardOptions = options,
                onKeyboardAction = submit,
                shape = shape,
                colors = colors,
                contentPadding = padding,
            )
        } else {
            OutlinedTextField(
                node.field,
                box,
                node.enabled,
                textStyle = font(style),
                placeholder = { Text(node.placeholder) },
                inputTransformation = limits,
                keyboardOptions = options,
                onKeyboardAction = if (multiline) null else submit,
                lineLimits = if (multiline) TextFieldLineLimits.MultiLine(3, 8) else TextFieldLineLimits.SingleLine,
                shape = shape,
                colors = colors,
                contentPadding = padding,
            )
        }
    }
}

private fun BorderStroke.marked(danger: Color?) = if (danger == null) this else copy(brush = SolidColor(danger))

@Composable
private fun PickerButton(node: Node, style: Style, modifier: Modifier, value: String?, icon: String, open: () -> Unit) {
    val theme = MaterialTheme.colorScheme
    val muted = if (value == null && node.enabled) theme.onSurfaceVariant else Color.Unspecified
    val background = style.background?.now() ?: Color.Transparent
    val danger = theme.error.takeIf { node.error != null }
    val line = style.border?.takeUnless { it.isEven }
    val shape = style.shapeOr(OutlinedTextFieldDefaults.shape)
    OutlinedButton(
        open,
        modifier.heightIn(min = 56.dp).sides(line, shape, danger ?: line?.color?.now())
            .semantics { stateDescription = value ?: node.placeholder },
        node.enabled,
        shape,
        ButtonDefaults.outlinedButtonColors(
            background,
            style.color?.now() ?: theme.onSurface,
            background,
            style.whenDisabled(style.color?.now()),
        ),
        border = if (line == null) (style.stroke() ?: BorderStroke(1.dp, theme.outline)).marked(danger) else null,
        contentPadding = style.paddingOr(PaddingValues(16.dp)),
    ) {
        Text(value ?: node.placeholder, Modifier.weight(1f), muted, style = font(style))
        Icon(icon(icon), null)
    }
}

@Composable
internal fun SelectView(node: Node, style: Style, modifier: Modifier) {
    var open by remember { mutableStateOf(false) }
    val options = (node.props["Options"] as JSONArray).items<String>()
    val choice = node.props["Choice"] as? Int
    Described(node, style, modifier) { inner ->
        Box(inner, propagateMinConstraints = true) {
            PickerButton(node, style, Modifier, choice?.let(options::get), "Down") { open = true }
            DropdownMenu(open, { open = false }) {
                options.forEachIndexed { index, option ->
                    DropdownMenuItem(
                        { Text(option) },
                        {
                            open = false
                            node.props["Choice"] = index
                            Natif.chosen(node.id, index)
                        },
                        trailingIcon = { if (index == choice) Icon(icon("Check"), null) },
                    )
                }
            }
        }
    }
}

private const val DAY = 86_400_000L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DateView(node: Node, style: Style, modifier: Modifier) {
    var open by rememberSaveable { mutableStateOf(false) }
    val date = (node.props["Value"] as String?)?.ifEmpty { null }?.let(LocalDate::parse)
    val text = date?.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))
    Described(node, style, modifier) { PickerButton(node, style, it, text, "Calendar") { open = true } }
    if (!open) return
    val picker = rememberDatePickerState(date?.let { it.toEpochDay() * DAY })
    DatePickerDialog(
        onDismissRequest = { open = false },
        confirmButton = {
            TextButton({
                open = false
                picker.selectedDateMillis?.let { node.change(LocalDate.ofEpochDay(it.floorDiv(DAY)).toString()) }
            }) { Text(stringResource(android.R.string.ok)) }
        },
        dismissButton = {
            TextButton({ open = false }) { Text(stringResource(android.R.string.cancel)) }
        },
    ) { DatePicker(picker) }
}

@Composable
internal fun SliderView(node: Node, style: Style, modifier: Modifier) {
    val range = node.props["Range"] as? JSONObject ?: return
    val (min, max, step) = listOf("min", "max", "step").map(range::getDouble)
    var dragged by remember { mutableStateOf<Double?>(null) }
    val accent = style.color?.now() ?: MaterialTheme.colorScheme.primary
    Slider(
        value = (dragged ?: (node.props["Number"] as? Number)?.toDouble() ?: min).toFloat(),
        onValueChange = {
            val value = if (step == 0.0) it.toDouble() else min + ((it - min) / step).roundToInt() * step
            if (value != dragged) Natif.slid(node.id, value)
            dragged = value
        },
        modifier = modifier,
        enabled = node.enabled,
        valueRange = min.toFloat()..max.toFloat(),
        steps = if (step == 0.0) 0 else (((max - min) / step).roundToInt() - 1).coerceAtLeast(0),
        onValueChangeFinished = { dragged = null },
        colors = SliderDefaults.colors(
            thumbColor = accent,
            activeTrackColor = accent,
            disabledThumbColor = style.whenDisabled(style.color?.now()),
            disabledActiveTrackColor = style.whenDisabled(style.color?.now()),
        ),
    )
}
