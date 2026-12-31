plugins { kotlin("jvm") version "2.3.20" }
repositories { mavenCentral() }
dependencies { testImplementation(kotlin("test-junit")) }
kotlin { jvmToolchain(21) }
val repo = rootDir.parentFile.parentFile.absolutePath
sourceSets {
    main {
        kotlin.srcDirs("$repo/shared/src/commonMain/kotlin", "$repo/shared/src/jvmSharedMain/kotlin", "$repo/desktopApp/src/main/kotlin")
        kotlin.include("com/music/beatwave/playback/smart/*.kt", "com/music/beatwave/playback/TransitionFilter.kt",
            "com/music/beatwave/desktop/DesktopAudioSpeed.kt", "com/music/beatwave/desktop/DesktopTempoBuffer.kt",
            "com/music/beatwave/desktop/DesktopTransitionRide.kt", "com/music/beatwave/desktop/DesktopTransitionEcho.kt",
            "com/music/beatwave/desktop/DesktopPlayhead.kt", "com/music/beatwave/desktop/DesktopPcmWrite.kt")
        // These runtime adapters are exercised by :shared:jvmTest and :desktopApp:test.
        kotlin.exclude("**/AnalysisStore.kt", "**/AutoMixSession.kt", "**/TrackFeatures.kt",
            "**/BeatTracker.kt", "**/MelSpectrogram.kt", "**/NativeAnalysisLibrary.kt", "**/VocalTracker.kt")
    }
    test {
        kotlin.srcDirs("$repo/shared/src/commonTest/kotlin", "$repo/desktopApp/src/test/kotlin")
        kotlin.include("com/music/beatwave/playback/smart/*.kt", "**/DesktopTempoBufferTest.kt", "**/DesktopTransitionFilterTest.kt", "**/DesktopTransitionEchoTest.kt", "**/DesktopPlayheadTest.kt", "**/DesktopBeatAwarePcmTest.kt", "**/DesktopPcmWriteTest.kt", "**/DesktopUpstreamCurvesTest.kt")
    }
}
tasks.test { testLogging { events("passed", "skipped", "failed") } }
