use crate::{File, Scope};

/// The files of the SDK for servers.
pub fn server() -> Vec<File> {
    vec![
        File::new(Scope::Copy, ".editorconfig", "/kotlin/.editorconfig"),
        File::new(Scope::Copy, ".github/workflows/publish.yml", "/kotlin/.github/workflows/publish.yml"),
        File::new(
            Scope::Method,
            "docs/examples/kotlin/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "/kotlin/docs/kotlin/example.md.twig",
        ),
        File::new(
            Scope::Method,
            "docs/examples/java/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "/kotlin/docs/java/example.md.twig",
        ),
        File::new(Scope::Copy, "gradle/wrapper/gradle-wrapper.jar", "kotlin/gradle/wrapper/gradle-wrapper.jar"),
        File::new(
            Scope::Copy,
            "gradle/wrapper/gradle-wrapper.properties",
            "/kotlin/gradle/wrapper/gradle-wrapper.properties",
        ),
        File::new(Scope::Copy, ".gitignore", "/kotlin/.gitignore"),
        File::new(Scope::Default, "build.gradle.kts", "/kotlin/build.gradle.kts.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "/kotlin/CHANGELOG.md.twig"),
        File::new(Scope::Copy, "gradle.properties", "/kotlin/gradle.properties"),
        File::new(Scope::Copy, "gradlew", "/kotlin/gradlew"),
        File::new(Scope::Copy, "gradlew.bat", "/kotlin/gradlew.bat"),
        File::new(Scope::Default, "LICENSE.md", "/kotlin/LICENSE.md.twig"),
        File::new(Scope::Default, "README.md", "/kotlin/README.md.twig"),
        File::new(Scope::Default, "settings.gradle.kts", "/kotlin/settings.gradle.kts.twig"),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Client.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Client.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Permission.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Permission.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Role.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Role.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/ID.kt",
            "/kotlin/src/main/kotlin/io/appwrite/ID.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Topic.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Topic.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Query.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Query.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/test/kotlin/{{ sdk.namespace | caseSlash }}/QueryTest.kt",
            "/kotlin/src/test/kotlin/io/appwrite/QueryTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/Operator.kt",
            "/kotlin/src/main/kotlin/io/appwrite/Operator.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/coroutines/Callback.kt",
            "/kotlin/src/main/kotlin/io/appwrite/coroutines/Callback.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/exceptions/{{spec.info.title | caseUcfirst}}Exception.kt",
            "/kotlin/src/main/kotlin/io/appwrite/exceptions/Exception.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/extensions/JsonExtensions.kt",
            "/kotlin/src/main/kotlin/io/appwrite/extensions/JsonExtensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/test/kotlin/{{ sdk.namespace | caseSlash }}/JsonRequestBodyTest.kt",
            "/kotlin/src/test/kotlin/io/appwrite/JsonRequestBodyTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/test/kotlin/{{ sdk.namespace | caseSlash }}/JsonCastTest.kt",
            "/kotlin/src/test/kotlin/io/appwrite/JsonCastTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/test/kotlin/{{ sdk.namespace | caseSlash }}/TopicTest.kt",
            "/kotlin/src/test/kotlin/io/appwrite/TopicTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/extensions/TypeExtensions.kt",
            "/kotlin/src/main/kotlin/io/appwrite/extensions/TypeExtensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/services/Service.kt",
            "/kotlin/src/main/kotlin/io/appwrite/services/Service.kt.twig",
        ),
        File::new(
            Scope::Service,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/services/{{service.name | caseUcfirst}}.kt",
            "/kotlin/src/main/kotlin/io/appwrite/services/ServiceTemplate.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/models/InputFile.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/InputFile.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/models/UploadProgress.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/UploadProgress.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/models/StreamEvent.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/StreamEvent.kt.twig",
        ),
        File::new(
            Scope::Definition,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/models/{{ definitionName | caseUcfirst }}.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/Model.kt.twig",
        ),
        File::new(
            Scope::RequestModel,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/models/{{ requestModelName | caseUcfirst }}.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/RequestModel.kt.twig",
        ),
        File::new(
            Scope::Enum,
            "/src/main/kotlin/{{ sdk.namespace | caseSlash }}/enums/{{ enum.title | caseUcfirst }}.kt",
            "/kotlin/src/main/kotlin/io/appwrite/enums/Enum.kt.twig",
        ),
    ]
}

