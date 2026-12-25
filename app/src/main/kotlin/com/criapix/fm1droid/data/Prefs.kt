package com.criapix.fm1droid.data

import android.content.Context

class Prefs(context: Context) {
  private val p = context.getSharedPreferences("fm1droid", Context.MODE_PRIVATE)

  /** frames of audio the engine keeps ahead; 0 = automatic (LeadPolicy) */
  var lead: Int
    get() = p.getInt("lead", 0)
    set(v) = p.edit().putInt("lead", v).apply()

  /** vibration feedback on keys, buttons and encoder steps */
  var haptics: Boolean
    get() = p.getBoolean("haptics", true)
    set(v) = p.edit().putBoolean("haptics", v).apply()

  /** 0 = light, 1 = normal, 2 = strong */
  var hapticLevel: Int
    get() = p.getInt("hapticLevel", 1)
    set(v) = p.edit().putInt("hapticLevel", v).apply()

  /** round knobs on the panel instead of sliders */
  var knobs: Boolean
    get() = p.getBoolean("knobs", false)
    set(v) = p.edit().putBoolean("knobs", v).apply()

  var pot: Int
    get() = p.getInt("pot", 900)
    set(v) = p.edit().putInt("pot", v).apply()

  /** MIDI controller bindings, in MidiMap's text form */
  var midiMap: String
    get() = p.getString("midiMap", "") ?: ""
    set(v) = p.edit().putString("midiMap", v).apply()

  /** CC units of knob travel per encoder click */
  var midiUnits: Int
    get() = p.getInt("midiUnits", 2)
    set(v) = p.edit().putInt("midiUnits", v).apply()

  /** the screen stays on while the app is in front */
  var awake: Boolean
    get() = p.getBoolean("awake", true)
    set(v) = p.edit().putBoolean("awake", v).apply()

  /** the names of the ragas with a star */
  var favourites: Set<String>
    get() = p.getStringSet("favourites", null)?.toSet() ?: emptySet()
    set(v) = p.edit().putStringSet("favourites", v).apply()
}
