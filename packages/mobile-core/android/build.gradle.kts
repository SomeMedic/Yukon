import java.util.Properties

plugins {
    id("com.android.library")
}

val coreProperties = Properties().apply { file("core.properties").inputStream().use(::load) }
val repoRoot: File = projectDir.resolve("../../..").canonicalFile
val coreScript: File = repoRoot.resolve("scripts/mobile/build-android-core.sh")
val coreDir: File = projectDir.resolve("core")
val coreAbis: List<String> = ((findProperty("yukon.core.abis") as String?) ?: coreProperties.getProperty("abis"))
    .split(',')
    .map(String::trim)
    .filter(String::isNotEmpty)
val corePrebuilt: Boolean = (findProperty("yukon.core.prebuilt") as String?).toBoolean()

android {
    namespace = "com.yukon.mobile"
    compileSdk = coreProperties.getProperty("compileSdk").toInt()
    ndkVersion = coreProperties.getProperty("ndkVersion")

    defaultConfig {
        minSdk = coreProperties.getProperty("minSdk").toInt()
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        buildConfig = false
    }

    sourceSets {
        getByName("main") {
            kotlin.directories.add(coreDir.resolve("kotlin").path)
            jniLibs.directories.add(coreDir.resolve("jniLibs").path)
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

val ndkDirectory = androidComponents.sdkComponents.ndkDirectory

val buildYukonCore = tasks.register<Exec>("buildYukonCore") {
    group = "build"
    description = "Builds libyukon_mobile.so and the Kotlin bindings from crates/yukon-mobile."
    workingDir = repoRoot
    commandLine(
        listOf("bash", coreScript.path, "--abi", coreAbis.joinToString(",")) +
            if (corePrebuilt) listOf("--check") else emptyList(),
    )
    argumentProviders.add(CommandLineArgumentProvider { listOf("--ndk", ndkDirectory.get().asFile.path) })
}

val buildYukonHostCore = tasks.register<Exec>("buildYukonHostCore") {
    group = "verification"
    description = "Builds the core for this machine so JVM unit tests can load it."
    workingDir = repoRoot
    commandLine(
        listOf("bash", coreScript.path, "--host-only") +
            if (corePrebuilt) listOf("--check") else emptyList(),
    )
}

tasks.named("preBuild") { dependsOn(buildYukonCore) }

tasks.withType<Test>().configureEach {
    dependsOn(buildYukonHostCore)
    systemProperty("jna.library.path", coreDir.resolve("host").path)
}

dependencies {
    api("net.java.dev.jna:jna:5.19.1@aar")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    implementation("androidx.annotation:annotation:1.9.1")
    testImplementation("net.java.dev.jna:jna:5.19.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.10.2")
}
