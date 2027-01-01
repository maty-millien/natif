package dev.natif

import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.icu.text.DateFormat
import android.icu.text.NumberFormat
import android.icu.text.PluralRules
import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.AbsoluteUnit
import android.icu.text.RelativeDateTimeFormatter.Direction
import android.icu.text.RelativeDateTimeFormatter.RelativeUnit
import android.icu.text.SimpleDateFormat
import android.icu.util.Currency
import android.os.Build
import android.os.LocaleList
import android.text.format.DateFormat as SystemFormat
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.util.Date
import java.util.Locale
import kotlin.math.abs
import org.json.JSONArray
import org.json.JSONObject

object Languages {
    private var language: String? = null
    private var words by mutableStateOf(emptyMap<String, String>())
    private var told = ""
    val locale get() = language?.let(::locale) ?: wanted()[0]

    private fun wanted(): List<Locale> {
        val system = Resources.getSystem().configuration.locales
        val chosen = if (Build.VERSION.SDK_INT < 33) LocaleList.getEmptyLocaleList()
        else Native.app.getSystemService(LocaleManager::class.java).applicationLocales
        return listOf(chosen, system).flatMap { all -> List(all.size()) { all[it] } }.distinct()
    }

    private fun region() = Resources.getSystem().configuration.locales[0].country

    private fun locale(language: String): Locale {
        val locale = Locale.forLanguageTag(language)
        return if (locale.country.isEmpty()) Locale.Builder().setLocale(locale).setRegion(region()).build() else locale
    }

    private fun describe() =
        JSONArray(listOf(region(), JSONArray(wanted().map { it.toLanguageTag() }))).toString().also { told = it }

    fun tell() {
        val before = told
        val now = describe()
        if (now != before) Natif.located(now.encodeToByteArray())
    }

    fun word(name: String) = words[name] ?: name

    fun learn(pairs: List<JSONArray>) {
        words = pairs.associate { it.getString(0) to it.getString(1) }
    }

    fun speak(name: String) {
        if (name == language) return
        language = name
        Device.activity?.let { if (it.resources.configuration.locales[0] != locale) it.recreate() }
    }

    fun dress(config: Configuration) {
        val all = LocaleList(*(listOf(locale) + wanted()).distinct().toTypedArray())
        LocaleList.setDefault(all)
        config.setLocales(all)
    }

    fun format(name: String, question: String): String {
        if (question == "\"Locale\"") return describe()
        val value = JSONObject(question)
        val kind = value.keys().next()
        val fields = value.optJSONObject(kind) ?: JSONObject()
        return runCatching { write(kind, value, fields, locale(name)) }.getOrElse { "${fields.opt("value") ?: value.get(kind)}" }
    }

    private fun write(kind: String, value: JSONObject, fields: JSONObject, locale: Locale) = when (kind) {
        "Number" -> number(NumberFormat.getInstance(locale), fields)
        "Percent" -> NumberFormat.getPercentInstance(locale).format(value.getDouble(kind))
        "Money" -> NumberFormat.getCurrencyInstance(locale)
            .apply { currency = Currency.getInstance(fields.getString("currency")) }.format(fields.getDouble("value"))
        "Date" -> date(LocalDate.parse(fields.getString("value")), fields.getString("style"), locale)
        "Time" -> time(LocalTime.parse(value.getString(kind)), locale)
        "DateTime" -> {
            val skeleton = mapOf("Short" to "yMd", "Medium" to "yMMMd", "Long" to "yMMMMd").getValue(fields.getString("style"))
            write(LocalDateTime.parse(fields.getString("value")), skeleton + hours(), locale)
        }
        "Ago" -> ago(value.getLong(kind), locale)
        else -> PluralRules.forLocale(locale).select(value.getDouble(kind))
    }

    private fun number(format: NumberFormat, fields: JSONObject): String {
        if (!fields.isNull("decimals")) {
            format.minimumFractionDigits = fields.getInt("decimals")
            format.maximumFractionDigits = fields.getInt("decimals")
        }
        return format.format(fields.getDouble("value"))
    }

    private fun hours() = if (SystemFormat.is24HourFormat(Native.app)) "Hm" else "hm"

    private fun moment(time: LocalDateTime) = Date.from(time.atZone(ZoneId.systemDefault()).toInstant())

    private fun write(time: LocalDateTime, skeleton: String, locale: Locale) =
        SimpleDateFormat(SystemFormat.getBestDateTimePattern(locale, skeleton), locale).format(moment(time))

    fun date(day: LocalDate, style: String = "Medium", locale: Locale = this.locale): String {
        val length = mapOf("Short" to DateFormat.SHORT, "Medium" to DateFormat.MEDIUM, "Long" to DateFormat.LONG).getValue(style)
        return DateFormat.getDateInstance(length, locale).format(moment(day.atTime(12, 0)))
    }

    fun time(time: LocalTime, locale: Locale = this.locale) = write(LocalDate.of(2000, 1, 1).atTime(time), hours(), locale)

    private fun ago(seconds: Long, locale: Locale): String {
        val format = RelativeDateTimeFormatter.getInstance(locale)
        val units = listOf(
            31_536_000L to RelativeUnit.YEARS,
            2_592_000L to RelativeUnit.MONTHS,
            604_800L to RelativeUnit.WEEKS,
            86_400L to RelativeUnit.DAYS,
            3_600L to RelativeUnit.HOURS,
            60L to RelativeUnit.MINUTES,
            1L to RelativeUnit.SECONDS,
        )
        val (length, unit) = units.find { abs(seconds) >= it.first } ?: return format.format(Direction.PLAIN, AbsoluteUnit.NOW)
        return format.format((abs(seconds) / length).toDouble(), if (seconds > 0) Direction.LAST else Direction.NEXT, unit)
    }
}
