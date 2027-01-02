package com.motionstudio.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.LockOpen
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material.icons.rounded.ZoomIn
import androidx.compose.material.icons.rounded.ZoomOut
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.core.LayerRow
import kotlin.math.abs
import kotlin.math.max

private val HeaderWidth = 96.dp
private val RowHeight = 48.dp
private val RulerHeight = 48.dp
private val HandleReach = 24.dp
private val SnapReach = 8.dp
private const val MIN_DP_PER_SECOND = 20f
private const val MAX_DP_PER_SECOND = 400f
private const val ZOOM_STEP = 1.5f

private enum class DragMode { Scrub, Move, TrimStart, TrimEnd }

private fun Density.pxPerMs(editor: EditorViewModel): Float =
    editor.dpPerSecond.dp.toPx() / 1000f

/** Dragging the timeline moves it under the fixed playhead. */
private suspend fun PointerInputScope.scrub(editor: EditorViewModel, durationMs: Long) {
    var time = 0.0
    detectHorizontalDragGestures(
        onDragStart = {
            editor.playing = false
            time = editor.timeMs.toDouble()
        },
    ) { change, amount ->
        change.consume()
        time = (time - amount / pxPerMs(editor)).coerceIn(0.0, durationMs - 1.0)
        editor.timeMs = time.toLong()
    }
}

private fun zoom(editor: EditorViewModel, factor: Float) {
    editor.dpPerSecond = (editor.dpPerSecond * factor)
        .coerceIn(MIN_DP_PER_SECOND, MAX_DP_PER_SECOND)
}

/** Two fingers zoom; seen before the rows so they do not drag meanwhile. */
private suspend fun PointerInputScope.pinchZoom(editor: EditorViewModel) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        do {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.changes.count { it.pressed } > 1) {
                zoom(editor, event.calculateZoom())
                event.changes.forEach { it.consume() }
            }
        } while (event.changes.any { it.pressed })
    }
}

