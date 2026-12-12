package dev.agentddp.sample

import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.ui.Alignment
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.text.drawText
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.zIndex
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.viewinterop.AndroidView
import android.content.Context
import android.widget.FrameLayout
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import okhttp3.OkHttpClient
import okhttp3.Request
import kotlin.concurrent.thread

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        addSampleCommands(applicationContext)
        // A deep link (ddpsample://...) shows up as the last action, for `ddp open`.
        val link = intent?.data?.let { "link $it" } ?: "none"
        setContent { MaterialTheme { SampleScreen(link) } }
    }
}

class CoveredActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { SampleScreen() } }
    }
}

/** One shape each through drawWithContent, drawWithCache and text in a Canvas, for the draw recorder. */
class DrawActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val measurer = androidx.compose.ui.text.rememberTextMeasurer()
            Column(Modifier.padding(24.dp)) {
                Box(Modifier.testTag("withContent").size(80.dp).drawWithContent {
                    drawContent()
                    drawCircle(Color.Red, radius = size.minDimension / 4)
                })
                Box(Modifier.testTag("withCache").size(80.dp).drawWithCache {
                    val inset = size.width / 4
                    onDrawBehind { drawRect(Color.Blue, topLeft = Offset(inset, inset), size = size / 2f) }
                })
                Canvas(Modifier.testTag("canvasText").size(160.dp, 40.dp)) {
                    drawText(measurer, "Hello")
                }
                // Draws moved by the DrawScope transform, and a layer dimmed in a graphicsLayer block.
                Canvas(Modifier.testTag("translated").size(80.dp)) {
                    translate(top = 20.dp.toPx()) { drawCircle(Color.Green, radius = 10.dp.toPx(), center = Offset(40.dp.toPx(), 10.dp.toPx())) }
                }
                Canvas(Modifier.testTag("scaled").size(80.dp)) {
                    scale(0.5f, pivot = Offset.Zero) { drawRect(Color.Magenta, size = size) }
                }
                Box(Modifier.testTag("dimmed").size(40.dp).graphicsLayer { alpha = 0.4f }.background(Color.Black))
            }
        }
    }
}

/**
 * A video view playing a 30 s clip, and a platform media session telling the system what plays (the lock screen's
 * now playing): `ddp media` finds both.
 */
class MediaActivity : ComponentActivity() {
    private lateinit var session: android.media.session.MediaSession

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val video = android.widget.VideoView(this)
        video.setVideoURI(android.net.Uri.parse("android.resource://$packageName/${R.raw.clip}"))
        video.setOnPreparedListener { it.isLooping = true }
        setContentView(video)
        video.start()
        session = android.media.session.MediaSession(this, "sample").apply {
            setMetadata(android.media.MediaMetadata.Builder()
                .putString(android.media.MediaMetadata.METADATA_KEY_TITLE, "Sample clip")
                .putString(android.media.MediaMetadata.METADATA_KEY_ARTIST, "agent-ddp")
                .putLong(android.media.MediaMetadata.METADATA_KEY_DURATION, 30_000).build())
            setPlaybackState(android.media.session.PlaybackState.Builder()
                .setState(android.media.session.PlaybackState.STATE_PLAYING, 0, 1f).build())
            isActive = true
        }
    }

    override fun onDestroy() {
        session.release()
        super.onDestroy()
    }
}

/** A thousand rows to scroll through, for `ddp perf`. */
class ListActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                LazyColumn(Modifier.fillMaxWidth()) {
                    items(1000) {
                        Column(Modifier.padding(16.dp)) {
                            Text("Row $it", style = MaterialTheme.typography.titleMedium)
                            Text("Detail for row $it", style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }
        }
    }
}

