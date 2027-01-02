use crate::{File, Scope};

/// The files of the SDK for servers.
pub fn swift() -> Vec<File> {
    vec![
        File::new(Scope::Default, "README.md", "swift/README.md.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "swift/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "swift/LICENSE.twig"),
        File::new(Scope::Copy, ".swift-format", "swift/.swift-format"),
        File::new(Scope::Default, "Package.swift", "swift/Package.swift.twig"),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "swift/docs/example.md.twig",
        ),
        File::new(
            Scope::Default,
            "/Tests/{{ spec.info.title | caseUcfirst}}Tests/Tests.swift",
            "swift/Tests/Tests.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Client.swift",
            "swift/Sources/Client.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/{{ spec.info.title | caseUcfirst}}Error.swift",
            "/swift/Sources/Models/Error.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/InputFile.swift",
            "swift/Sources/Models/InputFile.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Permission.swift",
            "swift/Sources/Permission.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Role.swift",
            "swift/Sources/Role.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/ID.swift",
            "swift/Sources/ID.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Topic.swift",
            "swift/Sources/Topic.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Query.swift",
            "swift/Sources/Query.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Query/Builder.swift",
            "swift/Sources/Query/Builder.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Operator.swift",
            "swift/Sources/Operator.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/UploadProgress.swift",
            "swift/Sources/Models/UploadProgress.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/EventStream.swift",
            "swift/Sources/EventStream.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/StreamEvent.swift",
            "swift/Sources/Models/StreamEvent.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/JSONCodable/Codable+JSON.swift",
            "swift/Sources/JSONCodable/Codable+JSON.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/Cookie+Codable.swift",
            "swift/Sources/Extensions/Cookie+Codable.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/HTTPClientRequest+Cookies.swift",
            "swift/Sources/Extensions/HTTPClientRequest+Cookies.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/String+MimeTypes.swift",
            "swift/Sources/Extensions/String+MimeTypes.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/StreamingDelegate.swift",
            "swift/Sources/StreamingDelegate.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/Service.swift",
            "swift/Sources/Service.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/iOS/IOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/iOS/IOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/iOS/UIDevice+ModelName.swift",
            "swift/Sources/DeviceInfo/iOS/UIDevice+ModelName.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/Linux/LinuxDeviceInfo.swift",
            "swift/Sources/DeviceInfo/Linux/LinuxDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/macOS/MacOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/macOS/MacOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/watchOS/WatchOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/watchOS/WatchOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/watchOS/WKInterfaceDevice+ModelName.swift",
            "swift/Sources/DeviceInfo/watchOS/WKInterfaceDevice+ModelName.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/macOS/CwlSysCtl.swift",
            "swift/Sources/DeviceInfo/macOS/CwlSysCtl.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/Windows/WindowsDeviceInfo.swift",
            "swift/Sources/DeviceInfo/Windows/WindowsDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/OSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/OSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Apple/PackageInfo+Apple.swift",
            "swift/Sources/PackageInfo/Apple/PackageInfo+Apple.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Linux/PackageInfo+Linux.swift",
            "swift/Sources/PackageInfo/Linux/PackageInfo+Linux.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Windows/PackageInfo+Windows.swift",
            "swift/Sources/PackageInfo/Windows/PackageInfo+Windows.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/OSPackageInfo.swift",
            "swift/Sources/PackageInfo/OSPackageInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/PackageInfo.swift",
            "swift/Sources/PackageInfo/PackageInfo.swift",
        ),
        File::new(
            Scope::Service,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/{{service.name | caseUcfirst}}.swift",
            "swift/Sources/Services/Service.swift.twig",
        ),
        File::new(
            Scope::Definition,
            "/Sources/{{ spec.info.title | caseUcfirst}}Models/{{ definitionName | caseUcfirst }}.swift",
            "/swift/Sources/Models/Model.swift.twig",
        ),
        File::new(
            Scope::RequestModel,
            "/Sources/{{ spec.info.title | caseUcfirst}}Models/{{ requestModelName | caseUcfirst }}.swift",
            "/swift/Sources/Models/RequestModel.swift.twig",
        ),
        File::new(
            Scope::Enum,
            "/Sources/{{ spec.info.title | caseUcfirst}}Enums/{{ enum.title | caseUcfirst }}.swift",
            "/swift/Sources/Enums/Enum.swift.twig",
        ),
    ]
}

