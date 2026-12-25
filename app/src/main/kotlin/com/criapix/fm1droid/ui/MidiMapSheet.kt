package com.criapix.fm1droid.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.criapix.fm1droid.data.Prefs
import com.criapix.fm1droid.midi.MidiRouter
import com.criapix.fm1droid.midi.Source
import com.criapix.fm1droid.midi.TARGETS
import com.criapix.fm1droid.midi.Target
import com.criapix.fm1droid.midi.describe

/** Bind the controls of an external MIDI keyboard to the FM-1's buttons, encoders and MASTER. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun MidiMapSheet(router: MidiRouter, prefs: Prefs, devices: Int, onDismiss: () -> Unit) {
  val learning by router.learning.collectAsState()
  val revision by router.revision.collectAsState()
  val last by router.lastMessage.collectAsState()
  var units by remember { mutableIntStateOf(router.unitsPerClick) }
  DisposableEffect(Unit) { onDispose { router.cancelLearn() } }

  ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
      Text("MIDI controls", style = MaterialTheme.typography.titleLarge)
      Text(
        if (devices == 0) "No MIDI device connected. Plug the keyboard into the USB port."
        else "MIDI devices connected: $devices",
        style = MaterialTheme.typography.bodySmall,
      )
      Text("Last message received: ${last.ifEmpty { "—" }}", style = MaterialTheme.typography.bodySmall)
      Text(
        "Tap Learn, then move a button, knob or slider on the keyboard. Buttons also accept a key. " +
          "Its keys from F3 to G5 play the FM-1's.",
        style = MaterialTheme.typography.bodySmall,
      )

      Text("Knob travel", style = MaterialTheme.typography.titleMedium)
      Text("How many encoder steps fit in the full travel of the keyboard's knob or slider.", style = MaterialTheme.typography.bodySmall)
      FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("127 steps" to 1, "63 steps" to 2, "31 steps" to 4).forEach { (label, u) ->
          FilterChip(selected = units == u, onClick = { units = u; router.unitsPerClick = u; prefs.midiUnits = u }, label = { Text(label) })
        }
      }
      HorizontalDivider()

      TARGETS.forEach { (label, target) ->
        val bound = remember(revision, target) { router.bindings(target) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
          Column(Modifier.weight(1f)) {
            Text(label)
            Text(
              when {
                learning == target -> "Move the control on the keyboard…"
                bound.isEmpty() -> "—"
                else -> bound.joinToString { describe(it.first) }
              },
              style = MaterialTheme.typography.bodySmall,
            )
          }
          val cc = bound.firstOrNull { it.first is Source.Cc }
          if (target is Target.Button && cc != null) {
            // off = tap (toggle buttons), on = the button stays down while the control is "on"
            FilterChip(selected = !cc.second.tap, onClick = { router.setTap(target, !cc.second.tap) }, label = { Text("Hold") })
          }
          if (bound.isNotEmpty()) TextButton(onClick = { router.clear(target) }) { Text("Clear") }
          if (learning == target) OutlinedButton(onClick = { router.cancelLearn() }) { Text("Cancel") }
          else Button(onClick = { router.learn(target) }) { Text("Learn") }
        }
      }

      HorizontalDivider()
      OutlinedButton(onClick = { router.clearAll() }) { Text("Clear all") }
      Text("")
    }
  }
}