/** A still screen with a spinner that redraws every frame without changing anything ddp reads, like a looping Lottie. */
class SpinnerActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                Column(Modifier.padding(24.dp)) {
                    CircularProgressIndicator()
                    repeat(30) { Text("Row $it", Modifier.testTag("row$it")) }
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun SampleScreen(initialAction: String = "none") {
    var isSelected by remember { mutableStateOf(false) }
    var lastAction by remember { mutableStateOf(initialAction) }
    var menuOpen by remember { mutableStateOf(false) }
    var isFlashing by remember { mutableStateOf(false) }
    // Planted bug for the v1 proof: a border that exists only while animating.
    val flashBorder by animateDpAsState(if (isFlashing) 4.dp else 0.dp, tween(400), label = "flash")
    var tapCount by remember { mutableStateOf(0) }
    LaunchedEffect(tapCount) {
        if (tapCount == 0) return@LaunchedEffect
        isFlashing = true
        delay(400)
        isFlashing = false
    }
    val slow = tween<Color>(durationMillis = 2000)
    val fill by animateColorAsState(if (isSelected) Color.Blue else Color.White, slow, label = "fill")
    val borderColor by animateColorAsState(if (isSelected) Color(0xFFFFA500) else Color.Blue, slow, label = "border")
    val borderWidth by animateDpAsState(if (isSelected) 6.dp else 2.dp, tween(2000), label = "borderWidth")
    val shape = RoundedCornerShape(12.dp)

    Column(Modifier.fillMaxSize().padding(top = 60.dp), horizontalAlignment = androidx.compose.ui.Alignment.CenterHorizontally) {
        Box(
            Modifier
                .testTag("animatedButton")
                .background(fill, shape)
                .border(borderWidth, borderColor, shape)
                .clickable {
                    isSelected = !isSelected
                    tapCount++
                    Log.i("DDPSample", "animatedButton tapped, selected=$isSelected")
                }
                .padding(horizontal = 32.dp, vertical = 14.dp)
        ) {
            Text(if (isSelected) "Selected" else "Tap me", color = if (isSelected) Color.White else Color.Blue)
        }
        Spacer(Modifier.height(24.dp))
        Text(
            "Flash",
            Modifier.testTag("flashBox").border(flashBorder, Color.Red, RoundedCornerShape(8.dp)).padding(10.dp)
        )
        // a ring flash drawn in a Canvas, alpha read inside the draw lambda.
        val ringAlpha by animateFloatAsState(if (isFlashing) 1f else 0f, tween(400), label = "ring")
        Canvas(Modifier.testTag("ringFlash").size(60.dp)) {
            drawCircle(Color.DarkGray, radius = 6.dp.toPx())
            drawCircle(Color.Magenta, radius = 24.dp.toPx(), alpha = ringAlpha, style = Stroke(3.dp.toPx()))
        }
        Spacer(Modifier.height(24.dp))
        // picked vs unpicked FilterChip fill and border.
        // "Open" has no test tag on purpose, like most chips in a real app.
        var pickedChip by remember { mutableStateOf("Picked") }
        Row {
            listOf("Picked", "Open").forEach { label ->
                FilterChip(
                    selected = pickedChip == label,
                    onClick = { pickedChip = label },
                    label = { Text(label) },
                    modifier = (if (label == "Picked") Modifier.testTag("chipPicked") else Modifier)
                        .padding(horizontal = 4.dp)
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        // a hatch that goes past its card's rounded corners.
        // hatchCard has the bug; clippedCard clips the same hatch to its shape.
        Row {
            listOf("hatchCard" to false, "clippedCard" to true).forEach { (tag, clipped) ->
                val cardShape = RoundedCornerShape(16.dp)
                Box(
                    Modifier.padding(horizontal = 8.dp).testTag(tag)
                        .then(if (clipped) Modifier.clip(cardShape) else Modifier)
                        .background(Color(0xFFEEEEEE), cardShape).size(120.dp, 60.dp)
                ) {
                    Canvas(Modifier.testTag("$tag-hatch").fillMaxSize()) {
                        for (x in 0..size.width.toInt() step 12.dp.toPx().toInt()) {
                            drawLine(Color.Gray, Offset(x.toFloat(), 0f), Offset(x.toFloat(), size.height), 2.dp.toPx())
                        }
                    }
                }
            }
        }
        // An app timeline on the app's own clock port: `ddp time pause/step/seek` freeze, step and rewind it.
        val clockMillis by produceState(0L) { while (true) withFrameMillis { value = sampleClockMillis() } }
        val phase = (clockMillis % 2000) / 2000f
        Box(Modifier.padding(top = 12.dp).width(120.dp)) {
            Box(Modifier.testTag("clockBar").background(Color(0xFFFF9800)).height(8.dp).width(20.dp + 100.dp * phase))
        }
        Spacer(Modifier.height(16.dp))
        LazyColumn(Modifier.fillMaxWidth()) {
            item {
                Box {
                    Text(
                        "Row with context menu",
                        Modifier.testTag("menuRow").fillMaxWidth()
                            .combinedClickable(onClick = {}, onLongClick = { menuOpen = true })
                            .padding(16.dp)
                    )
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        DropdownMenuItem(text = { Text("Rename") }, onClick = { lastAction = "rename"; menuOpen = false })
                        DropdownMenuItem(text = { Text("Delete") }, onClick = { lastAction = "delete"; menuOpen = false })
                    }
                }
            }
            item {
                // An icon button named only by its Icon's contentDescription (TalkBack reads "More"), with a dot drawn
                // over the glyph's top corner.
                Box(Modifier.padding(horizontal = 16.dp)) {
                    IconButton({ lastAction = "more" }) { Icon(Icons.Default.MoreVert, contentDescription = "More") }
                    Box(Modifier.testTag("moreDot").align(Alignment.TopEnd).padding(10.dp).size(10.dp)
                        .background(Color(0xFFFFC107), CircleShape))
                }
            }
            item {
                Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                    // A plain Box with no semantics over a tagged label: only a walk of every layout node sees it.
                    Box {
                        Text("Under a box", Modifier.testTag("boxCovered").padding(4.dp))
                        Box(Modifier.matchParentSize().background(Color(0xFF9E9E9E)))
                    }
                    Spacer(Modifier.width(8.dp))
                    // zIndex: the blue box comes first in code but draws on top of the label.
                    Box {
                        Box(Modifier.zIndex(1f).size(48.dp).background(Color(0xFF3F51B5)))
                        Text("Low z", Modifier.testTag("zCovered").size(48.dp))
                    }
                    Spacer(Modifier.width(8.dp))
                    // Too small to tap comfortably (24 dp, Material asks for 48). Compose widens a touch to 48 dp around
                    // it, so alone it would be fine; its neighbor 2 dp away stops that on one side.
                    Box(Modifier.testTag("smallTarget").size(24.dp).background(Color.LightGray).clickable { lastAction = "small" })
                    Spacer(Modifier.width(2.dp))
                    Box(Modifier.testTag("smallNext").size(24.dp).background(Color.LightGray).clickable { lastAction = "next" })
                    Spacer(Modifier.width(8.dp))
                    Text("Faint text", Modifier.testTag("faintText"), color = Color(0xFFCCCCCC))
                }
            }
            item {
                // Buttons that show but cannot be tapped, for `ddp check tappable` and `ddp tap`.
                val small = PaddingValues(horizontal = 10.dp)
                Row(Modifier.padding(horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Button({ lastAction = "off" }, Modifier.testTag("trapDisabled"), enabled = false, contentPadding = small) { Text("Off") }
                    Box {
                        Button({ lastAction = "under" }, Modifier.testTag("trapCovered"), contentPadding = small) { Text("Under") }
                        // A clear box that takes the touch and draws nothing.
                        Box(Modifier.matchParentSize().pointerInput(Unit) { detectTapGestures {} })
                    }
                    // A parent that eats every touch before its children see it.
                    Box(Modifier.pointerInput(Unit) {
                        awaitPointerEventScope { while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() } }
                    }) {
                        Button({ lastAction = "ignored" }, Modifier.testTag("trapIgnored"), contentPadding = small) { Text("Ignored") }
                    }
                    // A View button outside its parent's bounds: it draws (the parent does not clip) but no touch reaches it.
                    AndroidView({ context ->
                        FrameLayout(context).apply {
                            val parent = FrameLayout(context).apply { clipChildren = false }
                            parent.addView(android.widget.Button(context).apply {
                                text = "Outside"
                                id = R.id.trapOutside
                                setOnClickListener { lastAction = "outside" }
                            }, FrameLayout.LayoutParams(dp(context, 90), dp(context, 48)).apply { leftMargin = dp(context, 24) })
                            addView(parent, FrameLayout.LayoutParams(dp(context, 20), dp(context, 48)))
                        }
                    }, Modifier.size(120.dp, 48.dp))
                }
            }
            item {
                // A parent that keeps every touch for itself (onInterceptTouchEvent), as a "busy" overlay can.
                AndroidView({ context ->
                    BlockingLayout(context).apply {
                        addView(android.widget.Button(context).apply {
                            text = "Blocked"
                            id = R.id.trapIntercepted
                            setOnClickListener { lastAction = "intercepted" }
                        }, FrameLayout.LayoutParams(dp(context, 110), dp(context, 48)))
                    }
                }, Modifier.padding(horizontal = 8.dp).size(110.dp, 48.dp))
            }
            item {
                // Reachable only through accessibility: a screen reader can activate it, and nothing in it takes a touch.
                Text("Only a11y", Modifier.testTag("trapAccessibilityOnly").padding(horizontal = 16.dp, vertical = 8.dp)
                    .semantics { onClick("Activate") { lastAction = "accessibility"; true } })
            }
            item {
                // Actions only a screen reader offers: the app's own two, by label (`ddp activate --action Rename`).
                Text("Row with actions", Modifier.testTag("actionsRow").padding(horizontal = 16.dp, vertical = 8.dp)
                    .semantics {
                        customActions = listOf(
                            CustomAccessibilityAction("Rename") { lastAction = "rename"; true },
                            CustomAccessibilityAction("Delete") { lastAction = "delete"; true },
                        )
                    })
            }
            item {
                // A slider TalkBack moves a step at a time (`ddp activate Volume --action increment`).
                var volume by remember { mutableStateOf(5f) }
                Slider(
                    volume, { volume = it; lastAction = "volume ${it.toInt()}" }, Modifier.testTag("volume").semantics { contentDescription = "Volume" }.padding(horizontal = 16.dp),
                    valueRange = 0f..10f, steps = 9,
                )
            }
            item { Text("Last action: $lastAction", Modifier.padding(16.dp)) }
            item {
                // For `Input` typing: Enter submits and shows the text as the last action.
                var name by remember { mutableStateOf("") }
                TextField(
                    name, { name = it }, Modifier.testTag("nameField").fillMaxWidth().padding(horizontal = 16.dp),
                    placeholder = { Text("Name") }, singleLine = true,
                    keyboardActions = KeyboardActions(onDone = { lastAction = "submit $name" }),
                )
            }
            item {
                Row {
                    Text("Load", Modifier.testTag("netButton").clickable {
                        thread { lastAction = SampleNetwork.load() }
                    }.padding(16.dp))
                    // Planted bug for `ddp check jank`: work on the main thread that misses about 15 refreshes.
                    Text("Busy", Modifier.testTag("busyButton").clickable {
                        Thread.sleep(250)
                        lastAction = "busy"
                    }.padding(16.dp))
                }
            }
            item {
                // A preview whose inside TalkBack never reads: one element "Preview", not the button in it.
                Box(Modifier.padding(16.dp).clearAndSetSemantics { contentDescription = "Preview"; testTag = "previewFrame" }) {
                    Button({ lastAction = "inner" }, Modifier.testTag("previewInner")) { Text("Inner") }
                }
            }
        }
    }
}

class BlockingLayout(context: Context) : FrameLayout(context) {
    override fun onInterceptTouchEvent(event: android.view.MotionEvent) = true
}

private fun dp(context: Context, value: Int) = (value * context.resources.displayMetrics.density).toInt()

/** The sample's network call to a local test server on the host; nothing leaves the machine. */
object SampleNetwork {
    const val DEV_SECRET = "dev-secret-123"
    private val client = observedHttpClient(OkHttpClient.Builder())

    fun load(): String = runCatching {
        val request = Request.Builder().url("http://10.0.2.2:18765/items.json?token=abc&page=1")
            .header("Authorization", "Bearer $DEV_SECRET").header("X-Client", "sample").build()
        client.newCall(request).execute().use { "loaded ${it.code}" }
    }.getOrDefault("load failed")
}
