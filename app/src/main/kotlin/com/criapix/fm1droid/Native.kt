package com.criapix.fm1droid

import java.nio.ByteBuffer

/** JNI surface of libfm1droid.so (native/fm1droid/src/jni_api.rs). */
object Native {
  init { System.loadLibrary("fm1droid") }

  /** Power on with a save (empty: none); false when it is broken. */
  external fun boot(saved: ByteArray): Boolean
  /** The save as it is now, for the next [boot]. */
  external fun flashSnapshot(): ByteArray?
  /** Moves when the instrument saves something. */
  external fun flashRev(): Int
  /** Every setting as one file, the same on every device. */
  external fun backup(): ByteArray?
  /** Start afresh with a backup; false (and nothing changed) when it is not one. */
  external fun restore(data: ByteArray): Boolean
  external fun playing(): Boolean

  external fun audioStart(): Int
  external fun audioStop()
  external fun audioLost(): Boolean
  /** [rate, burst, buffer, performance mode (12 = low latency), underruns, output latency µs, least ring fill]; null with no stream. Call once a second: it also tunes the buffer. */
  external fun audioInfo(): IntArray?
  external fun load(): Float
  external fun starved(): Long
  external fun setLead(frames: Int)

  external fun key(id: Int, down: Boolean)
  external fun enc(i: Int, clicks: Int)
  external fun pot(v: Int)
  external fun potNow(): Int
  external fun releaseAll()
  external fun hit(x: Float, y: Float): Int
  external fun keyVel(id: Int, y: Float): Int
  /** Lay the panel out for a logical width (820 tall), with sliders or round knobs; returns the width used (1280..1900). */
  external fun setLayout(width: Int, knobs: Boolean): Int
  /** The drag that takes MASTER from 0 to full, logical panel pixels. */
  external fun potTravel(): Float
  /** Logical panel pixels: the free spot for the floating menu button x, y; the FM-1's screen's corner x, y (it is 480 x 480). */
  external fun menuPos(): FloatArray?
  /** True when the buffer was rewritten, false when nothing changed. */
  external fun draw(buf: ByteBuffer): Boolean
  /** The FM-1's screen, 480 x 480 RGBA; true when rewritten. */
  external fun drawLcd(buf: ByteBuffer): Boolean
  /** Encoder [i]'s choices: the chosen one's number, then the choices, a line each; "" when it is not a list now. */
  external fun options(i: Int): String
  /** Set encoder [i] to choice [option], if that still reads [text]. */
  external fun choose(i: Int, option: Int, text: String)
  /** What encoder [i] is called now. */
  external fun encName(i: Int): String
}

/** The panel's matrix numbers, and the encoder that holds the ragas on the concert page. */
object Panel {
  const val HOME = 8
  const val PLAY = 12
  const val KEY0 = 14
  const val KEYS = 27
  const val RAGA = 1
  /** MIDI note of the lowest key, F3 */
  const val NOTE0 = 53
}
