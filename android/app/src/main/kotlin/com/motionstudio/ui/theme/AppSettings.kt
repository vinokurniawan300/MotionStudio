package com.motionstudio.ui.theme

import android.content.Context

enum class ThemeMode { System, Light, Dark }

data class AppSettings(
    val dynamicColor: Boolean = true,
    val themeMode: ThemeMode = ThemeMode.System,
    val expressiveMotion: Boolean = true,
) {
    fun save(context: Context) {
        preferences(context).edit()
            .putBoolean(DYNAMIC_COLOR, dynamicColor)
            .putString(THEME_MODE, themeMode.name)
            .putBoolean(EXPRESSIVE_MOTION, expressiveMotion)
            .apply()
    }

    companion object {
        private const val DYNAMIC_COLOR = "dynamic_color"
        private const val THEME_MODE = "theme_mode"
        private const val EXPRESSIVE_MOTION = "expressive_motion"

        private fun preferences(context: Context) =
            context.getSharedPreferences("settings", Context.MODE_PRIVATE)

        fun load(context: Context): AppSettings {
            val stored = preferences(context)
            return AppSettings(
                dynamicColor = stored.getBoolean(DYNAMIC_COLOR, true),
                themeMode = ThemeMode.entries
                    .firstOrNull { it.name == stored.getString(THEME_MODE, null) }
                    ?: ThemeMode.System,
                expressiveMotion = stored.getBoolean(EXPRESSIVE_MOTION, true),
            )
        }
    }
}
