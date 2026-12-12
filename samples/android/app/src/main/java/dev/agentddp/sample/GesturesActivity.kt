package dev.agentddp.sample

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp

/** What `ddp pinch` and `ddp drag --through` are checked on: a box that zooms with two fingers and says its scale, and
 * three zones that say in which order one finger crossed them. */
class GesturesActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { Gestures() } }
    }
}

// The tags are resource ids, so ddp's runner (the accessibility tree) finds the zoom box, which has no text.
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
@androidx.compose.runtime.Composable
private fun Gestures() {
    var zoom by remember { mutableFloatStateOf(1f) }
    var visited by remember { mutableStateOf(listOf<String>()) }
    val zones = remember { mutableMapOf<String, Rect>() }
    Column(Modifier.semantics { testTagsAsResourceId = true }.padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("zoom %.1f".format(zoom), Modifier.testTag("zoomValue"))
        Box(
            Modifier.testTag("zoomBox").fillMaxWidth().height(240.dp).background(Color(0xFFDDE7F0))
                .transformable(rememberTransformableState { change, _, _ -> zoom *= change }),
        )
        Text("visited: " + visited.joinToString(","), Modifier.testTag("visited"))
        Row(
            Modifier.fillMaxWidth().height(160.dp).pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val path = mutableListOf<String>()
                    fun mark(at: androidx.compose.ui.geometry.Offset) {
                        val zone = zones.entries.firstOrNull { it.value.contains(at) }?.key
                        if (zone != null && path.lastOrNull() != zone) path += zone
                    }
                    mark(down.position)
                    do {
                        val event = awaitPointerEvent()
                        event.changes.forEach { mark(it.position) }
                    } while (event.changes.any { it.pressed })
                    visited = path
                }
            },
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            listOf("A", "B", "C").forEach { name ->
                Box(
                    Modifier.testTag("zone$name").size(72.dp).background(Color(0xFFF0E0C8))
                        .onGloballyPositioned { zones[name] = it.boundsInParent() },
                    contentAlignment = Alignment.Center,
                ) { Text(name) }
            }
        }
    }
}
