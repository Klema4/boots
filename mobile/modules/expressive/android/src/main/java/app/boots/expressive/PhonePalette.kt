package app.boots.expressive

import android.content.Context
import android.os.Build
import androidx.core.graphics.ColorUtils
import kotlin.math.abs

/**
 * From Android 14, Compose reads finished colors such as system_primary_light. One UI does not
 * always update them when someone picks a palette, so apps stay blue. The tones they are made
 * from, such as system_accent1_600, do change, so on Samsung phones the colors come from those.
 */
internal val needsPalette = Build.VERSION.SDK_INT >= 34 && Build.MANUFACTURER.equals("samsung", ignoreCase = true)

// Tone 100 is white and 0 is black. The number in the name of a resource counts from the other end.
private val TONES = listOf(100, 99, 95, 90, 80, 70, 60, 50, 40, 30, 20, 10, 0)

/** The roles of Material 3 by their names in @expo/ui, as #rrggbb. */
internal fun phonePalette(context: Context, dark: Boolean): Map<String, String>? {
  fun color(ramp: String, tone: Int): Int? {
    val near = TONES.minBy { abs(it - tone) }
    val id = context.resources.getIdentifier("system_${ramp}_${(100 - near) * 10}", "color", "android")
    if (id == 0) return null
    val found = context.getColor(id)
    if (near == tone) return found
    // Surfaces lie between the tones of the system. Their lightness is moved to the right place.
    val lab = DoubleArray(3)
    ColorUtils.colorToLAB(found, lab)
    return ColorUtils.LABToColor(tone.toDouble(), lab[1], lab[2])
  }
  val roles = buildMap {
    for ((name, ramp) in listOf("primary" to "accent1", "secondary" to "accent2", "tertiary" to "accent3")) {
      val title = name.replaceFirstChar(Char::uppercase)
      put(name, color(ramp, if (dark) 80 else 40))
      put("on$title", color(ramp, if (dark) 20 else 100))
      put("${name}Container", color(ramp, if (dark) 30 else 90))
      put("on${title}Container", color(ramp, if (dark) 90 else 30))
    }
    put("inversePrimary", color("accent1", if (dark) 40 else 80))
    for ((name, tones) in SURFACES) put(name, color("neutral1", if (dark) tones.second else tones.first))
    put("surfaceVariant", color("neutral2", if (dark) 30 else 90))
    put("onSurfaceVariant", color("neutral2", if (dark) 80 else 30))
    put("outline", color("neutral2", if (dark) 60 else 50))
    put("outlineVariant", color("neutral2", if (dark) 30 else 80))
  }
  return roles.mapValues { (_, color) -> "#%06x".format((color ?: return null) and 0xffffff) }
}

/** Tones in the light and in the dark. */
private val SURFACES = mapOf(
  "background" to (98 to 6),
  "onBackground" to (10 to 90),
  "surface" to (98 to 6),
  "onSurface" to (10 to 90),
  "surfaceBright" to (98 to 24),
  "surfaceDim" to (87 to 6),
  "surfaceContainerLowest" to (100 to 4),
  "surfaceContainerLow" to (96 to 10),
  "surfaceContainer" to (94 to 12),
  "surfaceContainerHigh" to (92 to 17),
  "surfaceContainerHighest" to (90 to 22),
  "inverseSurface" to (20 to 90),
  "inverseOnSurface" to (95 to 20),
)
