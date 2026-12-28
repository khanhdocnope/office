import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Khóa ký ổn định (nếu có android/keystore.properties, xem ADR-012): giúp cài
// bản mới đè lên bản cũ mà giữ nguyên dữ liệu trong app. CI khôi phục file này
// từ GitHub Secrets; không có secret thì giữ hành vi khóa debug mặc định.
val keystorePropertiesFile = rootProject.file("keystore.properties")
val keystoreProperties = Properties()
val hasStableSigningKey = keystorePropertiesFile.isFile()
if (hasStableSigningKey) {
    keystoreProperties.load(keystorePropertiesFile.inputStream())
}
// CI truyền -PappVersionCode/-PappVersionName (run_number) để mỗi bản build có
// versionCode tăng dần; build cục bộ không truyền thì dùng mặc định bên dưới.
val propVersionCode = (project.findProperty("appVersionCode") as? String)?.toIntOrNull()
val propVersionName = project.findProperty("appVersionName") as? String

android {
    namespace = "com.khanhdocnope.noffice"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.khanhdocnope.noffice"
        minSdk = 26
        targetSdk = 35
        versionCode = propVersionCode ?: 1
        versionName = propVersionName ?: "0.1.0"
    }

    signingConfigs {
        if (hasStableSigningKey) {
            create("stable") {
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
                keystoreProperties.getProperty("storeType")?.let { storeType = it }
            }
        }
    }

    buildTypes {
        debug {
            if (hasStableSigningKey) {
                signingConfig = signingConfigs.getByName("stable")
            }
        }
        release {
            if (hasStableSigningKey) {
                signingConfig = signingConfigs.getByName("stable")
            }
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
