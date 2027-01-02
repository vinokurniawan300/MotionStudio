package com.motionstudio.ui.editor

import android.graphics.Color as AndroidColor
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.canvas.ProjectCanvas
import com.motionstudio.core.Blend
import com.motionstudio.core.EditorSession
import com.motionstudio.core.EffectChoice
import com.motionstudio.core.Field
import com.motionstudio.core.LayerDetail
import com.motionstudio.ui.common.ChoiceRow
import java.util.Locale
import kotlin.math.roundToInt

private enum class Tab(@param:StringRes val label: Int) {
    Transform(R.string.tab_transform),
    Blend(R.string.tab_blend),
    Color(R.string.tab_color),
    Effects(R.string.tab_effects),
}

// Project colors offered as presets, not UI theme colors.
private val Presets = listOf(
    0xFFFFFFFF, 0xFF000000, 0xFF48D6E8, 0xFFE050BE, 0xFF966EF0, 0xFFFFC46E, 0xFFE5484D, 0xFF46A758,
).map { it.toInt() }

/** `GAUSSIAN_BLUR` becomes `Gaussian blur`. */
private fun readable(name: String): String =
    name.replace('_', ' ').lowercase(Locale.ROOT).replaceFirstChar { it.titlecase(Locale.ROOT) }

private fun decimal(value: Double): String = String.format(Locale.ROOT, "%.2f", value)

private fun percent(value: Double): String = "${(value * 100).roundToInt()}%"

@StringRes
private fun fieldTitle(field: Field): Int = when (field) {
    Field.POSITION -> R.string.field_position
    Field.ANCHOR -> R.string.field_anchor
    Field.SCALE -> R.string.field_scale
    Field.ROTATION -> R.string.field_rotation
    Field.SKEW -> R.string.field_skew
    Field.OPACITY -> R.string.field_opacity
}

@Composable
internal fun Inspector(
    editor: EditorViewModel,
    session: EditorSession,
    detail: LayerDetail,
    projectWidth: Int,
    projectHeight: Int,
    modifier: Modifier = Modifier,
) {
    // The field whose easing is open in the graph editor.
    var graph by rememberSaveable { mutableStateOf<Field?>(null) }
    var tab by rememberSaveable { mutableStateOf(Tab.Transform) }
    Column(modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ChoiceRow(
                options = Tab.entries.map { it to stringResource(it.label) },
                selected = tab,
                onSelect = {
                    tab = it
                    graph = null
                },
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = { editor.inspecting = false }) {
                Icon(Icons.Rounded.Close, stringResource(R.string.action_close))
            }
        }
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            val open = graph
            if (open != null) {
                GraphEditor(
                    editor = editor,
                    session = session,
                    id = detail.id,
                    field = open,
                    title = stringResource(fieldTitle(open)),
                    onBack = { graph = null },
                )
            } else {
                when (tab) {
                    Tab.Transform -> TransformTab(
                        editor = editor,
                        session = session,
                        detail = detail,
                        projectWidth = projectWidth,
                        projectHeight = projectHeight,
                        onGraph = { graph = it },
                    )
                    Tab.Blend -> BlendTab(editor, detail)
                    Tab.Color -> ColorTab(editor, detail)
                    Tab.Effects -> EffectsTab(editor, detail)
                }
            }
        }
    }
}

@Composable
internal fun LabeledSlider(
    label: String,
    value: Double,
    range: ClosedFloatingPointRange<Float>,
    shown: String,
    editor: EditorViewModel,
    onChange: (Double) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = MaterialTheme.typography.labelMedium, modifier = Modifier.width(72.dp))
        Slider(
            value = value.toFloat().coerceIn(range.start, range.endInclusive),
            onValueChange = { onChange(it.toDouble()) },
            onValueChangeFinished = { editor.endGesture() },
            valueRange = range,
            modifier = Modifier.weight(1f),
        )
        Text(shown, style = MaterialTheme.typography.labelMedium, modifier = Modifier.width(52.dp))
    }
}

