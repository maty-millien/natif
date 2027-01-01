package dev.natif

import android.text.format.DateFormat
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import org.json.JSONObject

private const val DAY = 86_400_000L

private fun day(text: String?) = runCatching { LocalDate.parse(text) }.getOrNull()
private fun time(text: String?) = runCatching { LocalTime.parse(text) }.getOrNull()
private fun day(millis: Long) = LocalDate.ofEpochDay(millis.floorDiv(DAY)).toString()
private val LocalDate.millis get() = toEpochDay() * DAY

private class Bounds(val min: String?, val max: String?) {
    fun hold(value: String) =
        (min == null || value.take(min.length) >= min) && (max == null || value.take(max.length) <= max)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DateView(node: Node, style: Style, modifier: Modifier) {
    val context = LocalContext.current
    val moment = node.props["Moment"] as JSONObject?
    val kind = moment?.getString("kind") ?: "Date"
    val bounds = Bounds(moment?.text("min"), moment?.text("max"))
    val value = node.props["Value"] as String? ?: ""
    val days = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM)
    val hours = DateTimeFormatter.ofPattern(
        DateFormat.getBestDateTimePattern(context.resources.configuration.locales[0], if (DateFormat.is24HourFormat(context)) "Hm" else "hm"),
    )
    val parts = value.split('/', 'T')
    val shown = parts.mapNotNull { day(it)?.format(days) ?: time(it)?.format(hours) }
    val text = shown.joinToString(if (kind == "DateRange") " - " else ", ").ifEmpty { null }
    var step by rememberSaveable { mutableStateOf<String?>(null) }
    var chosen by rememberSaveable { mutableStateOf("") }
    Described(node, style, modifier) {
        PickerButton(node, style, it, text, if (kind == "Time") "Clock" else "Calendar") {
            step = if (kind == "DateTime") "Date" else kind
        }
    }
    val close = { step = null }
    when (step) {
        "Date" -> DayDialog(day(parts[0]), bounds, close) {
            if (kind == "DateTime") {
                chosen = it + "T"
                step = "Time"
            } else {
                close()
                node.change(it)
            }
        }
        "Time" -> TimeDialog(time(parts.last()), { bounds.hold(chosen + it) }, close) {
            close()
            node.change(chosen + it)
            chosen = ""
        }
        "DateRange" -> RangeDialog(day(parts[0]), day(parts.last()), bounds, close) {
            close()
            node.change(it)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
private fun days(bounds: Bounds) = object : SelectableDates {
    private val inside = Bounds(bounds.min?.take(10), bounds.max?.take(10))

    override fun isSelectableDate(utcTimeMillis: Long) = inside.hold(day(utcTimeMillis))
    override fun isSelectableYear(year: Int) =
        Bounds(bounds.min?.take(4), bounds.max?.take(4)).hold("$year".padStart(4, '0'))
}

private fun month(bounds: Bounds): Long {
    val today = LocalDate.now()
    val (min, max) = day(bounds.min?.take(10)) to day(bounds.max?.take(10))
    return (if (min != null && today < min) min else if (max != null && today > max) max else today).millis
}

@Composable
private fun Ok(enabled: Boolean, action: () -> Unit) =
    TextButton(action, enabled = enabled) { Text(stringResource(android.R.string.ok)) }

@Composable
private fun Cancel(action: () -> Unit) = TextButton(action) { Text(stringResource(android.R.string.cancel)) }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DayDialog(day: LocalDate?, bounds: Bounds, close: () -> Unit, done: (String) -> Unit) {
    val picker = rememberDatePickerState(day?.millis, day?.millis ?: month(bounds), selectableDates = remember { days(bounds) })
    val chosen = picker.selectedDateMillis?.let(::day)
    DatePickerDialog(close, { Ok(true) { if (chosen == null) close() else done(chosen) } }, dismissButton = { Cancel(close) }) {
        DatePicker(picker)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TimeDialog(time: LocalTime?, holds: (String) -> Boolean, close: () -> Unit, done: (String) -> Unit) {
    val start = time ?: remember { LocalTime.now() }
    val picker = rememberTimePickerState(start.hour, start.minute, DateFormat.is24HourFormat(LocalContext.current))
    val chosen = "%02d:%02d".format(java.util.Locale.ROOT, picker.hour, picker.minute)
    DatePickerDialog(close, { Ok(holds(chosen)) { done(chosen) } }, dismissButton = { Cancel(close) }) {
        Box(Modifier.fillMaxWidth().padding(24.dp, 24.dp, 24.dp, 0.dp), Alignment.Center) { TimePicker(picker) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RangeDialog(start: LocalDate?, end: LocalDate?, bounds: Bounds, close: () -> Unit, done: (String) -> Unit) {
    val picker = rememberDateRangePickerState(
        start?.millis, end?.millis, start?.millis ?: month(bounds), selectableDates = remember { days(bounds) },
    )
    val (from, to) = picker.selectedStartDateMillis to picker.selectedEndDateMillis
    DatePickerDialog(
        close,
        { Ok(from != null && to != null) { done(day(from!!) + "/" + day(to!!)) } },
        dismissButton = { Cancel(close) },
    ) { DateRangePicker(picker, Modifier.weight(1f).padding(top = 16.dp)) }
}
