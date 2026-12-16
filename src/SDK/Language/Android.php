<?php

declare(strict_types=1);

namespace Appwrite\SDK\Language;

use Override;

class Android extends Kotlin
{
    #[Override]
    public function getName(): string
    {
        return 'Android';
    }

    #[Override]
    public function getFiles(): array
    {
        return [
            // Config for root project
            [
                'scope'         => 'copy',
                'destination'   => '.editorconfig',
                'template'      => '/kotlin/.editorconfig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '.github/workflows/publish.yml',
                'template'      => '/android/.github/workflows/publish.yml',
            ],
            [
                'scope'         => 'method',
                'destination'   => 'docs/examples/kotlin/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md',
                'template'      => '/android/docs/kotlin/example.md.twig',
            ],
            [
                'scope'         => 'method',
                'destination'   => 'docs/examples/java/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md',
                'template'      => '/android/docs/java/example.md.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'gradle/wrapper/gradle-wrapper.jar',
                'template'      => 'android/gradle/wrapper/gradle-wrapper.jar',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'gradle/wrapper/gradle-wrapper.properties',
                'template'      => '/android/gradle/wrapper/gradle-wrapper.properties',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '.gitignore',
                'template'      => '/android/.gitignore',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'build.gradle.kts',
                'template'      => '/android/build.gradle.kts.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'CHANGELOG.md',
                'template'      => '/android/CHANGELOG.md.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'gradle.properties',
                'template'      => '/android/gradle.properties',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'gradlew',
                'template'      => '/android/gradlew',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'gradlew.bat',
                'template'      => '/android/gradlew.bat',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'LICENSE.md',
                'template'      => '/android/LICENSE.md.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'README.md',
                'template'      => '/android/README.md.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => 'settings.gradle.kts',
                'template'      => '/android/settings.gradle.kts',
            ],
            // Config for project :library
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Client.kt',
                'template'      => '/android/library/src/main/java/io/package/Client.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Permission.kt',
                'template'      => '/android/library/src/main/java/io/package/Permission.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Role.kt',
                'template'      => '/android/library/src/main/java/io/package/Role.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/ID.kt',
                'template'      => '/android/library/src/main/java/io/package/ID.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Channel.kt',
                'template'      => '/android/library/src/main/java/io/package/Channel.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Topic.kt',
                'template'      => '/android/library/src/main/java/io/package/Topic.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Query.kt',
                'template'      => '/android/library/src/main/java/io/package/Query.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/QueryTest.kt',
                'template'      => '/kotlin/src/test/kotlin/io/appwrite/QueryTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Operator.kt',
                'template'      => '/android/library/src/main/java/io/package/Operator.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/exceptions/{{spec.info.title | caseUcfirst}}Exception.kt',
                'template'      => '/android/library/src/main/java/io/package/exceptions/Exception.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/JsonExtensions.kt',
                'template'      => '/android/library/src/main/java/io/package/extensions/JsonExtensions.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/JsonRequestBodyTest.kt',
                'template'      => '/android/library/src/test/java/io/package/JsonRequestBodyTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/JsonCastTest.kt',
                'template'      => '/android/library/src/test/java/io/package/JsonCastTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/TopicTest.kt',
                'template'      => '/android/library/src/test/java/io/package/TopicTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/TrackingTest.kt',
                'requires'      => 'analytics',
                'template'      => '/android/library/src/test/java/io/package/TrackingTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/services/PushNotificationOpenedTest.kt',
                'template'      => '/android/library/src/test/java/io/package/services/PushNotificationOpenedTest.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/test/java/{{ sdk.namespace | caseSlash }}/ClientJavaInteropTest.java',
                'template'      => '/android/library/src/test/java/io/package/ClientJavaInteropTest.java.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/TypeExtensions.kt',
                'template'      => '/android/library/src/main/java/io/package/extensions/TypeExtensions.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/extensions/CollectionExtensions.kt',
                'template'      => '/android/library/src/main/java/io/package/extensions/CollectionExtensions.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/InputFile.kt',
                'template'      => '/android/library/src/main/java/io/package/models/InputFile.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/RealtimeModels.kt',
                'template'      => '/android/library/src/main/java/io/package/models/RealtimeModels.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/UploadProgress.kt',
                'template'      => '/android/library/src/main/java/io/package/models/UploadProgress.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/models/StreamEvent.kt',
                'template'      => '/kotlin/src/main/kotlin/io/appwrite/models/StreamEvent.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/WebAuthComponent.kt',
                'template'      => '/android/library/src/main/java/io/package/WebAuthComponent.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/KeepAliveService.kt',
                'template'      => '/android/library/src/main/java/io/package/KeepAliveService.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/views/CallbackActivity.kt',
                'template'      => '/android/library/src/main/java/io/package/views/CallbackActivity.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Service.kt',
                'template'      => '/android/library/src/main/java/io/package/Service.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/Tracking.kt',
                'requires'      => 'analytics',
                'template'      => '/android/library/src/main/java/io/package/Tracking.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/Realtime.kt',
                'template'      => '/android/library/src/main/java/io/package/services/Realtime.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/Push.kt',
                'template'      => '/android/library/src/main/java/io/package/services/Push.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushCore.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushCore.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushService.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushService.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushBackground.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushBackground.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushReceiver.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushReceiver.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushOpenActivity.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushOpenActivity.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/PushWakeups.kt',
                'template'      => '/android/library/src/main/java/io/package/services/PushWakeups.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/Extensions.kt',
                'template'      => '/android/library/src/main/java/io/package/cookies/Extensions.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/coroutines/Callback.kt',
                'template'      => '/android/library/src/main/java/io/package/coroutines/Callback.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/stores/InMemoryCookieStore.kt',
                'template'      => '/android/library/src/main/java/io/package/cookies/stores/InMemoryCookieStore.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/stores/SharedPreferencesCookieStore.kt',
                'template'      => '/android/library/src/main/java/io/package/cookies/stores/SharedPreferencesCookieStore.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/InternalCookie.kt',
                'template'      => '/android/library/src/main/java/io/package/cookies/InternalCookie.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/cookies/ListenableCookieJar.kt',
                'template'      => '/android/library/src/main/java/io/package/cookies/ListenableCookieJar.kt.twig',
            ],
            [
                'scope'         => 'service',
                'destination'   => '/library/src/main/java/{{ sdk.namespace | caseSlash }}/services/{{service.name | caseUcfirst}}.kt',
                'template'      => '/android/library/src/main/java/io/package/services/Service.kt.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/library/consumer-rules.pro',
                'template'      => '/android/push/consumer-rules.pro',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/src/main/AndroidManifest.xml',
                'template'      => '/android/library/src/main/AndroidManifest.xml.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/library/build.gradle.kts',
                'template'      => '/android/library/build.gradle.kts.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/library/.gitignore',
                'template'      => '/android/library/.gitignore',
            ],
            [
                'scope'         => 'definition',
                'destination'   => 'library/src/main/java/{{ sdk.namespace | caseSlash }}/models/{{ definitionName | caseUcfirst }}.kt',
                'template'      => '/android/library/src/main/java/io/package/models/Model.kt.twig',
            ],
            [
                'scope'         => 'requestModel',
                'destination'   => 'library/src/main/java/{{ sdk.namespace | caseSlash }}/models/{{ requestModelName | caseUcfirst }}.kt',
                'template'      => '/android/library/src/main/java/io/package/models/RequestModel.kt.twig',
            ],
            [
                'scope'         => 'enum',
                'destination'   => 'library/src/main/java/{{ sdk.namespace | caseSlash }}/enums/{{ enum.title | caseUcfirst }}.kt',
                'template'      => '/android/library/src/main/java/io/package/enums/Enum.kt.twig',
            ],
            // Config for project :example
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/MainActivity.kt',
                'template'      => '/android/example/src/main/java/io/package/android/MainActivity.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/ui/accounts/AccountsFragment.kt',
                'template'      => '/android/example/src/main/java/io/package/android/ui/accounts/AccountsFragment.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/ui/accounts/AccountsViewModel.kt',
                'template'      => '/android/example/src/main/java/io/package/android/ui/accounts/AccountsViewModel.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/utils/Client.kt',
                'template'      => '/android/example/src/main/java/io/package/android/utils/Client.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/utils/Event.kt',
                'template'      => '/android/example/src/main/java/io/package/android/utils/Event.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/src/main/java/{{ sdk.namespace | caseSlash }}/android/services/MessagingService.kt',
                'template'      => '/android/example/src/main/java/io/package/android/services/MessagingService.kt.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/drawable/ic_launcher_background.xml',
                'template'      => '/android/example/src/main/res/drawable/ic_launcher_background.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/drawable/ic_launcher_foreground.xml',
                'template'      => '/android/example/src/main/res/drawable/ic_launcher_foreground.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/layout/activity_main.xml',
                'template'      => '/android/example/src/main/res/layout/activity_main.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/layout/fragment_account.xml',
                'template'      => '/android/example/src/main/res/layout/fragment_account.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml',
                'template'      => '/android/example/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/mipmap-anydpi-v26/ic_launcher.xml',
                'template'      => '/android/example/src/main/res/mipmap-anydpi-v26/ic_launcher.xml'
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/values/colors.xml',
                'template'      => '/android/example/src/main/res/values/colors.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/values/strings.xml',
                'template'      => '/android/example/src/main/res/values/strings.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/res/values/themes.xml',
                'template'      => '/android/example/src/main/res/values/themes.xml',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/src/main/AndroidManifest.xml',
                'template'      => '/android/example/src/main/AndroidManifest.xml',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/build.gradle.kts',
                'template'      => '/android/example/build.gradle.kts.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/example/.gitignore',
                'template'      => '/android/example/.gitignore',
            ],
        ];
    }
}
