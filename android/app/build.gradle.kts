plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val rustNdkVersion = "28.2.13676358"
val rustMinSdk = 24

// Build fewer ABIs for a faster development build, e.g. -PrustAbis=x86
val rustAbis = providers.gradleProperty("rustAbis")
    .orElse("armeabi-v7a,arm64-v8a,x86,x86_64")
    .map { it.split(",") }

android {
    namespace = "de.gpkvt.mediacccplayer"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    ndkVersion = rustNdkVersion

    defaultConfig {
        applicationId = "de.gpkvt.mediacccplayer"
        minSdk = rustMinSdk
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // JNA ships more ABIs; packaging one without our library would crash there.
        ndk { abiFilters += rustAbis.get() }
    }

    buildFeatures {
        compose = true
    }
}

/** Builds the Rust library for every ABI and generates its Kotlin bindings. */
abstract class BuildRustTask @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val ndkVersion: Property<String>

    @get:OutputDirectory
    abstract val libraries: DirectoryProperty

    @get:OutputDirectory
    abstract val bindings: DirectoryProperty

    @TaskAction
    fun build() {
        val libraryDir = libraries.get().asFile
        val bindingsDir = bindings.get().asFile
        // Do not package ABIs left over from a previous build.
        libraryDir.deleteRecursively()
        bindingsDir.deleteRecursively()

        exec.exec {
            workingDir = workspace.get().asFile
            environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
            commandLine(
                listOf("cargo", "ndk", "--platform", minSdk.get().toString()) +
                    abis.get().flatMap { listOf("--target", it) } +
                    listOf("--output-dir", libraryDir.path) +
                    listOf("build", "--package", "player-android", "--lib", "--release", "--locked"),
            )
        }
        exec.exec {
            workingDir = workspace.get().asFile
            commandLine(
                "cargo", "run", "--package", "player-android", "--features", "bindgen",
                "--bin", "uniffi-bindgen", "--locked", "--",
                "generate", "$libraryDir/${abis.get().first()}/libplayer_android.so",
                "--language", "kotlin", "--no-format", "--out-dir", bindingsDir.path,
            )
        }
    }
}

val buildRust = tasks.register<BuildRustTask>("buildRust") {
    val root = rootProject.layout.projectDirectory.dir("..")
    workspace = root
    sources.from(
        root.file("Cargo.toml"),
        root.file("Cargo.lock"),
        root.dir("crates/player-core"),
        root.dir("crates/player-android"),
    )
    abis = rustAbis
    minSdk = rustMinSdk
    ndkVersion = rustNdkVersion
    ndk = androidComponents.sdkComponents.ndkDirectory
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(buildRust, BuildRustTask::libraries)
        variant.sources.kotlin?.addGeneratedSourceDirectory(buildRust, BuildRustTask::bindings)
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    implementation("androidx.tv:tv-material:1.1.0")
    // Required by the generated UniFFI bindings.
    implementation("net.java.dev.jna:jna:5.19.1@aar")
}
