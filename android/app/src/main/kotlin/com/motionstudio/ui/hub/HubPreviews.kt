package com.motionstudio.ui.hub

import android.content.res.Configuration.UI_MODE_NIGHT_YES
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.tooling.preview.Wallpapers
import com.motionstudio.ui.theme.MotionStudioTheme

private val Sample = ProjectCardState(
    width = 1920,
    height = 1080,
    fps = 30,
    backgroundArgb = null,
    engineVersion = "0.1.0",
)

@Composable
private fun Hub(darkTheme: Boolean, dynamicColor: Boolean) {
    MotionStudioTheme(darkTheme = darkTheme, dynamicColor = dynamicColor) {
        HubScreen(
            demo = Sample,
            projects = listOf(Sample.copy(width = 1080, height = 1920, id = "1798862400000")),
            message = null,
            onMessageShown = {},
            onOpenDemo = {},
            onOpen = {},
            onDelete = {},
            onImport = {},
            onNewProject = {},
            onSettings = {},
        )
    }
}

@Preview(name = "Light static")
@Composable
private fun LightStaticPreview() = Hub(darkTheme = false, dynamicColor = false)

@Preview(name = "Dark static", uiMode = UI_MODE_NIGHT_YES)
@Composable
private fun DarkStaticPreview() = Hub(darkTheme = true, dynamicColor = false)

@Preview(name = "Dynamic light", apiLevel = 35, wallpaper = Wallpapers.RED_DOMINATED_EXAMPLE)
@Composable
private fun DynamicLightPreview() = Hub(darkTheme = false, dynamicColor = true)

@Preview(name = "Dynamic dark", apiLevel = 35, uiMode = UI_MODE_NIGHT_YES, wallpaper = Wallpapers.BLUE_DOMINATED_EXAMPLE)
@Composable
private fun DynamicDarkPreview() = Hub(darkTheme = true, dynamicColor = true)