/// The files of the SDK for Android.
pub fn android() -> Vec<File> {
    vec![
        File::new(Scope::Copy, ".editorconfig", "/kotlin/.editorconfig"),
        File::new(Scope::Copy, ".github/workflows/publish.yml", "/android/.github/workflows/publish.yml"),
        File::new(
            Scope::Method,
            "docs/examples/kotlin/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "/android/docs/kotlin/example.md.twig",
        ),
        File::new(
            Scope::Method,
            "docs/examples/java/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "/android/docs/java/example.md.twig",
        ),
        File::new(Scope::Copy, "gradle/wrapper/gradle-wrapper.jar", "android/gradle/wrapper/gradle-wrapper.jar"),
        File::new(
            Scope::Copy,
            "gradle/wrapper/gradle-wrapper.properties",
            "/android/gradle/wrapper/gradle-wrapper.properties",
        ),
        File::new(Scope::Copy, ".gitignore", "/android/.gitignore"),
        File::new(Scope::Default, "build.gradle.kts", "/android/build.gradle.kts.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "/android/CHANGELOG.md.twig"),
        File::new(Scope::Copy, "gradle.properties", "/android/gradle.properties"),
        File::new(Scope::Copy, "gradlew", "/android/gradlew"),
        File::new(Scope::Copy, "gradlew.bat", "/android/gradlew.bat"),
        File::new(Scope::Default, "LICENSE.md", "/android/LICENSE.md.twig"),
        File::new(Scope::Default, "README.md", "/android/README.md.twig"),
        File::new(Scope::Copy, "settings.gradle.kts", "/android/settings.gradle.kts"),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Client.kt",
            "/android/library/src/main/java/io/package/Client.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Permission.kt",
            "/android/library/src/main/java/io/package/Permission.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Role.kt",
            "/android/library/src/main/java/io/package/Role.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/ID.kt",
            "/android/library/src/main/java/io/package/ID.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Channel.kt",
            "/android/library/src/main/java/io/package/Channel.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Topic.kt",
            "/android/library/src/main/java/io/package/Topic.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Query.kt",
            "/android/library/src/main/java/io/package/Query.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/QueryTest.kt",
            "/kotlin/src/test/kotlin/io/appwrite/QueryTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Operator.kt",
            "/android/library/src/main/java/io/package/Operator.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/exceptions/{{spec.info.title | caseUcfirst}}Exception.kt",
            "/android/library/src/main/java/io/package/exceptions/Exception.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/JsonExtensions.kt",
            "/android/library/src/main/java/io/package/extensions/JsonExtensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/JsonRequestBodyTest.kt",
            "/android/library/src/test/java/io/package/JsonRequestBodyTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/JsonCastTest.kt",
            "/android/library/src/test/java/io/package/JsonCastTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/TopicTest.kt",
            "/android/library/src/test/java/io/package/TopicTest.kt.twig",
        ),
        File {
            requires: Some("analytics"),
            ..File::new(
                Scope::Default,
                "/library/src/test/java/{{ sdk.namespace | caseSlash }}/TrackingTest.kt",
                "/android/library/src/test/java/io/package/TrackingTest.kt.twig",
            )
        },
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/services/PushNotificationOpenedTest.kt",
            "/android/library/src/test/java/io/package/services/PushNotificationOpenedTest.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/test/java/{{ sdk.namespace | caseSlash }}/ClientJavaInteropTest.java",
            "/android/library/src/test/java/io/package/ClientJavaInteropTest.java.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/TypeExtensions.kt",
            "/android/library/src/main/java/io/package/extensions/TypeExtensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/CollectionExtensions.kt",
            "/android/library/src/main/java/io/package/extensions/CollectionExtensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/InputFile.kt",
            "/android/library/src/main/java/io/package/models/InputFile.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/RealtimeModels.kt",
            "/android/library/src/main/java/io/package/models/RealtimeModels.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/UploadProgress.kt",
            "/android/library/src/main/java/io/package/models/UploadProgress.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/StreamEvent.kt",
            "/kotlin/src/main/kotlin/io/appwrite/models/StreamEvent.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/WebAuthComponent.kt",
            "/android/library/src/main/java/io/package/WebAuthComponent.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/KeepAliveService.kt",
            "/android/library/src/main/java/io/package/KeepAliveService.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/views/CallbackActivity.kt",
            "/android/library/src/main/java/io/package/views/CallbackActivity.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Service.kt",
            "/android/library/src/main/java/io/package/Service.kt.twig",
        ),
        File {
            requires: Some("analytics"),
            ..File::new(
                Scope::Default,
                "/library/src/main/java/{{ sdk.namespace | caseSlash }}/Tracking.kt",
                "/android/library/src/main/java/io/package/Tracking.kt.twig",
            )
        },
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/Realtime.kt",
            "/android/library/src/main/java/io/package/services/Realtime.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/Push.kt",
            "/android/library/src/main/java/io/package/services/Push.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushCore.kt",
            "/android/library/src/main/java/io/package/services/PushCore.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushService.kt",
            "/android/library/src/main/java/io/package/services/PushService.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushBackground.kt",
            "/android/library/src/main/java/io/package/services/PushBackground.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushReceiver.kt",
            "/android/library/src/main/java/io/package/services/PushReceiver.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushOpenActivity.kt",
            "/android/library/src/main/java/io/package/services/PushOpenActivity.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushWakeups.kt",
            "/android/library/src/main/java/io/package/services/PushWakeups.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/Extensions.kt",
            "/android/library/src/main/java/io/package/cookies/Extensions.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/coroutines/Callback.kt",
            "/android/library/src/main/java/io/package/coroutines/Callback.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/stores/InMemoryCookieStore.kt",
            "/android/library/src/main/java/io/package/cookies/stores/InMemoryCookieStore.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/stores/SharedPreferencesCookieStore.kt",
            "/android/library/src/main/java/io/package/cookies/stores/SharedPreferencesCookieStore.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/InternalCookie.kt",
            "/android/library/src/main/java/io/package/cookies/InternalCookie.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/ListenableCookieJar.kt",
            "/android/library/src/main/java/io/package/cookies/ListenableCookieJar.kt.twig",
        ),
        File::new(
            Scope::Service,
            "/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/{{service.name | caseUcfirst}}.kt",
            "/android/library/src/main/java/io/package/services/Service.kt.twig",
        ),
        File::new(Scope::Copy, "/library/consumer-rules.pro", "/android/push/consumer-rules.pro"),
        File::new(
            Scope::Default,
            "/library/src/main/AndroidManifest.xml",
            "/android/library/src/main/AndroidManifest.xml.twig",
        ),
        File::new(Scope::Default, "/library/build.gradle.kts", "/android/library/build.gradle.kts.twig"),
        File::new(Scope::Copy, "/library/.gitignore", "/android/library/.gitignore"),
        File::new(
            Scope::Definition,
            "library/src/main/java/{{ sdk.namespace | caseSlash }}/models/{{ definitionName | caseUcfirst }}.kt",
            "/android/library/src/main/java/io/package/models/Model.kt.twig",
        ),
        File::new(
            Scope::RequestModel,
            "library/src/main/java/{{ sdk.namespace | caseSlash }}/models/{{ requestModelName | caseUcfirst }}.kt",
            "/android/library/src/main/java/io/package/models/RequestModel.kt.twig",
        ),
        File::new(
            Scope::Enum,
            "library/src/main/java/{{ sdk.namespace | caseSlash }}/enums/{{ enum.title | caseUcfirst }}.kt",
            "/android/library/src/main/java/io/package/enums/Enum.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/MainActivity.kt",
            "/android/example/src/main/java/io/package/android/MainActivity.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/ui/accounts/AccountsFragment.kt",
            "/android/example/src/main/java/io/package/android/ui/accounts/AccountsFragment.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/ui/accounts/AccountsViewModel.kt",
            "/android/example/src/main/java/io/package/android/ui/accounts/AccountsViewModel.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/utils/Client.kt",
            "/android/example/src/main/java/io/package/android/utils/Client.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/utils/Event.kt",
            "/android/example/src/main/java/io/package/android/utils/Event.kt.twig",
        ),
        File::new(
            Scope::Default,
            "/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/services/MessagingService.kt",
            "/android/example/src/main/java/io/package/android/services/MessagingService.kt.twig",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/drawable/ic_launcher_background.xml",
            "/android/example/src/main/res/drawable/ic_launcher_background.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/drawable/ic_launcher_foreground.xml",
            "/android/example/src/main/res/drawable/ic_launcher_foreground.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/layout/activity_main.xml",
            "/android/example/src/main/res/layout/activity_main.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/layout/fragment_account.xml",
            "/android/example/src/main/res/layout/fragment_account.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml",
            "/android/example/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/mipmap-anydpi-v26/ic_launcher.xml",
            "/android/example/src/main/res/mipmap-anydpi-v26/ic_launcher.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/values/colors.xml",
            "/android/example/src/main/res/values/colors.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/values/strings.xml",
            "/android/example/src/main/res/values/strings.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/res/values/themes.xml",
            "/android/example/src/main/res/values/themes.xml",
        ),
        File::new(
            Scope::Copy,
            "/example/src/main/AndroidManifest.xml",
            "/android/example/src/main/AndroidManifest.xml",
        ),
        File::new(Scope::Default, "/example/build.gradle.kts", "/android/example/build.gradle.kts.twig"),
        File::new(Scope::Copy, "/example/.gitignore", "/android/example/.gitignore"),
    ]
}