@Composable
private fun TransformTab(
    editor: EditorViewModel,
    session: EditorSession,
    detail: LayerDetail,
    projectWidth: Int,
    projectHeight: Int,
    onGraph: (Field) -> Unit,
) {
    val id = detail.id
    fun row(field: Field) = detail.fields.first { it.field == field }
    fun set(field: Field, x: Double, y: Double) {
        editor.live(id) { it.setTransform(id, field, x, y, editor.timeMs.toULong()) }
    }

    @Composable
    fun Header(field: Field) {
        val current = row(field)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                stringResource(fieldTitle(field)),
                style = MaterialTheme.typography.titleSmall,
                modifier = Modifier.weight(1f),
            )
            if (current.animated &&
                session.segment(id, field, editor.timeMs.toULong()) != null
            ) {
                TextButton(onClick = { onGraph(field) }) {
                    Text(stringResource(R.string.action_graph))
                }
            }
            // Filled when there is a keyframe at the playhead.
            TextButton(onClick = { editor.edit { it.toggleKey(id, field, editor.timeMs.toULong()); null } }) {
                Text(
                    (if (current.keyedHere) "\u25C6 " else "\u25C7 ") +
                        stringResource(
                            if (current.animated) R.string.keyframe_animated else R.string.keyframe_add,
                        ),
                )
            }
        }
    }

    val width = projectWidth.toFloat()
    val height = projectHeight.toFloat()

    val position = row(Field.POSITION)
    Header(Field.POSITION)
    LabeledSlider("X", position.x, -width..2 * width, "${position.x.roundToInt()}", editor) {
        set(Field.POSITION, it, position.y)
    }
    LabeledSlider("Y", position.y, -height..2 * height, "${position.y.roundToInt()}", editor) {
        set(Field.POSITION, position.x, it)
    }

    val scale = row(Field.SCALE)
    Header(Field.SCALE)
    LabeledSlider(stringResource(R.string.field_scale), scale.x, 0.05f..5f, percent(scale.x), editor) {
        // Keep the proportions.
        set(Field.SCALE, it, scale.y * it / scale.x)
    }

    val rotation = row(Field.ROTATION)
    Header(Field.ROTATION)
    LabeledSlider("\u00B0", rotation.x, -360f..360f, "${rotation.x.roundToInt()}\u00B0", editor) {
        set(Field.ROTATION, it, 0.0)
    }

    val opacity = row(Field.OPACITY)
    Header(Field.OPACITY)
    LabeledSlider("\u03B1", opacity.x, 0f..1f, percent(opacity.x), editor) {
        set(Field.OPACITY, it, 0.0)
    }

    val skew = row(Field.SKEW)
    Header(Field.SKEW)
    LabeledSlider("X", skew.x, -60f..60f, "${skew.x.roundToInt()}\u00B0", editor) {
        set(Field.SKEW, it, skew.y)
    }
    LabeledSlider("Y", skew.y, -60f..60f, "${skew.y.roundToInt()}\u00B0", editor) {
        set(Field.SKEW, skew.x, it)
    }

    val anchor = row(Field.ANCHOR)
    val reach = maxOf(width, height) / 2
    Header(Field.ANCHOR)
    LabeledSlider("X", anchor.x, -reach..reach, "${anchor.x.roundToInt()}", editor) {
        set(Field.ANCHOR, it, anchor.y)
    }
    LabeledSlider("Y", anchor.y, -reach..reach, "${anchor.y.roundToInt()}", editor) {
        set(Field.ANCHOR, anchor.x, it)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BlendTab(editor: EditorViewModel, detail: LayerDetail) {
    val id = detail.id
    val opacity = detail.fields.first { it.field == Field.OPACITY }
    LabeledSlider(
        stringResource(R.string.field_opacity),
        opacity.x,
        0f..1f,
        percent(opacity.x),
        editor,
    ) { value ->
        editor.live(id) { it.setTransform(id, Field.OPACITY, value, 0.0, editor.timeMs.toULong()) }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Blend.entries.forEach { mode ->
            FilterChip(
                selected = detail.blend == mode,
                onClick = { editor.edit { it.setBlend(id, mode); null } },
                label = { Text(readable(mode.name)) },
            )
        }
    }
}

private fun hsvOf(argb: Int) = FloatArray(3).also { AndroidColor.colorToHSV(argb, it) }

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColorTab(editor: EditorViewModel, detail: LayerDetail) {
    val id = detail.id
    val argb = detail.fillArgb?.toInt()
    if (argb == null) {
        Text(stringResource(R.string.no_color))
        return
    }
    val alpha = argb ushr 24
    // Hue and saturation cannot be read back from black or gray, so remember them.
    var chosen by remember(id) { mutableStateOf(hsvOf(argb)) }
    val hsv = if (AndroidColor.HSVToColor(alpha, chosen) == argb) chosen else hsvOf(argb)

    fun set(hue: Float = hsv[0], saturation: Float = hsv[1], value: Float = hsv[2], a: Int = alpha) {
        val next = floatArrayOf(hue, saturation, value)
        chosen = next
        val color = AndroidColor.HSVToColor(a, next).toUInt()
        editor.live(id) { it.setFill(id, color, editor.timeMs.toULong()) }
    }

    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        modifier = Modifier.padding(vertical = 8.dp),
    ) {
        Presets.forEach { preset ->
            ProjectCanvas(
                backgroundArgb = preset,
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .clickable { editor.edit { it.setFill(id, preset.toUInt(), editor.timeMs.toULong()); null } },
            )
        }
    }
    ProjectCanvas(backgroundArgb = argb, modifier = Modifier.fillMaxWidth().size(32.dp))
    LabeledSlider(stringResource(R.string.color_hue), hsv[0].toDouble(), 0f..360f, "${hsv[0].roundToInt()}\u00B0", editor) {
        set(hue = it.toFloat())
    }
    LabeledSlider(stringResource(R.string.color_saturation), hsv[1].toDouble(), 0f..1f, percent(hsv[1].toDouble()), editor) {
        set(saturation = it.toFloat())
    }
    LabeledSlider(stringResource(R.string.color_value), hsv[2].toDouble(), 0f..1f, percent(hsv[2].toDouble()), editor) {
        set(value = it.toFloat())
    }
    LabeledSlider(stringResource(R.string.color_alpha), alpha / 255.0, 0f..1f, percent(alpha / 255.0), editor) {
        set(a = (it * 255).roundToInt())
    }
}

