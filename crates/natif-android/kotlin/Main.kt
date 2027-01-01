package dev.natif

import android.content.Intent
import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.os.Bundle
import android.view.View
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.*
import androidx.compose.animation.AnimatedContentTransitionScope.SlideDirection
import androidx.compose.animation.Crossfade
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.*
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowInsetsCompat
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import kotlin.math.max
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    val permissions = registerForActivityResult(RequestMultiplePermissions()) { Device.result.complete(true) }
    val camera = registerForActivityResult(TakePicture()) { Device.result.complete(it) }
    val library = registerForActivityResult(PickVisualMedia()) { Device.result.complete(it) }
    val document = registerForActivityResult(OpenDocument()) { Device.result.complete(listOfNotNull(it)) }
    val documents = registerForActivityResult(OpenMultipleDocuments()) { Device.result.complete(it) }

    private var wasDark: Boolean? = null
    private var isFresh = false

    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        isFresh = Natif.launch(Native.app)
        if (!isFresh) Languages.tell()
        val night = mapOf("Dark" to Configuration.UI_MODE_NIGHT_YES, "Light" to Configuration.UI_MODE_NIGHT_NO)[Natif.mode]
        val config = Configuration()
        Languages.dress(config)
        if (Build.VERSION.SDK_INT < 31 && night != null) config.uiMode = night
        applyOverrideConfiguration(config)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Device.activity = this
        Device.hold()
        dress()
        measure()
        if (savedInstanceState == null) {
            follow(intent)
        } else if (isFresh) {
            savedInstanceState.getString("path")?.let { Natif.open(it.encodeToByteArray()) }
        }
        setContent { App() }
    }

    fun dress() {
        val isNight = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val dark = if (Natif.mode == "System") isNight else Natif.mode == "Dark"
        enableEdgeToEdge(
            SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark },
            SystemBarStyle.auto(Color.argb(0xE6, 0xFF, 0xFF, 0xFF), Color.argb(0x80, 0x1B, 0x1B, 0x1B)) { dark },
        )
        Natif.theme.optJSONObject("background")?.let {
            window.setBackgroundDrawable(ColorDrawable(Color.BLACK or it.getInt(if (dark) "dark" else "light")))
        }
        if (dark != wasDark) Natif.dark(dark)
        wasDark = dark
    }

    private fun measure() {
        val config = resources.configuration
        val density = resources.displayMetrics.density
        val metrics = if (Build.VERSION.SDK_INT >= 30) windowManager.currentWindowMetrics else null
        val height = metrics?.let { it.bounds.height() / density } ?: config.screenHeightDp.toFloat()
        val insets = if (Build.VERSION.SDK_INT >= 30) metrics?.windowInsets else window.decorView.rootWindowInsets
        val kinds = WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
        val safe = insets?.let { WindowInsetsCompat.toWindowInsetsCompat(it).getInsets(kinds) }
            ?: androidx.core.graphics.Insets.NONE
        val sides = if (config.layoutDirection == View.LAYOUT_DIRECTION_RTL) safe.right to safe.left else safe.left to safe.right
        Natif.resized(
            config.screenWidthDp.toFloat(),
            height,
            safe.top / density,
            sides.second / density,
            safe.bottom / density,
            sides.first / density,
            density,
        )
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        measure()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("path", Natif.tabs.getOrNull(Natif.tab)?.stack?.last()?.path)
    }

    override fun onStart() {
        super.onStart()
        Device.shown(true)
    }

    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations) Device.shown(false)
    }

    override fun onDestroy() {
        super.onDestroy()
        if (Device.activity === this) Device.activity = null
    }

    private fun follow(intent: Intent) {
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        intent.getStringExtra("page")?.let { return Natif.open(it.encodeToByteArray()) }
        val link = intent.data?.takeIf { intent.action == Intent.ACTION_VIEW } ?: return
        val host = if (link.scheme == "https") "" else link.encodedAuthority.orEmpty()
        val path = "/" + (host + link.encodedPath.orEmpty()).trimStart('/')
        Natif.open((path + link.encodedQuery?.let { "?$it" }.orEmpty()).encodeToByteArray())
    }
}

@Composable
fun App() {
    Natif.error?.let { return ErrorScreen(it) }
    MaterialTheme(colors(), typography = typography()) {
        Sections()
        Panel()
        ToastTime()
        Natif.alerts.firstOrNull()?.let { if (it.has("isSheet")) ActionSheet(it) else Popup(it) }
    }
}

