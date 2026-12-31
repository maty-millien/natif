package dev.kit

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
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
import androidx.compose.material3.*
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.adaptive.navigationsuite.*
import androidx.compose.runtime.*
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import kotlinx.coroutines.launch
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    val permissions = registerForActivityResult(RequestMultiplePermissions()) { Device.result.complete(true) }
    val camera = registerForActivityResult(TakePicture()) { Device.result.complete(it) }
    val library = registerForActivityResult(PickVisualMedia()) { Device.result.complete(it) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Device.activity = this
        val fresh = Kit.launch(application)
        Kit.resized(resources.configuration.screenWidthDp.toFloat())
        if (savedInstanceState == null) {
            follow(intent)
        } else if (fresh) {
            savedInstanceState.getString("path")?.let { Kit.open(it.encodeToByteArray()) }
        }
        setContent { App() }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("path", Kit.tabs[Kit.tab].stack.last().path)
    }

    override fun onDestroy() {
        super.onDestroy()
        if (Device.activity === this) Device.activity = null
    }

    private fun follow(intent: Intent) {
        val link = intent.data?.takeIf { intent.action == Intent.ACTION_VIEW } ?: return
        val host = if (link.scheme == "https") "" else link.encodedAuthority.orEmpty()
        val path = "/" + (host + link.encodedPath.orEmpty()).trimStart('/')
        Kit.open((path + link.encodedQuery?.let { "?$it" }.orEmpty()).encodeToByteArray())
    }
}

@Composable
fun App() {
    MaterialTheme(colors(), typography = typography()) {
        Sections()
        Panel()
        Kit.alerts.firstOrNull()?.let { Popup(it) }
    }
}

@Composable
internal fun colors(): ColorScheme {
    @Composable fun get(name: String) = Rgb(Kit.theme.getJSONObject(name)).now()
    val accent = get("accent")
    val surface = get("surface")
    val background = get("background")
    val foreground = get("foreground")
    val border = get("border")
    return (if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()).copy(
        primary = accent,
        onPrimary = get("on_accent"),
        secondaryContainer = accent.copy(alpha = 0.16f).compositeOver(surface),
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
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Sections() {
    val adaptive = NavigationSuiteScaffoldDefaults.navigationSuiteType(currentWindowAdaptiveInfo())
    val hidden = Kit.tabs.size == 1 || WindowInsets.isImeVisible
    BackHandler(Kit.tab != 0 && Kit.tabs[Kit.tab].stack.size == 1) { Kit.select(0) }
    NavigationSuiteScaffold(
        navigationItems = {
            Kit.tabs.forEachIndexed { index, tab ->
                NavigationSuiteItem(
                    selected = index == Kit.tab,
                    onClick = { Kit.select(index) },
                    icon = { Icon(icon(tab.icon), null) },
                    label = { Text(tab.title, maxLines = 1) },
                )
            }
        },
        navigationSuiteType = if (hidden) NavigationSuiteType.None else adaptive,
    ) {
        Crossfade(Kit.tab) { Stack(Kit.tabs[it].stack) }
    }
}

@Composable
private fun Stack(stack: SnapshotStateList<Page>) {
    NavDisplay(
        backStack = stack,
        onBack = Kit::back,
        transitionSpec = {
            slideIntoContainer(SlideDirection.Start) { it / 8 } + fadeIn() togetherWith fadeOut()
        },
        popTransitionSpec = {
            fadeIn() togetherWith slideOutOfContainer(SlideDirection.End) { it / 8 } + fadeOut()
        },
    ) { page ->
        NavEntry(page, page.node.id) {
            PageView(page.node, WindowInsets.systemBars.union(WindowInsets.displayCutout)) {
                if (page !== stack.first()) IconButton(Kit::back) { Icon(icon("Back"), "Back") }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Panel() {
    val sheet = rememberModalBottomSheetState()
    val scope = rememberCoroutineScope()
    var shown by remember { mutableStateOf(Kit.panel) }
    LaunchedEffect(Kit.panel) {
        if (Kit.panel == null) sheet.hide()
        shown = Kit.panel
    }
    val panel = shown ?: return
    ModalBottomSheet(
        { Kit.closePanel(panel) },
        sheetState = sheet,
        containerColor = MaterialTheme.colorScheme.background,
        contentWindowInsets = { WindowInsets(0) },
    ) {
        key(panel.id) {
            PageView(panel, WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)) {
                IconButton({ scope.launch { sheet.hide() }.invokeOnCompletion { Kit.closePanel(panel) } }) {
                    Icon(icon("Close"), "Close")
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PageView(page: Node, bars: WindowInsets, navigation: @Composable () -> Unit) {
    val (actions, content) = page.children.partition { it.kind == "Action" }
    Scaffold(
        topBar = {
            Column(Modifier.windowInsetsPadding(bars.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))) {
                TopAppBar(
                    title = { Text(page.text, Modifier.semantics { heading() }, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    navigationIcon = navigation,
                    actions = {
                        actions.forEach {
                            IconButton({ Kit.tap(it.id) }, enabled = it.enabled) { Icon(icon(it.icon!!), it.label) }
                        }
                    },
                    windowInsets = WindowInsets(0),
                )
                (page.props["Search"] as String?)?.let { SearchField(page, it) }
            }
        },
        contentWindowInsets = bars,
    ) { insets ->
        val style = page.style ?: screenStyle
        val padding = style.padding
        val side = LocalLayoutDirection.current
        val gutter = Modifier.padding(padding.calculateStartPadding(side), 0.dp, padding.calculateEndPadding(side), 0.dp)
        val frame = Modifier.fillMaxSize().padding(insets).consumeWindowInsets(insets).imePadding()
            .then(if (page.props["Scrolls"] == false) Modifier else Modifier.verticalScroll(page.scroll))
            .padding(
                top = if (content.firstOrNull()?.fills == true) 0.dp else padding.calculateTopPadding(),
                bottom = if (content.lastOrNull()?.fills == true) 0.dp else padding.calculateBottomPadding(),
            )
        ColView(content, style, frame, gutter)
    }
}

@Composable
private fun Popup(alert: JSONObject) {
    val buttons = alert.getJSONArray("buttons").items<JSONObject>()
    val cancel = buttons.indexOfFirst { it.getString("role") == "Cancel" }
    val message = alert.getString("message")
    AlertDialog(
        onDismissRequest = { Kit.answer(alert, if (cancel < 0) buttons.lastIndex else cancel) },
        title = { Text(alert.getString("title")) },
        text = if (message.isEmpty()) null else ({ Text(message) }),
        confirmButton = {
            FlowRow {
                buttons.forEachIndexed { index, button ->
                    val danger = button.getString("role") == "Danger"
                    val color = MaterialTheme.colorScheme.run { if (danger) error else primary }
                    TextButton(
                        { Kit.answer(alert, index) },
                        colors = ButtonDefaults.textButtonColors(contentColor = color),
                    ) { Text(button.getString("title")) }
                }
            }
        },
    )
}
