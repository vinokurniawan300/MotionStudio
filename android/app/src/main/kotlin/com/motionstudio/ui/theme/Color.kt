package com.motionstudio.ui.theme

import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

// The only place UI chrome may define literal colors: the static fallback used
// below Android 12 or when Dynamic Color is off. Sampled from the design mockups:
// lavender primary, coral tertiary (play button and playhead).

val BrandDarkColorScheme = darkColorScheme(
    primary = Color(0xFFD6BEF8),
    onPrimary = Color(0xFF3B2060),
    primaryContainer = Color(0xFF523878),
    onPrimaryContainer = Color(0xFFEDDCFF),
    secondary = Color(0xFFCEC2DA),
    onSecondary = Color(0xFF342D40),
    secondaryContainer = Color(0xFF4B4357),
    onSecondaryContainer = Color(0xFFEADEF7),
    tertiary = Color(0xFFF29A7E),
    onTertiary = Color(0xFF55200F),
    tertiaryContainer = Color(0xFF723522),
    onTertiaryContainer = Color(0xFFFFDBD0),
    background = Color(0xFF18161B),
    onBackground = Color(0xFFE7E1E8),
    surface = Color(0xFF18161B),
    onSurface = Color(0xFFE7E1E8),
    surfaceVariant = Color(0xFF49454E),
    onSurfaceVariant = Color(0xFFCBC4CF),
    surfaceContainerLowest = Color(0xFF121015),
    surfaceContainerLow = Color(0xFF1D1B20),
    surfaceContainer = Color(0xFF222025),
    surfaceContainerHigh = Color(0xFF2C2A30),
    surfaceContainerHighest = Color(0xFF37343B),
    outline = Color(0xFF948F99),
    outlineVariant = Color(0xFF49454E),
)

val BrandLightColorScheme = lightColorScheme(
    primary = Color(0xFF43204F),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFEDDCFF),
    onPrimaryContainer = Color(0xFF270D4B),
    secondary = Color(0xFF645A70),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFEFE4F0),
    onSecondaryContainer = Color(0xFF20182A),
    tertiary = Color(0xFF9B432C),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFF3D9D2),
    onTertiaryContainer = Color(0xFF3B0A00),
    background = Color(0xFFFDF8F6),
    onBackground = Color(0xFF1D1A1F),
    surface = Color(0xFFFDF8F6),
    onSurface = Color(0xFF1D1A1F),
    surfaceVariant = Color(0xFFE8E0EB),
    onSurfaceVariant = Color(0xFF49454E),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFF8F1F4),
    surfaceContainer = Color(0xFFF3EBF0),
    surfaceContainerHigh = Color(0xFFEDE5EB),
    surfaceContainerHighest = Color(0xFFE7E0E6),
    outline = Color(0xFF7A757F),
    outlineVariant = Color(0xFFCBC4CF),
)
