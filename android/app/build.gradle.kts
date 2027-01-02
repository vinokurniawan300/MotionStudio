import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
}

android {
    namespace = "com.motionstudio"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "com.motionstudio"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        debug {
            ndk { abiFilters += "arm64-v8a" }
        }
        release {
            // Signed with the debug key so that it can be installed for testing.
            // A published app needs its own key.
            signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { compose = true }

    // Uncompressed, page-aligned .so files (required for 16 KB page devices).
    packaging { jniLibs { useLegacyPackaging = false } }
}

/** Cross-compiles motion-ffi with cargo-ndk. Cargo handles incrementality itself. */
abstract class CargoNdkTask @Inject constructor(private val execOps: ExecOperations) : DefaultTask() {
    @get:Internal abstract val rustDir: DirectoryProperty
    @get:Internal abstract val ndkDir: DirectoryProperty
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val releaseProfile: Property<Boolean>
    @get:Input abstract val apiLevel: Property<Int>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        val command = buildList {
            addAll(listOf("cargo", "ndk"))
            abis.get().forEach { addAll(listOf("-t", it)) }
            addAll(listOf("--platform", apiLevel.get().toString(), "-o", out.absolutePath))
            addAll(listOf("build", "-p", "motion-ffi"))
            if (releaseProfile.get()) add("--release")
        }
        execOps.exec {
            workingDir(rustDir.get().asFile)
            environment("ANDROID_NDK_HOME", ndkDir.get().asFile.absolutePath)
            commandLine(command)
        }
    }
}

/** Generates the Kotlin bindings from a host build of motion-ffi. */
abstract class UniffiBindgenTask @Inject constructor(private val execOps: ExecOperations) : DefaultTask() {
    @get:Internal abstract val rustDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val rust = rustDir.get().asFile
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        execOps.exec {
            workingDir(rust)
            commandLine("cargo", "build", "-p", "motion-ffi")
        }
        val library = rust.resolve("target/debug/${System.mapLibraryName("motion_ffi")}")
        execOps.exec {
            workingDir(rust)
            commandLine(
                "cargo", "run", "-p", "motion-ffi", "--features", "cli", "--bin", "uniffi-bindgen", "--",
                "generate", library.absolutePath, "--language", "kotlin", "--no-format",
                "--out-dir", out.absolutePath,
            )
        }
    }
}

val rustWorkspace: Directory = rootProject.layout.projectDirectory.dir("../rust")
val releaseAbis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")
val debugAbis = listOf("arm64-v8a")

androidComponents {
    onVariants { variant ->
        val capitalized = variant.name.replaceFirstChar(Char::uppercase)
        val isRelease = variant.buildType == "release"
        val jniDir = layout.buildDirectory.dir("rustJniLibs/${variant.name}")
        // A static source directory must exist at configuration time.
        jniDir.get().asFile.mkdirs()

        val cargoNdk = tasks.register<CargoNdkTask>("cargoNdk$capitalized") {
            rustDir.set(rustWorkspace)
            ndkDir.set(sdkComponents.ndkDirectory)
            abis.set(if (isRelease) releaseAbis else debugAbis)
            releaseProfile.set(isRelease)
            apiLevel.set(26)
            outputDir.set(jniDir)
            outputs.upToDateWhen { false }
        }
        variant.sources.jniLibs?.addStaticSourceDirectory(jniDir.get().asFile.absolutePath)
        tasks.matching { it.name == "pre${capitalized}Build" }.configureEach { dependsOn(cargoNdk) }

        val bindgen = tasks.register<UniffiBindgenTask>("uniffiBindgen$capitalized") {
            rustDir.set(rustWorkspace)
            outputs.upToDateWhen { false }
        }
        variant.sources.kotlin?.addGeneratedSourceDirectory(bindgen, UniffiBindgenTask::outputDir)
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.icons.extended)
    implementation(libs.activity.compose)
    implementation(libs.activity.ktx)
    // UniFFI's Kotlin bindings load the native library through JNA.
    implementation(variantOf(libs.jna) { artifactType("aar") })
    debugImplementation(libs.compose.ui.tooling)
}
