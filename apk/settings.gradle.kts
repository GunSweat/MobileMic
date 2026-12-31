pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "MobileMic"
include(":app", ":pmb")
// The shared PC to phone library (git submodule).
project(":pmb").projectDir = file("../pmb/android")
