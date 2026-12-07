plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "de.comanu.aicockpit"
    compileSdk = 37

    defaultConfig {
        applicationId = "de.comanu.aicockpit"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
        versionName = "1.0.0"
        // Firebase (Push über FCM): Werte aus dem Firebase-Projekt, z. B. in ~/.gradle/gradle.properties.
        // Fehlen sie, baut die App trotzdem – Mitteilungen sind dann aus.
        mapOf(
            "aicFcmProjectId" to "FCM_PROJECT_ID",
            "aicFcmAppId" to "FCM_APP_ID",
            "aicFcmApiKey" to "FCM_API_KEY",
            "aicFcmSenderId" to "FCM_SENDER_ID",
        ).forEach { (prop, field) ->
            buildConfigField("String", field, "\"${project.findProperty(prop) ?: ""}\"")
        }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // Upload-Schlüssel für Google Play: Pfad und Passwörter in ~/.gradle/gradle.properties – nie im Repo.
    val keystore = project.findProperty("aicKeystore") as String?
    signingConfigs {
        if (keystore != null) create("upload") {
            storeFile = file(keystore)
            storePassword = project.findProperty("aicKeystorePassword") as String?
            keyAlias = project.findProperty("aicKeyAlias") as String?
            keyPassword = project.findProperty("aicKeyPassword") as String?
        }
    }

    buildTypes {
        release {
            if (keystore != null) signingConfig = signingConfigs.getByName("upload")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true; buildConfig = true }
}

dependencies {
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.activity:activity-compose:1.11.0")
    // Play-Dienste ziehen eine alte Fragment-Version mit; ab 1.3 funktionieren Activity-Result-Aufrufe sicher
    implementation("androidx.fragment:fragment-ktx:1.8.9")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.3")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.3")
    implementation("androidx.compose.ui:ui:1.12.1")
    implementation("androidx.compose.foundation:foundation:1.12.1")
    implementation("androidx.compose.material3:material3:1.5.0-beta01")
    implementation("androidx.compose.material:material-icons-extended:1.7.8")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    implementation("com.google.firebase:firebase-messaging:25.0.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-play-services:1.10.2")
    // QR-Code scannen über Google Play-Dienste: keine Kamera-Berechtigung nötig
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    testImplementation("junit:junit:4.13.2")
}