/// The files of the SDK for Apple platforms, with its example apps.
pub fn apple() -> Vec<File> {
    vec![
        File::new(Scope::Default, "README.md", "swift/README.md.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "swift/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "swift/LICENSE.twig"),
        File::new(Scope::Copy, ".swift-format", "swift/.swift-format"),
        File::new(Scope::Default, "Package.swift", "apple/Package.swift.twig"),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "swift/docs/example.md.twig",
        ),
        File::new(
            Scope::Default,
            "/Tests/{{ spec.info.title | caseUcfirst}}Tests/Tests.swift",
            "swift/Tests/Tests.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Tests/{{ spec.info.title | caseUcfirst}}Tests/PushTests.swift",
            "apple/Tests/PushTests.swift.twig",
        ),
        File {
            requires: Some("analytics"),
            ..File::new(
                Scope::Default,
                "/Tests/{{ spec.info.title | caseUcfirst}}Tests/TrackingTests.swift",
                "apple/Tests/TrackingTests.swift.twig",
            )
        },
        File::new(
            Scope::Default,
            "/Tests/{{ spec.info.title | caseUcfirst}}Tests/MessageHandlerTests.swift",
            "apple/Tests/MessageHandlerTests.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Tests/{{ spec.info.title | caseUcfirst}}Tests/WebAuthComponentTests.swift",
            "apple/Tests/WebAuthComponentTests.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/{{ spec.info.title | caseUcfirst}}Error.swift",
            "/swift/Sources/Models/Error.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/InputFile.swift",
            "swift/Sources/Models/InputFile.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Permission.swift",
            "swift/Sources/Permission.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Role.swift",
            "swift/Sources/Role.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/ID.swift",
            "swift/Sources/ID.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Topic.swift",
            "swift/Sources/Topic.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Channel.swift",
            "apple/Sources/Channel.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Query.swift",
            "swift/Sources/Query.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Query/Builder.swift",
            "swift/Sources/Query/Builder.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Operator.swift",
            "swift/Sources/Operator.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/UploadProgress.swift",
            "swift/Sources/Models/UploadProgress.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/EventStream.swift",
            "swift/Sources/EventStream.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/StreamEvent.swift",
            "swift/Sources/Models/StreamEvent.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/JSONCodable/Codable+JSON.swift",
            "swift/Sources/JSONCodable/Codable+JSON.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/Cookie+Codable.swift",
            "swift/Sources/Extensions/Cookie+Codable.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/HTTPClientRequest+Cookies.swift",
            "swift/Sources/Extensions/HTTPClientRequest+Cookies.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Extensions/String+MimeTypes.swift",
            "swift/Sources/Extensions/String+MimeTypes.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/StreamingDelegate.swift",
            "swift/Sources/StreamingDelegate.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/Service.swift",
            "swift/Sources/Service.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/iOS/IOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/iOS/IOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/iOS/UIDevice+ModelName.swift",
            "swift/Sources/DeviceInfo/iOS/UIDevice+ModelName.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/Linux/LinuxDeviceInfo.swift",
            "swift/Sources/DeviceInfo/Linux/LinuxDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/macOS/MacOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/macOS/MacOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/watchOS/WatchOSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/watchOS/WatchOSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/watchOS/WKInterfaceDevice+ModelName.swift",
            "swift/Sources/DeviceInfo/watchOS/WKInterfaceDevice+ModelName.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/macOS/CwlSysCtl.swift",
            "swift/Sources/DeviceInfo/macOS/CwlSysCtl.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/Windows/WindowsDeviceInfo.swift",
            "swift/Sources/DeviceInfo/Windows/WindowsDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/DeviceInfo/OSDeviceInfo.swift",
            "swift/Sources/DeviceInfo/OSDeviceInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Apple/PackageInfo+Apple.swift",
            "swift/Sources/PackageInfo/Apple/PackageInfo+Apple.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Linux/PackageInfo+Linux.swift",
            "swift/Sources/PackageInfo/Linux/PackageInfo+Linux.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/Windows/PackageInfo+Windows.swift",
            "swift/Sources/PackageInfo/Windows/PackageInfo+Windows.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/OSPackageInfo.swift",
            "swift/Sources/PackageInfo/OSPackageInfo.swift",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/PackageInfo/PackageInfo.swift",
            "swift/Sources/PackageInfo/PackageInfo.swift",
        ),
        File::new(
            Scope::Service,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/{{service.name | caseUcfirst}}.swift",
            "apple/Sources/Services/Service.swift.twig",
        ),
        File::new(
            Scope::Definition,
            "/Sources/{{ spec.info.title | caseUcfirst}}Models/{{ definitionName | caseUcfirst }}.swift",
            "/swift/Sources/Models/Model.swift.twig",
        ),
        File::new(
            Scope::RequestModel,
            "/Sources/{{ spec.info.title | caseUcfirst}}Models/{{ requestModelName | caseUcfirst }}.swift",
            "/swift/Sources/Models/RequestModel.swift.twig",
        ),
        File::new(
            Scope::Enum,
            "/Sources/{{ spec.info.title | caseUcfirst}}Enums/{{ enum.title | caseUcfirst }}.swift",
            "/swift/Sources/Enums/Enum.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Client.swift",
            "/apple/Sources/Client.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/OAuth/WebAuthComponent.swift",
            "/swift/Sources/OAuth/WebAuthComponent.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/OAuth/View+OAuth.swift",
            "/swift/Sources/OAuth/View+OAuth.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Models/RealtimeModels.swift",
            "/swift/Sources/Models/RealtimeModels.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/Realtime.swift",
            "/apple/Sources/Services/Realtime.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/Push.swift",
            "/apple/Sources/Services/Push.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/Services/PushServiceExtension.swift",
            "/apple/Sources/Services/PushServiceExtension.swift.twig",
        ),
        File {
            requires: Some("analytics"),
            ..File::new(
                Scope::Default,
                "/Sources/{{ spec.info.title | caseUcfirst}}/Tracking.swift",
                "/apple/Sources/Tracking.swift.twig",
            )
        },
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/WebSockets/HTTPHandler.swift",
            "/swift/Sources/WebSockets/HTTPHandler.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/WebSockets/MessageHandler.swift",
            "/swift/Sources/WebSockets/MessageHandler.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/WebSockets/WebSocketClient.swift",
            "/swift/Sources/WebSockets/WebSocketClient.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/WebSockets/WebSocketClientDelegate.swift",
            "/swift/Sources/WebSockets/WebSocketClientDelegate.swift.twig",
        ),
        File::new(
            Scope::Default,
            "/Sources/{{ spec.info.title | caseUcfirst}}/WebSockets/WebSocketClientError.swift",
            "/swift/Sources/WebSockets/WebSocketClientError.swift.twig",
        ),
        File::new(Scope::Default, "/example-swiftui/iOS/Info.plist", "/swift/example-swiftui/iOS/Info.plist"),
        File::new(
            Scope::Default,
            "/example-swiftui/iOS/ImagePicker+iOS.swift",
            "/swift/example-swiftui/iOS/ImagePicker+iOS.swift",
        ),
        File::new(Scope::Default, "/example-swiftui/iOS/Keyboard.swift", "/swift/example-swiftui/iOS/Keyboard.swift"),
        File::new(
            Scope::Default,
            "/example-swiftui/macOS/ImagePicker+macOS.swift",
            "/swift/example-swiftui/macOS/ImagePicker+macOS.swift",
        ),
        File::new(Scope::Default, "/example-swiftui/macOS/Info.plist", "/swift/example-swiftui/macOS/Info.plist"),
        File::new(
            Scope::Default,
            "/example-swiftui/macOS/macOS.entitlements",
            "/swift/example-swiftui/macOS/macOS.entitlements",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/Assets.xcassets/AccentColor.colorset/Contents.json",
            "/swift/example-swiftui/Shared/Assets.xcassets/AccentColor.colorset/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/Assets.xcassets/AppIcon.appiconset/Contents.json",
            "/swift/example-swiftui/Shared/Assets.xcassets/AppIcon.appiconset/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/Assets.xcassets/Contents.json",
            "/swift/example-swiftui/Shared/Assets.xcassets/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/Image/OSImage.swift",
            "/swift/example-swiftui/Shared/Image/OSImage.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/ExampleApp.swift",
            "/swift/example-swiftui/Shared/ExampleApp.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/ExampleView.swift",
            "/swift/example-swiftui/Shared/ExampleView.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/ExampleViewModel.swift",
            "/swift/example-swiftui/Shared/ExampleViewModel.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Shared/ImagePicker.swift",
            "/swift/example-swiftui/Shared/ImagePicker.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/project.xcworkspace/xcshareddata/IDEWorkspaceChecks.plist",
            "/swift/example-swiftui/Example.xcodeproj/project.xcworkspace/xcshareddata/IDEWorkspaceChecks.plist",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
            "/swift/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (iOS).xcscheme",
            "/swift/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (iOS).xcscheme",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (macOS).xcscheme",
            "/swift/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (macOS).xcscheme",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (tvOS).xcscheme",
            "/swift/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (tvOS).xcscheme",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (watchOS).xcscheme",
            "/swift/example-swiftui/Example.xcodeproj/xcshareddata/xcschemes/test (watchOS).xcscheme",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/project.pbxproj",
            "/swift/example-swiftui/Example.xcodeproj/project.pbxproj",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Example.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
            "/swift/example-swiftui/Example.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Tests iOS/Info.plist",
            "/swift/example-swiftui/Tests iOS/Info.plist",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Tests iOS/Tests_iOS.swift",
            "/swift/example-swiftui/Tests iOS/Tests_iOS.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Tests macOS/Info.plist",
            "/swift/example-swiftui/Tests macOS/Info.plist",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/Tests macOS/Tests_macOS.swift",
            "/swift/example-swiftui/Tests macOS/Tests_macOS.swift",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/test (iOS).entitlements",
            "/swift/example-swiftui/test (iOS).entitlements",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/test (tvOS).entitlements",
            "/swift/example-swiftui/test (tvOS).entitlements",
        ),
        File::new(
            Scope::Default,
            "/example-swiftui/test (watchOS).entitlements",
            "/swift/example-swiftui/test (watchOS).entitlements",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Assets.xcassets/AccentColor.colorset/Contents.json",
            "/swift/example-uikit/UIKitExample/Assets.xcassets/AccentColor.colorset/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Assets.xcassets/AppIcon.appiconset/Contents.json",
            "/swift/example-uikit/UIKitExample/Assets.xcassets/AppIcon.appiconset/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Assets.xcassets/Contents.json",
            "/swift/example-uikit/UIKitExample/Assets.xcassets/Contents.json",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Base.lproj/LaunchScreen.storyboard",
            "/swift/example-uikit/UIKitExample/Base.lproj/LaunchScreen.storyboard",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Base.lproj/Main.storyboard",
            "/swift/example-uikit/UIKitExample/Base.lproj/Main.storyboard",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/AppDelegate.swift",
            "/swift/example-uikit/UIKitExample/AppDelegate.swift",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/ImagePicker.swift",
            "/swift/example-uikit/UIKitExample/ImagePicker.swift",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/Info.plist",
            "/swift/example-uikit/UIKitExample/Info.plist",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/SceneDelegate.swift",
            "/swift/example-uikit/UIKitExample/SceneDelegate.swift",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample/ViewController.swift",
            "/swift/example-uikit/UIKitExample/ViewController.swift",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
            "/swift/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/IDEWorkspaceChecks.plist",
            "/swift/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/xcshareddata/IDEWorkspaceChecks.plist",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample.xcodeproj/project.pbxproj",
            "/swift/example-uikit/UIKitExample.xcodeproj/project.pbxproj",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
            "/swift/example-uikit/UIKitExample.xcodeproj/project.xcworkspace/contents.xcworkspacedata",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExampleTests/Info.plist",
            "/swift/example-uikit/UIKitExampleTests/Info.plist",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExampleTests/UIKitExampleTests.swift",
            "/swift/example-uikit/UIKitExampleTests/UIKitExampleTests.swift",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExampleUITests/Info.plist",
            "/swift/example-uikit/UIKitExampleUITests/Info.plist",
        ),
        File::new(
            Scope::Default,
            "/example-uikit/UIKitExampleUITests/UIKitExampleUITests.swift",
            "/swift/example-uikit/UIKitExampleUITests/UIKitExampleUITests.swift",
        ),
    ]
}
