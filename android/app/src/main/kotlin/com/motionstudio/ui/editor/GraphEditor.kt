package com.motionstudio.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.core.Curve
import com.motionstudio.core.EditorSession
import com.motionstudio.core.Field
import com.motionstudio.core.curvePresets
import com.motionstudio.core.curveSamples
import java.util.Locale
import kotlin.math.roundToInt

// Values shown above and below the 0..1 range, so curves can overshoot.
private const val LOWEST = -0.5f
private const val HIGHEST = 1.5f
private const val SAMPLES = 96

/** Same order as `curve_presets` in the engine. */
private val PresetNames = listOf(
    R.string.curve_linear,
    R.string.curve_step,
    R.string.curve_ease_in,
    R.string.curve_ease_out,
    R.string.curve_ease_in_out,
    R.string.curve_overshoot,
    R.string.curve_spring,
)

private fun seconds(ms: ULong): String = String.format(Locale.ROOT, "%.2f s", ms.toLong() / 1000.0)

/** The two control points, or `null` for curves that have none. */
private fun handles(curve: Curve): List<Pair<Float, Float>>? = when (curve) {
    is Curve.Bezier -> listOf(
        curve.x1.toFloat() to curve.y1.toFloat(),
        curve.x2.toFloat() to curve.y2.toFloat(),
    )
    // Dragging one of these turns the line into a bezier.
    is Curve.Linear -> listOf(1f / 3 to 1f / 3, 2f / 3 to 2f / 3)
    else -> null
}

/** Maps curve coordinates to the graph and back. */
private class Plot(private val width: Float, private val height: Float, private val inset: Float) {
    fun at(x: Float, y: Float) = Offset(
        inset + x * (width - 2 * inset),
        height - inset - (y - LOWEST) / (HIGHEST - LOWEST) * (height - 2 * inset),
    )

    fun x(position: Offset) = ((position.x - inset) / (width - 2 * inset)).coerceIn(0f, 1f)

    fun y(position: Offset) =
        (LOWEST + (height - inset - position.y) / (height - 2 * inset) * (HIGHEST - LOWEST))
            .coerceIn(LOWEST, HIGHEST)
}

/** Edits the easing of the keyframe segment at the playhead. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GraphEditor(
    editor: EditorViewModel,
    session: EditorSession,
    id: ULong,
    field: Field,
    title: String,
    onBack: () -> Unit,
) {
    val segment = remember(session, id, field, editor.timeMs, editor.revision) {
        session.segment(id, field, editor.timeMs.toULong())
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = onBack) {
            Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.action_back))
        }
        Text(title, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
        if (segment != null) {
            Text(
                "${seconds(segment.fromMs)} \u2192 ${seconds(segment.toMs)}",
                style = MaterialTheme.typography.labelMedium,
            )
        }
    }
    // Undo can remove the keyframes this screen was editing.
    if (segment == null) {
        Text(stringResource(R.string.graph_needs_keys))
        return
    }

    val curve = segment.curve
    val latest by rememberUpdatedState(segment)
    val length = (segment.toMs - segment.fromMs).toLong() / 1000.0
    val samples = remember(curve, length) { curveSamples(curve, length, SAMPLES.toUInt()) }
    val progress = (editor.timeMs - segment.fromMs.toLong()) / (length * 1000).toFloat()

    val line = MaterialTheme.colorScheme.primary
    val handleInk = MaterialTheme.colorScheme.tertiary
    val grid = MaterialTheme.colorScheme.outlineVariant
    val playhead = MaterialTheme.colorScheme.outline
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(220.dp)
            .pointerInput(id, field) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val plot = Plot(size.width.toFloat(), size.height.toFloat(), 16.dp.toPx())
                    val points = handles(latest.curve) ?: return@awaitEachGesture
                    val distances = points.map { (x, y) ->
                        (plot.at(x, y) - down.position).getDistance()
                    }
                    val grabbed = if (distances[0] <= distances[1]) 0 else 1
                    if (distances[grabbed] > 48.dp.toPx()) return@awaitEachGesture
                    // Consumed so that the inspector does not scroll instead.
                    down.consume()
                    val from = latest.fromMs
                    while (true) {
                        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                        if (change == null || !change.pressed) break
                        change.consume()
                        val current = handles(latest.curve) ?: break
                        val next = current.toMutableList()
                        next[grabbed] = plot.x(change.position) to plot.y(change.position)
                        val (first, second) = next
                        val bezier = Curve.Bezier(
                            first.first.toDouble(),
                            first.second.toDouble(),
                            second.first.toDouble(),
                            second.second.toDouble(),
                        )
                        editor.live(id) { it.setCurve(id, field, from, bezier) }
                    }
                    editor.endGesture()
                }
            },
    ) {
        val plot = Plot(size.width, size.height, 16.dp.toPx())
        listOf(0f, 1f).forEach { level ->
            drawLine(grid, plot.at(0f, level), plot.at(1f, level), 1.dp.toPx())
            drawLine(grid, plot.at(level, LOWEST), plot.at(level, HIGHEST), 1.dp.toPx())
        }
        if (progress in 0f..1f) {
            drawLine(playhead, plot.at(progress, LOWEST), plot.at(progress, HIGHEST), 1.dp.toPx())
        }
        val path = Path()
        samples.forEachIndexed { index, value ->
            // A very loose spring can leave the graph.
            val point = plot.at(
                index / SAMPLES.toFloat(),
                value.toFloat().coerceIn(LOWEST, HIGHEST),
            )
            if (index == 0) path.moveTo(point.x, point.y) else path.lineTo(point.x, point.y)
        }
        drawPath(path, line, style = Stroke(width = 3.dp.toPx()))
        handles(curve)?.forEachIndexed { index, (x, y) ->
            val anchor = plot.at(index.toFloat(), index.toFloat())
            drawLine(handleInk, anchor, plot.at(x, y), 2.dp.toPx())
            drawCircle(handleInk, radius = 9.dp.toPx(), center = plot.at(x, y))
        }
    }

    fun applyCurve(next: Curve) {
        editor.edit { it.setCurve(id, field, segment.fromMs, next); null }
    }

    val presets = remember { curvePresets() }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        presets.zip(PresetNames).forEach { (preset, name) ->
            FilterChip(
                // Any spring counts as the spring preset.
                selected = curve == preset || (curve is Curve.Spring && preset is Curve.Spring),
                onClick = { applyCurve(preset) },
                label = { Text(stringResource(name)) },
            )
        }
    }

    if (curve is Curve.Spring) {
        fun spring(stiffness: Double, damping: Double) {
            editor.live(id) {
                it.setCurve(id, field, segment.fromMs, Curve.Spring(stiffness, damping))
            }
        }
        LabeledSlider(
            stringResource(R.string.spring_stiffness),
            curve.stiffness,
            10f..1000f,
            "${curve.stiffness.roundToInt()}",
            editor,
        ) { spring(it, curve.damping) }
        LabeledSlider(
            stringResource(R.string.spring_damping),
            curve.damping,
            1f..100f,
            "${curve.damping.roundToInt()}",
            editor,
        ) { spring(curve.stiffness, it) }
    }

    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilledTonalButton(onClick = { editor.copiedCurve = curve }) {
            Text(stringResource(R.string.action_copy_curve))
        }
        FilledTonalButton(
            onClick = { editor.copiedCurve?.let(::applyCurve) },
            enabled = editor.copiedCurve != null,
        ) {
            Text(stringResource(R.string.action_paste_curve))
        }
    }
}
