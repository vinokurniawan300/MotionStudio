package com.motionstudio.canvas

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.unit.dp

// This package is isolated from the UI theme: it must never read the Material color scheme.
// Every color here comes from the project or is a fixed, neutral constant.
// scripts/check-theme-isolation.sh enforces this.

private val CheckerLight = Color(0xFFFFFFFF)
private val CheckerDark = Color(0xFFCCCCCC)

/** Project background. `backgroundArgb == null` means transparent. */
@Composable
fun ProjectCanvas(backgroundArgb: Int?, modifier: Modifier = Modifier) {
    Canvas(modifier) {
        if (backgroundArgb != null) {
            drawRect(Color(backgroundArgb))
            return@Canvas
        }
        val cell = 8.dp.toPx()
        clipRect {
            drawRect(CheckerLight)
            var row = 0
            while (row * cell < size.height) {
                var column = row % 2
                while (column * cell < size.width) {
                    drawRect(CheckerDark, Offset(column * cell, row * cell), Size(cell, cell))
                    column += 2
                }
                row++
            }
        }
    }
}
