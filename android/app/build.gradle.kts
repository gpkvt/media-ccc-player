import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

/** Android ABIs with their Rust targets. Limit them with -Pabis=arm64-v8a,x86_64. */
val rustTargets = mapOf(
    "arm64-v8a" to "aarch64-linux-android",
    // Many TV devices have a 64-bit processor but run 32-bit Android.
    "armeabi-v7a" to "armv7-linux-androideabi",
    "x86_64" to "x86_64-linux-android",
)
val abis = providers.gradleProperty("abis").orNull?.split(',') ?: rustTargets.keys.toList()
val cargoWorkspace: Directory = rootProject.layout.projectDirectory.dir("..")
val minSdkVersion = 26

/** Both apps have the version of the Cargo workspace. */
val appVersion = providers.fileContents(cargoWorkspace.file("Cargo.toml")).asText.map { toml ->
    Regex("""^version = "(\d+\.\d+\.\d+)"$""", RegexOption.MULTILINE).find(toml)!!.groupValues[1]
}.get()

android {
    namespace = "org.gpkvt.mediacccplayer"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        // The name from before the project was renamed. With another ID, Android
        // would install a second app without the watch history.
        applicationId = "org.gpkvt.mediacccplayer"
        minSdk = minSdkVersion
        targetSdk = libs.versions.targetSdk.get().toInt()
        // 1.2.3 becomes 10203. Android refuses updates with a lower number.
        versionCode = appVersion.split('.').fold(0) { code, part -> code * 100 + part.toInt() }
        versionName = appVersion
        ndk { abiFilters += abis }
    }

    // The key stays outside the repository. Without it, the APK is not signed.
    val keystore = providers.environmentVariable("ANDROID_KEYSTORE").orNull
    if (keystore != null) {
        signingConfigs.create("release") {
            storeFile = file(keystore)
            storePassword = providers.environmentVariable("ANDROID_KEYSTORE_PASSWORD").get()
            keyAlias = providers.environmentVariable("ANDROID_KEY_ALIAS").get()
            keyPassword = providers.environmentVariable("ANDROID_KEY_PASSWORD")
                .getOrElse(storePassword!!)
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    buildFeatures { compose = true }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        warningsAsErrors = true
        // New versions of libraries must not break unrelated builds.
        disable += setOf(
            // Lint cannot see through the list of ABIs above, which has x86_64.
            "ChromeOsAbiSupport",
            "AndroidGradlePluginVersion",
            "GradleDependency",
            "NewerVersionAvailable",
            "OldTargetApi",
        )
    }

    testOptions { unitTests.isIncludeAndroidResources = true }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.compose.ui)
    implementation(libs.tv.material)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.exoplayer.hls)
    implementation(libs.media3.session)
    implementation(libs.media3.ui)
    implementation(libs.coil.compose)
    implementation(libs.coil.network)
    implementation(libs.jna) { artifact { type = "aar" } }

    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    debugImplementation(libs.compose.ui.test.manifest)
}

/** Builds the Rust library for every ABI. Cargo decides what is up to date. */
@UntrackedTask(because = "Cargo tracks its own inputs")
abstract class CargoBuild @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal abstract val workspace: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:Input abstract val targets: MapProperty<String, String>
    @get:Input abstract val minSdk: Property<Int>
    @get:OutputDirectory abstract val libraries: DirectoryProperty

    @TaskAction
    fun build() {
        val host = if (System.getProperty("os.name").startsWith("Mac")) "darwin" else "linux"
        val bin = ndk.get().dir("toolchains/llvm/prebuilt/$host-x86_64/bin").asFile

        // Libraries of ABIs that are no longer built would be outdated.
        libraries.get().asFile.deleteRecursively()
        targets.get().forEach { (abi, target) ->
            val clang = target.replace("armv7-", "armv7a-") + minSdk.get() + "-clang"
            val variable = target.replace('-', '_')
            exec.exec {
                workingDir(workspace)
                commandLine(
                    "cargo", "build", "--locked", "--package", "player-ffi", "--lib",
                    "--profile", "android", "--target", target,
                )
                environment("CARGO_TARGET_${variable.uppercase()}_LINKER", bin.resolve(clang))
                environment("CC_$variable", bin.resolve(clang))
                environment("AR_$variable", bin.resolve("llvm-ar"))
            }
            val output = libraries.get().dir(abi).asFile.apply { mkdirs() }
            workspace.get().file("target/$target/android/libplayer_ffi.so").asFile
                .copyTo(output.resolve("libplayer_ffi.so"), overwrite = true)
        }
    }
}

/** Generates the Kotlin side of the Rust library. */
abstract class GenerateBindings @Inject constructor(private val exec: ExecOperations) :
    DefaultTask() {
    @get:Internal abstract val workspace: DirectoryProperty
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val libraries: DirectoryProperty
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val config: RegularFileProperty
    @get:OutputDirectory abstract val sources: DirectoryProperty

    @TaskAction
    fun generate() {
        val library = libraries.get().asFile.walk().first { it.extension == "so" }
        exec.exec {
            workingDir(workspace)
            commandLine(
                "cargo", "run", "--locked", "--package", "player-ffi", "--features", "bindgen",
                "--bin", "uniffi-bindgen", "--", "generate", "--language", "kotlin",
                "--no-format", "--out-dir", sources.get().asFile, library,
            )
        }
    }
}

val androidComponents = extensions.getByType<ApplicationAndroidComponentsExtension>()

val cargoBuild = tasks.register<CargoBuild>("cargoBuild") {
    workspace = cargoWorkspace
    ndk = androidComponents.sdkComponents.ndkDirectory
    targets = rustTargets.filterKeys(abis::contains)
    minSdk = minSdkVersion
    libraries = layout.buildDirectory.dir("rust/jniLibs")
}

val generateBindings = tasks.register<GenerateBindings>("generateBindings") {
    workspace = cargoWorkspace
    libraries = cargoBuild.flatMap { it.libraries }
    config = cargoWorkspace.file("crates/player-ffi/uniffi.toml")
}

androidComponents.onVariants { variant ->
    variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuild::libraries)
    variant.sources.kotlin?.addGeneratedSourceDirectory(generateBindings, GenerateBindings::sources)
}
