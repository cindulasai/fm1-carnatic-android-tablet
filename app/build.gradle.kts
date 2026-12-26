import java.util.Properties

plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.compose.compiler)
}

val localProps = Properties().apply {
  rootProject.file("local.properties").takeIf { it.exists() }?.inputStream()?.use { load(it) }
}
val ndkVer = "28.2.13676358"

android {
  namespace = "com.criapix.fm1droid"
  compileSdk = 36
  ndkVersion = ndkVer
  defaultConfig {
    applicationId = "com.fm1carnatic.nativeapp"
    minSdk = 26
    targetSdk = 35
    versionCode = 13
    versionName = "2.0.6"
    ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
  }

  buildTypes {
    release {
      isMinifyEnabled = true
      isShrinkResources = true
      vcsInfo.include = false
      proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
    }
  }
  sourceSets["main"].assets.directories.add(layout.buildDirectory.dir("core-assets").get().asFile.path)
  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }
  buildFeatures {
    compose = true
    aidl = false
    buildConfig = false
    shaders = false
  }
  packaging {
    resources { excludes += setOf("/META-INF/{AL2.0,LGPL2.1}", "DebugProbesKt.bin") }
  }
}

kotlin { jvmToolchain(17) }

dependencies {
  val composeBom = platform(libs.androidx.compose.bom)
  implementation(composeBom)

  implementation(libs.androidx.core.ktx)
  implementation(libs.androidx.lifecycle.runtime.ktx)
  implementation(libs.androidx.activity.compose)
  implementation(libs.androidx.lifecycle.runtime.compose)
  implementation(libs.androidx.lifecycle.viewmodel.compose)

  implementation(libs.androidx.compose.ui)
  implementation(libs.androidx.compose.material3)
  debugImplementation(libs.androidx.compose.ui.tooling)

  testImplementation(libs.junit)
  testImplementation(libs.kotlinx.coroutines.test)

}

// Rust and the instrument's C (core/) -> libfm1droid.so
val sdkDir = localProps.getProperty("sdk.dir") ?: System.getenv("ANDROID_HOME") ?: ""
val cargoNdk = tasks.register<Exec>("cargoNdk") {
  workingDir = rootProject.file("native/fm1droid")
  environment("ANDROID_NDK_HOME", File(sdkDir, "ndk/$ndkVer").absolutePath)
  // no path of the computer it is built on inside the app
  val home = System.getProperty("user.home")
  environment("RUSTFLAGS", "--remap-path-prefix=${rootProject.projectDir}=. --remap-path-prefix=$home=~")
  inputs.dir(rootProject.file("native/fm1droid/src"))
  inputs.file(rootProject.file("native/fm1droid/Cargo.toml"))
  inputs.file(rootProject.file("native/fm1droid/build.rs"))
  inputs.dir(rootProject.file("core"))
  outputs.dir(rootProject.file("app/src/main/jniLibs"))
  commandLine(
    "cargo", "ndk", "-t", "arm64-v8a", "-t", "armeabi-v7a", "-t", "x86_64", "--platform", "26",
    "-o", rootProject.file("app/src/main/jniLibs").absolutePath,
    "build", "--release", "--locked",
  )
}
// which fm1-carnatic this is, and every licence, inside the APK
val coreAssets = tasks.register<Copy>("coreAssets") {
  into(layout.buildDirectory.dir("core-assets"))
  from(rootProject.file("core/SOURCE"))
  from(rootProject.file("core/licenses")) { into("licenses") }
  from(rootProject.file("core/LICENSE")) { into("licenses"); rename { "GPL-3.0.txt" } }
  from(rootProject.file("core/LICENSING.md")) { into("licenses") }
  from(rootProject.file("LICENSE-fm1droid.txt")) { into("licenses") }
  from(rootProject.file("LICENSE-fm1-emu.txt")) { into("licenses") }
  from(rootProject.file("LICENSE-rust-libraries.txt")) { into("licenses") }
}
tasks.named("preBuild") { dependsOn(cargoNdk, coreAssets) }