@Composable
private fun ErrorScreen(text: String) {
    MaterialTheme(if (isDark()) darkColorScheme() else lightColorScheme()) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.verticalScroll(rememberScrollState()).safeDrawingPadding().padding(16.dp)) {
                Text("The app stopped", style = MaterialTheme.typography.headlineMedium)
                SelectionContainer(Modifier.padding(top = 16.dp)) { Text(text, fontFamily = FontFamily.Monospace) }
            }
        }
    }
}

@Composable
private fun colors(): ColorScheme {
    @Composable fun get(name: String) = Rgb(Natif.theme.getJSONObject(name)).now()
    val accent = get("accent")
    val surface = get("surface")
    val background = get("background")
    val foreground = get("foreground")
    val border = get("border")
    val inverse = Rgb(Natif.theme.getJSONObject("accent")).run { if (isDark()) light else dark }
    val tint = accent.copy(alpha = 0.16f).compositeOver(surface)
    return (if (isDark()) darkColorScheme() else lightColorScheme()).copy(
        primary = accent,
        onPrimary = get("on_accent"),
        primaryContainer = tint,
        onPrimaryContainer = foreground,
        tertiaryContainer = tint,
        onTertiaryContainer = foreground,
        secondaryContainer = tint,
        onSecondaryContainer = foreground,
        secondary = foreground,
        background = background,
        onBackground = foreground,
        surface = background,
        onSurface = foreground,
        surfaceVariant = surface,
        onSurfaceVariant = get("muted"),
        surfaceContainer = surface,
        surfaceContainerHigh = surface,
        surfaceContainerHighest = surface,
        outline = border,
        outlineVariant = border,
        error = get("danger"),
        inverseSurface = foreground,
        inverseOnSurface = background,
        inversePrimary = inverse,
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Sections() {
    val adaptive = NavigationSuiteScaffoldDefaults.navigationSuiteType(currentWindowAdaptiveInfo())
    val hidden = Natif.tabs.size == 1 || WindowInsets.isImeVisible || Natif.tabs[Natif.tab].stack.any { it.full }
    BackHandler(Natif.tab != 0 && Natif.tabs[Natif.tab].stack.size == 1) { Natif.select(0) }
    NavigationSuiteScaffold(
        navigationItems = {
            Natif.tabs.forEachIndexed { index, tab ->
                NavigationSuiteItem(
                    selected = index == Natif.tab,
                    onClick = { Natif.select(index) },
                    icon = { Icon(icon(tab.icon), null) },
                    label = { Text(tab.title, maxLines = 1) },
                    badge = tab.badge?.let { { CountBadge(it) } },
                )
            }
        },
        navigationSuiteType = if (hidden) NavigationSuiteType.None else adaptive,
    ) {
        Box {
            Crossfade(Natif.tab) { Stack(Natif.tabs[it].stack) }
            if (Natif.panel == null) Toast(Modifier.align(Alignment.BottomCenter))
        }
    }
}

@Composable
private fun Stack(stack: SnapshotStateList<Page>) {
    NavDisplay(
        backStack = stack,
        onBack = Natif::back,
        transitionSpec = {
            slideIntoContainer(SlideDirection.Start) { it / 8 } + fadeIn() togetherWith fadeOut()
        },
        popTransitionSpec = {
            fadeIn() togetherWith slideOutOfContainer(SlideDirection.End) { it / 8 } + fadeOut()
        },
    ) { page ->
        NavEntry(page, page.node.id) {
            PageView(page.node, WindowInsets.systemBars.union(WindowInsets.displayCutout)) {
                val first = remember { page === stack.first() }
                BackHandler(page.node.guarded && !first, Natif::leave)
                if (!first) IconButton(Natif::back) { Icon(icon("Back"), Languages.word("Back")) }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PageView(page: Node, bars: WindowInsets, fit: ((Int) -> Unit)? = null, navigation: @Composable () -> Unit) {
    val (parts, views) = page.children.partition { it.kind in setOf("Action", "Title") }
    val (starts, ends) = parts.filter { it.kind == "Action" }.partition { it.props["AtStart"] == true }
    val titleView = parts.find { it.kind == "Title" }
    val (pinned, content) = views.partition { it.style?.pinned == true }
    val header = page.props["Header"] as JSONObject?
    val isLarge = header?.getBoolean("large") == true
    val isHidden = header?.getBoolean("hidden") == true
    val shrinking = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    Scaffold(
        Modifier
            .then(if (isLarge && !isHidden) Modifier.nestedScroll(shrinking.nestedScrollConnection) else Modifier)
            .then(if (isHidden || titleView != null) Modifier.semantics { paneTitle = page.text } else Modifier),
        topBar = {
            Column(Modifier.windowInsetsPadding(bars.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))) {
                val title = @Composable {
                    if (titleView != null) NodeView(titleView, Modifier)
                    else Text(page.text, Modifier.semantics { heading() }, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                val start = @Composable {
                    Row {
                        navigation()
                        starts.forEach { key(it.id) { ActionView(it) } }
                    }
                }
                val end: @Composable RowScope.() -> Unit = { ends.forEach { key(it.id) { ActionView(it) } } }
                val none = WindowInsets(0)
                when {
                    isHidden -> Unit
                    isLarge -> LargeTopAppBar(title, navigationIcon = start, actions = end, windowInsets = none, scrollBehavior = shrinking)
                    else -> TopAppBar(title, navigationIcon = start, actions = end, windowInsets = none)
                }
                (page.props["Search"] as String?)?.let { SearchField(page, it) }
            }
        },
        contentWindowInsets = bars,
    ) { insets ->
        val style = page.style ?: screenStyle
        val padding = style.padding
        val side = LocalLayoutDirection.current
        val gutter = Modifier.padding(padding.calculateStartPadding(side), 0.dp, padding.calculateEndPadding(side), 0.dp)
        val frame = Modifier.fillMaxSize()
            .then(if (page.props["Scrolls"] == false) Modifier else Modifier.verticalScroll(page.scroll))
            .then(if (fit == null) Modifier else Modifier.measured(page, insets, fit))
            .onPlaced { page.content = it }
            .padding(
                top = if (content.firstOrNull()?.fills == true) 0.dp else padding.calculateTopPadding(),
                bottom = if (content.lastOrNull()?.fills == true) 0.dp else padding.calculateBottomPadding(),
            )
        val refreshes = page.props["Refreshable"] == true
        val refreshing = page.props["Refreshing"] == true
        val pull = rememberPullToRefreshState()
        LaunchedEffect(page.jump) {
            val jump = page.jump?.takeIf { it.take() } ?: return@LaunchedEffect
            if (jump.goal == "Top") shrinking.state.heightOffset = 0f
            if (!page.flows) content.firstNotNullOfOrNull { it.findList() }?.jump = Jump(jump.goal) else page.scrollTo {
                if (jump.goal == "Top") 0 else page.scroll.maxValue
            }
        }
        Box(
            Modifier.fillMaxSize().padding(insets).consumeWindowInsets(insets).imePadding()
                .pullToRefresh(refreshing, pull, refreshes) { Natif.pull(page) },
        ) {
            ColView(content, style, frame, gutter)
            pinned.forEach { key(it.id) { FreeView(it, fills = false) } }
            if (refreshes) PullToRefreshDefaults.Indicator(pull, refreshing, Modifier.align(Alignment.TopCenter))
        }
    }
}

private fun Modifier.measured(page: Node, insets: PaddingValues, tell: (Int) -> Unit) = layout { view, limits ->
    val placed = view.measure(limits.copy(minHeight = 0))
    val around = insets.calculateTopPadding() + insets.calculateBottomPadding()
    tell(if (page.flows) placed.height + around.roundToPx() else Int.MAX_VALUE / 2)
    layout(placed.width, max(placed.height, limits.minHeight)) { placed.place(0, 0) }
}

@Composable
private fun Popup(alert: JSONObject) {
    val buttons = alert.getJSONArray("buttons").items<JSONObject>()
    val cancel = buttons.indexOfFirst { it.getString("role") == "Cancel" }
    val message = alert.getString("message")
    AlertDialog(
        onDismissRequest = { Natif.answer(alert, if (cancel < 0) buttons.lastIndex else cancel) },
        title = { Text(alert.getString("title")) },
        text = if (message.isEmpty()) null else ({ Text(message) }),
        confirmButton = {
            FlowRow {
                buttons.forEachIndexed { index, button ->
                    val danger = button.getString("role") == "Danger"
                    val color = MaterialTheme.colorScheme.run { if (danger) error else primary }
                    TextButton(
                        { Natif.answer(alert, index) },
                        colors = ButtonDefaults.textButtonColors(contentColor = color),
                    ) { Text(button.getString("title")) }
                }
            }
        },
    )
}
