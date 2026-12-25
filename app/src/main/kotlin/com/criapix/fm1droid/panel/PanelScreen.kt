package com.criapix.fm1droid.panel

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.changedToDown
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.criapix.fm1droid.Native
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.nio.ByteBuffer
import kotlin.math.roundToInt

private const val LCD = 480

private class NativeControls(private val onPick: (Int) -> Unit) : PanelControls {
  override fun hit(x: Float, y: Float) = Native.hit(x, y)
  override fun keyVel(id: Int, y: Float) = Native.keyVel(id, y)
  override fun key(id: Int, down: Boolean, vel: Int) = Native.key(id, down)
  override fun enc(i: Int, clicks: Int) = Native.enc(i, clicks)
  override fun pot(v: Int) = Native.pot(v)
  override fun pick(i: Int) = onPick(i)
}

/**
 * The FM-1's panel, laid out for the screen it gets: its logical width follows the screen's shape
 * (see layout.rs), so a long 19.5:9 phone gets its controls spread edge to edge, a squarer tablet
 * keeps the classic arrangement with bands. [onAnchor] reports, in this view's pixels, a free spot
 * for a floating button. [knobs]: round knobs instead of sliders.
 * [onPick]: a control was tapped, to choose from its list.
 */
@Composable
fun PanelScreen(
  modifier: Modifier = Modifier,
  initialPot: Float = 900f,
  onAnchor: (Float, Float) -> Unit = { _, _ -> },
  haptics: HapticSink? = null,
  knobs: Boolean = false,
  onPick: (Int) -> Unit = {},
) {
  var logicalW by remember { mutableIntStateOf(1280) }
  // the screen moves all the time, the panel hardly ever: each has its own pictures
  val panel = remember(logicalW) { Pictures(logicalW, 820) }
  val lcd = remember { Pictures(LCD, LCD) }
  var corner by remember { mutableStateOf(Offset.Zero) }
  val pick by rememberUpdatedState(onPick)
  val touch = remember(haptics) {
    val c = NativeControls { pick(it) }
    PanelTouch(if (haptics != null) HapticControls(c, haptics) else c, initialPot)
  }
  var geometry by remember { mutableStateOf(PanelGeometry(1280f, 820f)) }
  var view by remember { mutableStateOf(IntSize.Zero) }

  LaunchedEffect(view, knobs, touch) {
    if (view == IntSize.Zero) return@LaunchedEffect
    val (vw, vh) = view.width.toFloat() to view.height.toFloat()
    val used = Native.setLayout(PanelGeometry.logicalWidthFor(vw, vh), knobs)
    logicalW = used
    touch.potTravel = Native.potTravel()
    touch.knobs = knobs
    val g = PanelGeometry(vw, vh, used.toFloat())
    geometry = g
    Native.menuPos()?.let { a -> onAnchor(g.left + a[0] * g.scale, g.top + a[1] * g.scale); corner = Offset(a[2], a[3]) }
  }

  LaunchedEffect(panel, touch) {
    while (true) {
      androidx.compose.runtime.withFrameNanos { }
      touch.tick(android.os.SystemClock.uptimeMillis())
      // drawn on another thread, so a finger never waits for a picture
      val (p, l) = withContext(Dispatchers.Default) { panel.next(Native::draw) to lcd.next(Native::drawLcd) }
      if (p) panel.show()
      if (l) lcd.show()
    }
  }
  DisposableEffect(touch) { onDispose { touch.releaseAll() } }

  Canvas(
    modifier
      .fillMaxSize()
      .background(Color(0xFF18191B)) // panel.rs ROOM
      .onSizeChanged { view = it }
      .pointerInput(touch) {
        awaitPointerEventScope {
          while (true) {
            val event = awaitPointerEvent()
            val g = geometry
            for (ch in event.changes) {
              val (x, y) = g.toPanel(ch.position.x, ch.position.y)
              val id = ch.id.value
              when {
                ch.changedToDown() -> touch.down(id, x, y, ch.uptimeMillis)
                ch.changedToUp() -> touch.up(id, ch.uptimeMillis)
                ch.pressed -> {
                  val d = ch.positionChange()
                  touch.move(id, x, y, d.x / g.scale, d.y / g.scale, ch.uptimeMillis)
                }
              }
              ch.consume()
            }
          }
        }
      },
  ) {
    val g = geometry
    panel.shown?.let {
      drawImage(
        it,
        dstOffset = IntOffset(g.left.roundToInt(), g.top.roundToInt()),
        dstSize = IntSize((logicalW * g.scale).roundToInt(), (820 * g.scale).roundToInt()),
        filterQuality = FilterQuality.Low,
      )
    }
    lcd.shown?.let {
      drawImage(
        it,
        dstOffset = IntOffset((g.left + corner.x * g.scale).roundToInt(), (g.top + corner.y * g.scale).roundToInt()),
        dstSize = IntSize((LCD * g.scale).roundToInt(), (LCD * g.scale).roundToInt()),
        filterQuality = FilterQuality.Low,
      )
    }
  }
}

/** Three pictures in turn: one is shown, one may still be on its way to the screen, one is drawn on. */
private class Pictures(w: Int, h: Int) {
  private val all = List(3) { Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888) }
  private val images = all.map { it.asImageBitmap() }
  private val buffer = ByteBuffer.allocateDirect(w * h * 4)
  private var at = 0
  var shown by mutableStateOf<ImageBitmap?>(null)
    private set

  /** Have [draw] fill the next picture; false when there is nothing new. */
  fun next(draw: (ByteBuffer) -> Boolean): Boolean {
    if (!draw(buffer)) return false
    buffer.rewind()
    all[(at + 1) % 3].copyPixelsFromBuffer(buffer)
    buffer.rewind()
    return true
  }

  fun show() { at = (at + 1) % 3; shown = images[at] }
}
