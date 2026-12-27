<?php

declare(strict_types=1);

namespace Appwrite\SDK\Language;

use Override;

class Flutter extends Dart
{
    /**
     * @var array
     */
    #[Override]
    protected $params = [
        'packageName' => 'packageName',
    ];

    #[Override]
    public function getName(): string
    {
        return 'Flutter';
    }

    #[Override]
    public function getFiles(): array
    {
        return [
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/response.dart',
                'template'      => 'dart/lib/src/response.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/stream_event.dart',
                'template'      => 'dart/lib/src/stream_event.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/service.dart',
                'template'      => 'dart/lib/src/service.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/models/model.dart',
                'template'      => 'dart/lib/src/models/model_base.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/enums.dart',
                'template'      => 'dart/lib/src/enums.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/exception.dart',
                'template'      => 'dart/lib/src/exception.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/upload_progress.dart',
                'template'      => 'dart/lib/src/upload_progress.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/models.dart',
                'template'      => 'dart/lib/models.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/enums.dart',
                'template'      => 'dart/lib/enums.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/exception.dart',
                'template'      => 'flutter/lib/exception.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/permission.dart',
                'template'      => 'dart/lib/permission.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/role.dart',
                'template'      => 'dart/lib/role.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/id.dart',
                'template'      => 'dart/lib/id.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/topic.dart',
                'template'      => 'dart/lib/topic.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/channel.dart',
                'template'      => 'flutter/lib/channel.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/query.dart',
                'template'      => 'dart/lib/query.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/query/builder.dart',
                'template'      => 'dart/lib/query/builder.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/operator.dart',
                'template'      => 'dart/lib/operator.dart.twig',
            ],
            [
                'scope'         => 'definition',
                'destination'   => '/lib/src/models/{{definitionName | caseSnake }}.dart',
                'template'      => 'dart/lib/src/models/model.dart.twig',
            ],
            [
                'scope'         => 'requestModel',
                'destination'   => '/lib/src/models/{{requestModelName | caseSnake }}.dart',
                'template'      => 'dart/lib/src/models/request_model.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'lib/src/input_file.dart',
                'template'      => 'dart/lib/src/input_file.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'README.md',
                'template'      => 'flutter/README.md.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/README.md',
                'template'      => 'flutter/example/README.md.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/example/pubspec.yaml',
                'template'      => 'flutter/example/pubspec.yaml.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'CHANGELOG.md',
                'template'      => 'flutter/CHANGELOG.md.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => 'LICENSE',
                'template'      => 'flutter/LICENSE.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client.dart',
                'template'      => 'flutter/lib/src/client.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client_base.dart',
                'template'      => 'flutter/lib/src/client_base.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client_browser.dart',
                'template'      => 'flutter/lib/src/client_browser.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client_io.dart',
                'template'      => 'flutter/lib/src/client_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client_mixin.dart',
                'template'      => 'flutter/lib/src/client_mixin.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/client_stub.dart',
                'template'      => 'flutter/lib/src/client_stub.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt.dart',
                'template'      => 'flutter/lib/src/mqtt.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_io.dart',
                'template'      => 'flutter/lib/src/mqtt_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_browser.dart',
                'template'      => 'flutter/lib/src/mqtt_browser.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_foreground.dart',
                'template'      => 'flutter/lib/src/mqtt_foreground.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_native.dart',
                'template'      => 'flutter/lib/src/mqtt_native.dart.twig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/android/.editorconfig',
                'template'      => '/kotlin/.editorconfig',
            ],
            [
                'scope'         => 'copy',
                'destination'   => '/android/consumer-rules.pro',
                'template'      => '/android/push/consumer-rules.pro',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/build.gradle',
                'template'      => 'flutter/android/build.gradle.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/settings.gradle',
                'template'      => 'flutter/android/settings.gradle.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/AndroidManifest.xml',
                'template'      => 'android/library/src/main/AndroidManifest.xml.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushCore.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushCore.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushBackground.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushBackground.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushWakeups.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushWakeups.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushService.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushService.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushReceiver.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushReceiver.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushOpenActivity.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushOpenActivity.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/services/PushBridge.kt',
                'template'      => 'android/library/src/main/java/io/package/services/PushBridge.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/exceptions/{{ spec.info.title | caseUcfirst }}Exception.kt',
                'template'      => 'android/push/Exception.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/android/src/main/kotlin/io/{{ spec.info.title | caseLower }}/flutter/{{ spec.info.title | caseUcfirst }}PushPlugin.kt',
                'template'      => 'flutter/android/src/main/kotlin/io/package/flutter/PushPlugin.kt.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_message.dart',
                'template'      => 'flutter/lib/src/mqtt_message.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/mqtt_notification.dart',
                'template'      => 'flutter/lib/src/mqtt_notification.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime.dart',
                'template'      => 'flutter/lib/src/realtime.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_base.dart',
                'template'      => 'flutter/lib/src/realtime_base.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_browser.dart',
                'template'      => 'flutter/lib/src/realtime_browser.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_io.dart',
                'template'      => 'flutter/lib/src/realtime_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_mixin.dart',
                'template'      => 'flutter/lib/src/realtime_mixin.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_stub.dart',
                'template'      => 'flutter/lib/src/realtime_stub.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_subscription.dart',
                'template'      => 'flutter/lib/src/realtime_subscription.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_message.dart',
                'template'      => 'flutter/lib/src/realtime_message.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_response.dart',
                'template'      => 'flutter/lib/src/realtime_response.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/realtime_response_connected.dart',
                'template'      => 'flutter/lib/src/realtime_response_connected.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/tracking.dart',
                'requires'      => 'analytics',
                'template'      => 'flutter/lib/src/tracking.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/tracking_observer.dart',
                'requires'      => 'analytics',
                'template'      => 'flutter/lib/src/tracking_observer.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/tracking_install_stub.dart',
                'requires'      => 'analytics',
                'template'      => 'flutter/lib/src/tracking_install_stub.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/tracking_install_io.dart',
                'requires'      => 'analytics',
                'template'      => 'flutter/lib/src/tracking_install_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/cookie_manager.dart',
                'template'      => 'flutter/lib/src/cookie_manager.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/src/interceptor.dart',
                'template'      => 'flutter/lib/src/interceptor.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/{{ language.params.packageName }}.dart',
                'template'      => 'flutter/lib/package.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/client_io.dart',
                'template'      => 'flutter/lib/client_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/client_browser.dart',
                'template'      => 'flutter/lib/client_browser.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/realtime_io.dart',
                'template'      => 'flutter/lib/realtime_io.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/lib/realtime_browser.dart',
                'template'      => 'flutter/lib/realtime_browser.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/pubspec.yaml',
                'template'      => 'flutter/pubspec.yaml.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/analysis_options.yaml',
                'template'      => 'flutter/analysis_options.yaml.twig',
            ],
            [
                'scope'         => 'service',
                'destination'   => '/lib/services/{{service.name | caseSnake}}.dart',
                'template'      => 'flutter/lib/services/service.dart.twig',
            ],
            [
                'scope'         => 'service',
                'destination'   => '/test/services/{{service.name | caseSnake}}_test.dart',
                'template'      => 'flutter/test/services/service_test.dart.twig',
            ],
            [
                'scope'         => 'definition',
                'destination'   => '/test/src/models/{{definitionName | caseSnake }}_test.dart',
                'template'      => 'dart/test/src/models/model_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/id_test.dart',
                'template'      => 'dart/test/id_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/topic_test.dart',
                'template'      => 'dart/test/topic_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/permission_test.dart',
                'template'      => 'dart/test/permission_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/query_test.dart',
                'template'      => 'dart/test/query_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/operator_test.dart',
                'template'      => 'dart/test/operator_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/role_test.dart',
                'template'      => 'dart/test/role_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/channel_test.dart',
                'template'      => 'flutter/test/src/channel_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/client_io_test.dart',
                'template'      => 'flutter/test/src/client_io_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/cookie_manager_test.dart',
                'template'      => 'flutter/test/src/cookie_manager_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/interceptor_test.dart',
                'template'      => 'flutter/test/src/interceptor_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/push_background_status_test.dart',
                'template'      => 'flutter/test/src/push_background_status_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/realtime_response_test.dart',
                'template'      => 'flutter/test/src/realtime_response_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/realtime_response_connected_test.dart',
                'template'      => 'flutter/test/src/realtime_response_connected_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/realtime_subscription_test.dart',
                'template'      => 'flutter/test/src/realtime_subscription_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/mqtt_notification_test.dart',
                'template'      => 'flutter/test/src/mqtt_notification_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/tracking_test.dart',
                'requires'      => 'analytics',
                'template'      => 'flutter/test/src/tracking_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/enums_test.dart',
                'template'      => 'dart/test/src/enums_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/upload_progress_test.dart',
                'template'      => 'dart/test/src/upload_progress_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/input_file_test.dart',
                'template'      => 'dart/test/src/input_file_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/exception_test.dart',
                'template'      => 'dart/test/src/exception_test.dart.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '/test/src/response_test.dart',
                'template'      => 'dart/test/src/response_test.dart.twig',
            ],
            [
                'scope'         => 'method',
                'destination'   => 'docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md',
                'template'      => 'flutter/docs/example.md.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '.github/workflows/publish.yml',
                'template'      => 'flutter/.github/workflows/publish.yml.twig',
            ],
            [
                'scope'         => 'default',
                'destination'   => '.github/workflows/test.yml',
                'template'      => 'flutter/.github/workflows/test.yml',
            ],
            [
                'scope'         => 'enum',
                'destination'   => 'lib/src/enums/{{ enum.title | caseSnake }}.dart',
                'template'      => 'dart/lib/src/enums/enum.dart.twig',
            ],
        ];
    }
}
