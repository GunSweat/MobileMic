plugins {
    id("com.android.application")
}

android {
    namespace = "dev.mobilemic"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.mobilemic"
        minSdk = 29
        targetSdk = 36
        versionCode = 2
        versionName = "1.0.0"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(project(":pmb"))
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}
