package com.criapix.fm1droid

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import com.criapix.fm1droid.midi.MidiInput
import com.criapix.fm1droid.midi.MidiMap
import com.criapix.fm1droid.midi.MidiRouter
import com.criapix.fm1droid.midi.PanelSink
import com.criapix.fm1droid.midi.midiKey
import com.criapix.fm1droid.panel.Haptics
import com.criapix.fm1droid.panel.PanelScreen
import com.criapix.fm1droid.ui.Choices
import com.criapix.fm1droid.ui.HelpSheet
import com.criapix.fm1droid.ui.MenuSheet
import com.criapix.fm1droid.ui.MidiMapSheet
import com.criapix.fm1droid.ui.Page
import com.criapix.fm1droid.ui.PickSheet
import com.criapix.fm1droid.ui.PrivacySheet
import com.criapix.fm1droid.ui.SettingsSheet
import kotlinx.coroutines.launch

object BuildInfo { const val VERSION = "2.0.0" }

class MainActivity : ComponentActivity() {
  private val player: Instrument by viewModels()
  private lateinit var midi: MidiInput
  private lateinit var router: MidiRouter
  private lateinit var haptics: Haptics

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    WindowCompat.setDecorFitsSystemWindows(window, false)
    if (Build.VERSION.SDK_INT >= 28) {
      window.attributes.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
    }
    val main = Handler(Looper.getMainLooper())
    router = MidiRouter(
      sink = object : PanelSink {
        override fun key(id: Int, down: Boolean, vel: Int) = Native.key(id, down)
        override fun enc(i: Int, clicks: Int) = Native.enc(i, clicks)
        override fun pot(v: Int) = Native.pot(v)
      },
      forward = { data, off, len -> midiKey(data, off, len)?.let { (id, down) -> Native.key(id, down) } },
      later = { ms, block -> main.postDelayed({ block() }, ms) },
      map = MidiMap.decode(player.prefs.midiMap),
      onChange = { player.prefs.midiMap = it.encode() },
    )
    router.unitsPerClick = player.prefs.midiUnits
    midi = MidiInput(this, router::feed)
    haptics = Haptics(this, player.prefs)
    lifecycle.addObserver(object : DefaultLifecycleObserver {
      override fun onStart(owner: LifecycleOwner) { player.onStart(); midi.start() }
      override fun onStop(owner: LifecycleOwner) { midi.stop(); router.releaseAll(); player.onStop() }
    })
    setContent { Root(player, midi, router, haptics) { on -> keepOn(on) } }
  }

  private fun keepOn(on: Boolean) {
    if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
  }

  override fun onUserInteraction() {
    super.onUserInteraction()
    player.touched()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) WindowInsetsControllerCompat(window, window.decorView).apply {
      hide(WindowInsetsCompat.Type.systemBars())
      systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }
  }
}

@Composable
private fun Root(player: Instrument, midi: MidiInput, router: MidiRouter, haptics: Haptics, keepOn: (Boolean) -> Unit) {
  MaterialTheme(colorScheme = androidx.compose.material3.darkColorScheme()) {
    val state by player.state.collectAsState()
    val devices by midi.count.collectAsState()
    val scope = rememberCoroutineScope()
    var menu by remember { mutableStateOf(false) }
    var page by remember { mutableStateOf<Page?>(null) }
    var picking by remember { mutableStateOf<Pair<Int, Choices>?>(null) }
    var knobs by remember { mutableStateOf(player.prefs.knobs) }
    var awake by remember { mutableStateOf(player.prefs.awake) }
    LaunchedEffect(awake, state.asleep) { keepOn(awake && !state.asleep) }

    var anchor by remember { mutableStateOf(Offset.Zero) }
    val half = with(LocalDensity.current) { 24.dp.toPx() }
    Box(Modifier.fillMaxSize().background(Color(0xFF18191B))) {
      // the panel keeps clear of the camera cut-out; the leftover strip is the panel's own backdrop
      Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
        PanelScreen(
          initialPot = player.prefs.pot.toFloat(), haptics = haptics, knobs = knobs,
          onPick = { i -> Choices.parse(Native.options(i))?.let { picking = i to it } },
          onAnchor = { x, y -> anchor = Offset(x, y) },
        )
        // the menu button: in a free spot of the layout, never over a control
        Box(
          Modifier.offset { IntOffset((anchor.x - half).toInt(), (anchor.y - half).toInt()) }
            .size(48.dp).clip(CircleShape).background(Color(0x66000000))
            .clickable(onClickLabel = "Menu", role = Role.Button) { menu = true }.semantics { contentDescription = "Menu" },
          contentAlignment = Alignment.Center,
        ) { Text("⋮", color = Color.White) }
      }
      state.notice?.let {
        Text(
          it, color = Color(0xFFFFE082),
          modifier = Modifier.align(Alignment.BottomCenter).padding(12.dp).clip(CircleShape)
            .background(Color(0xE6000000)).clickable { player.notice(null) }.padding(horizontal = 16.dp, vertical = 8.dp),
        )
      }
    }
    val pickRaga: () -> Unit = { scope.launch { player.ragas()?.let { picking = Panel.RAGA to it } } }
    if (menu) MenuSheet(
      player, devices, knobs,
      onKnobs = { knobs = it; player.prefs.knobs = it },
      onOpen = { menu = false; if (it == Page.RAGAS) pickRaga() else page = it },
      onDismiss = { menu = false },
    )
    picking?.let { (i, c) ->
      val ragas = c.names.size > 100 && Native.encName(i) == "RAGA"
      PickSheet(
        Native.encName(i), c, { Native.choose(i, it, c.names[it]) }, { picking = null },
        favourites = if (ragas) state.favourites else emptySet(), onStar = if (ragas) player::star else null,
      )
    }
    when (page) {
      Page.MIDI -> MidiMapSheet(router, player.prefs, devices) { page = null }
      Page.SETTINGS -> SettingsSheet(player, onAwake = { awake = it; player.prefs.awake = it }) { page = null }
      Page.HELP -> HelpSheet { page = null }
      Page.PRIVACY -> PrivacySheet { page = null }
      else -> {}
    }
  }
}
