package dev.agentddp.sample

import android.os.Bundle
import android.widget.Switch as ViewSwitch
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/** Every kind of on and off `ddp toggle` reads: a toggleable row, a row holding a switch, a lone switch, a switch that
 * keeps its state, a checkbox neither on nor off, two radios and a View Switch. */
class TogglesActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { Toggles() } }
    }
}

@androidx.compose.runtime.Composable
private fun Toggles() {
    var wifi by remember { mutableStateOf(false) }
    var sync by remember { mutableStateOf(false) }
    var sound by remember { mutableStateOf(true) }
    var size by remember { mutableStateOf("small") }
    Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            Modifier.testTag("wifiRow").fillMaxWidth().toggleable(wifi, role = Role.Switch) { wifi = it }.padding(8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Wi-Fi")
            Switch(checked = wifi, onCheckedChange = null)
        }
        Row(Modifier.testTag("syncRow").fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("Sync")
            Switch(checked = sync, onCheckedChange = { sync = it }, modifier = Modifier.testTag("sync"))
        }
        Switch(checked = sound, onCheckedChange = { sound = it }, modifier = Modifier.testTag("sound"))
        // Its touch lands, and the app keeps it off.
        Switch(checked = false, onCheckedChange = {}, modifier = Modifier.testTag("locked"))
        TriStateCheckbox(ToggleableState.Indeterminate, onClick = {}, modifier = Modifier.testTag("all"))
        Row {
            RadioButton(size == "small", onClick = { size = "small" }, modifier = Modifier.testTag("small"))
            RadioButton(size == "large", onClick = { size = "large" }, modifier = Modifier.testTag("large"))
        }
        AndroidView(factory = { context -> ViewSwitch(context).apply { text = "Airplane" } })
    }
}