@Composable
private fun EffectsTab(editor: EditorViewModel, detail: LayerDetail) {
    val id = detail.id
    var adding by remember { mutableStateOf(false) }

    detail.effects.forEachIndexed { index, effect ->
        val position = index.toUInt()
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(effect.name, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
            Switch(
                checked = effect.enabled,
                onCheckedChange = { editor.edit { it.toggleEffect(id, position); null } },
            )
            IconButton(onClick = { editor.edit { it.removeEffect(id, position); null } }) {
                Icon(Icons.Rounded.Delete, stringResource(R.string.action_delete))
            }
        }
        effect.params.forEach { param ->
            fun set(value: Double) {
                editor.live(id) {
                    it.setEffectParam(id, position, param.name, value, editor.timeMs.toULong())
                }
            }
            if (param.name == "mirror") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(readable(param.name), modifier = Modifier.weight(1f))
                    Switch(
                        checked = param.value >= 0.5,
                        onCheckedChange = {
                            set(if (it) 1.0 else 0.0)
                            editor.endGesture()
                        },
                    )
                }
            } else {
                LabeledSlider(
                    readable(param.name),
                    param.value,
                    param.min.toFloat()..param.max.toFloat(),
                    decimal(param.value),
                    editor,
                    ::set,
                )
            }
        }
    }

    FilledTonalButton(onClick = { adding = true }) {
        Icon(Icons.Rounded.Add, contentDescription = null)
        Text(stringResource(R.string.action_add_effect))
    }
    DropdownMenu(expanded = adding, onDismissRequest = { adding = false }) {
        EffectChoice.entries.forEach { choice ->
            DropdownMenuItem(
                text = { Text(readable(choice.name)) },
                onClick = {
                    adding = false
                    editor.edit { it.addEffect(id, choice); null }
                },
            )
        }
    }
}