/** Multi-track timeline with the playhead fixed at the center. */
@Composable
internal fun Timeline(
    editor: EditorViewModel,
    layers: List<LayerRow>,
    durationMs: Long,
    modifier: Modifier = Modifier,
) {
    val playhead = MaterialTheme.colorScheme.tertiary
    Box(
        modifier
            .fillMaxWidth()
            .pointerInput(editor) { pinchZoom(editor) }
            .pointerInput(editor, durationMs) { scrub(editor, durationMs) },
    ) {
        Column {
            Row {
                Row(Modifier.width(HeaderWidth)) {
                    IconButton(onClick = { zoom(editor, 1 / ZOOM_STEP) }) {
                        Icon(Icons.Rounded.ZoomOut, stringResource(R.string.action_zoom_out))
                    }
                    IconButton(onClick = { zoom(editor, ZOOM_STEP) }) {
                        Icon(Icons.Rounded.ZoomIn, stringResource(R.string.action_zoom_in))
                    }
                }
                Ruler(editor, durationMs, Modifier.weight(1f))
            }
            LazyColumn(
                // Room for the add button, which floats over the tracks.
                contentPadding = PaddingValues(bottom = 96.dp),
            ) {
                if (layers.isEmpty()) {
                    item {
                        Text(
                            stringResource(R.string.no_layers),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
                items(layers, key = { it.id.toLong() }) { layer ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TrackHeader(editor, layer)
                        Track(editor, layer, durationMs, Modifier.weight(1f))
                    }
                }
            }
        }
        Row(Modifier.matchParentSize()) {
            Spacer(Modifier.width(HeaderWidth))
            Canvas(Modifier.weight(1f).fillMaxHeight()) {
                drawLine(
                    playhead,
                    Offset(size.width / 2, 0f),
                    Offset(size.width / 2, size.height),
                    strokeWidth = 2.dp.toPx(),
                )
            }
        }
    }
}

@Composable
private fun Ruler(editor: EditorViewModel, durationMs: Long, modifier: Modifier = Modifier) {
    val measurer = rememberTextMeasurer()
    val color = MaterialTheme.colorScheme.onSurfaceVariant
    val style = MaterialTheme.typography.labelSmall
    Canvas(
        modifier
            .height(RulerHeight)
            .clipToBounds()
            .pointerInput(editor, durationMs) { scrub(editor, durationMs) },
    ) {
        val scale = pxPerMs(editor)
        // Seconds between labels, so that they never crowd each other.
        val every = listOf(1, 2, 5, 10).firstOrNull { it * 1000 * scale >= 48.dp.toPx() } ?: 30
        for (second in 0..(durationMs / 1000).toInt() step every) {
            val x = size.width / 2 + (second * 1000L - editor.timeMs) * scale
            if (x < -48.dp.toPx() || x > size.width) continue
            drawLine(color, Offset(x, size.height - 6.dp.toPx()), Offset(x, size.height))
            val label = measurer.measure("${second}s", style)
            drawText(label, color = color, topLeft = Offset(x + 2.dp.toPx(), 0f))
        }
    }
}

@Composable
private fun TrackHeader(editor: EditorViewModel, layer: LayerRow) {
    Row(Modifier.width(HeaderWidth)) {
        IconButton(onClick = { editor.edit { it.toggleLayerVisible(layer.id); null } }) {
            Icon(
                if (layer.visible) Icons.Rounded.Visibility else Icons.Rounded.VisibilityOff,
                stringResource(R.string.action_toggle_visibility),
            )
        }
        IconButton(onClick = { editor.edit { it.toggleLayerLocked(layer.id); null } }) {
            Icon(
                if (layer.locked) Icons.Rounded.Lock else Icons.Rounded.LockOpen,
                stringResource(R.string.action_toggle_lock),
            )
        }
    }
}

/**
 * One layer's clip. Tap selects it. On the selected clip, drag the ends to trim
 * or the middle to move; any other drag scrubs.
 */
@Composable
private fun Track(
    editor: EditorViewModel,
    layer: LayerRow,
    durationMs: Long,
    modifier: Modifier = Modifier,
) {
    val current by rememberUpdatedState(layer)
    // The range shown while a drag is in progress.
    var preview by remember { mutableStateOf<Pair<Long, Long>?>(null) }
    val selected = editor.selected == layer.id

    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelMedium
    val clip = if (selected) {
        MaterialTheme.colorScheme.primary
    } else {
        MaterialTheme.colorScheme.secondaryContainer
    }
    val ink = if (selected) {
        MaterialTheme.colorScheme.onPrimary
    } else {
        MaterialTheme.colorScheme.onSecondaryContainer
    }

    Canvas(
        modifier
            .height(RowHeight)
            .clipToBounds()
            .pointerInput(layer.id, durationMs) {
                detectTapGestures { tap ->
                    val scale = pxPerMs(editor)
                    val time = editor.timeMs + (tap.x - size.width / 2f) / scale
                    val inside = time >= current.startMs.toLong() && time <= current.endMs.toLong()
                    editor.selected = if (inside) current.id else null
                }
            }
            .pointerInput(layer.id, durationMs) {
                var mode = DragMode.Scrub
                var dragged = 0f
                var clipStart = 0L
                var clipEnd = 0L
                var scrubTime = 0.0
                detectHorizontalDragGestures(
                    onDragStart = { at ->
                        val scale = pxPerMs(editor)
                        clipStart = current.startMs.toLong()
                        clipEnd = current.endMs.toLong()
                        val left = size.width / 2f + (clipStart - editor.timeMs) * scale
                        val right = size.width / 2f + (clipEnd - editor.timeMs) * scale
                        val toLeft = abs(at.x - left)
                        val toRight = abs(at.x - right)
                        val reach = HandleReach.toPx()
                        mode = when {
                            editor.selected != current.id || current.locked -> DragMode.Scrub
                            toLeft <= reach && toLeft <= toRight -> DragMode.TrimStart
                            toRight <= reach -> DragMode.TrimEnd
                            // A clip as long as the project has nowhere to go, so it scrubs.
                            at.x in left..right && clipEnd - clipStart < durationMs -> DragMode.Move
                            else -> DragMode.Scrub
                        }
                        dragged = 0f
                        scrubTime = editor.timeMs.toDouble()
                        editor.playing = false
                    },
                    onDragEnd = {
                        val range = preview
                        if (range != null && range != (clipStart to clipEnd)) {
                            val id = current.id
                            editor.edit {
                                when (mode) {
                                    DragMode.Move -> it.moveLayer(id, range.first.toULong())
                                    DragMode.TrimStart -> it.trimLayerStart(id, range.first.toULong())
                                    DragMode.TrimEnd -> it.trimLayerEnd(id, range.second.toULong())
                                    DragMode.Scrub -> Unit
                                }
                                null
                            }
                        }
                        preview = null
                    },
                    onDragCancel = { preview = null },
                ) { change, amount ->
                    change.consume()
                    val scale = pxPerMs(editor)
                    if (mode == DragMode.Scrub) {
                        scrubTime = (scrubTime - amount / scale).coerceIn(0.0, durationMs - 1.0)
                        editor.timeMs = scrubTime.toLong()
                    } else {
                        dragged += amount
                        val delta = (dragged / scale).toLong()
                        val reach = (SnapReach.toPx() / scale).toLong()
                        val playheadTime = editor.timeMs
                        fun snap(time: Long) =
                            if (abs(time - playheadTime) <= reach) playheadTime else time
                        preview = when (mode) {
                            DragMode.Move -> {
                                val length = clipEnd - clipStart
                                var start = clipStart + delta
                                start = if (abs(start - playheadTime) <= reach) {
                                    playheadTime
                                } else {
                                    snap(start + length) - length
                                }
                                start = start.coerceIn(0L, max(durationMs - length, clipStart))
                                start to start + length
                            }
                            DragMode.TrimStart -> snap(clipStart + delta).coerceIn(0L, clipEnd - 1) to clipEnd
                            else -> clipStart to snap(clipEnd + delta).coerceIn(clipStart + 1, durationMs)
                        }
                    }
                }
            },
    ) {
        val scale = pxPerMs(editor)
        val (start, end) = preview ?: (layer.startMs.toLong() to layer.endMs.toLong())
        fun position(time: Long) = size.width / 2 + (time - editor.timeMs) * scale

        val left = position(start)
        val right = position(end)
        val top = 4.dp.toPx()
        val height = size.height - 2 * top
        val alpha = if (layer.visible) 1f else 0.4f
        drawRoundRect(
            clip,
            topLeft = Offset(left, top),
            size = Size(right - left, height),
            cornerRadius = CornerRadius(8.dp.toPx()),
            alpha = alpha,
        )
        if (selected && !layer.locked) {
            val handle = Size(4.dp.toPx(), height - 16.dp.toPx())
            for (x in listOf(left + 4.dp.toPx(), right - 8.dp.toPx())) {
                drawRoundRect(ink, Offset(x, top + 8.dp.toPx()), handle, CornerRadius(2.dp.toPx()))
            }
        }
        val textStart = max(left, 0f) + 12.dp.toPx()
        val room = (minOf(right, size.width) - textStart - 12.dp.toPx()).toInt()
        if (room > 24.dp.toPx()) {
            val name = measurer.measure(
                layer.name,
                style,
                overflow = TextOverflow.Ellipsis,
                maxLines = 1,
                constraints = Constraints(maxWidth = room),
            )
            drawText(
                name,
                color = ink,
                topLeft = Offset(textStart, (size.height - name.size.height) / 2),
                alpha = alpha,
            )
        }
        val radius = 4.dp.toPx()
        for (key in layer.keyframesMs) {
            val x = position(key.toLong())
            if (x < left || x > right || x < -radius || x > size.width + radius) continue
            val y = size.height - top - radius - 2.dp.toPx()
            val diamond = Path().apply {
                moveTo(x, y - radius)
                lineTo(x + radius, y)
                lineTo(x, y + radius)
                lineTo(x - radius, y)
                close()
            }
            drawPath(diamond, ink, alpha = alpha)
        }
    }
}
