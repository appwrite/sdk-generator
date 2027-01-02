use crate::{File, Scope};

/// The templates of what needs the Unity editor or its engine, which the
/// project that runs the tests does without.
const UNTESTED: [&str; 7] = [
    "unity/Assets/Runtime/Utilities/AppwriteUtilities.cs.twig",
    "unity/Assets/Runtime/AppwriteConfig.cs.twig",
    "unity/Assets/Runtime/AppwriteManager.cs.twig",
    "unity/Assets/Editor/Appwrite.Editor.asmdef.twig",
    "unity/Assets/Editor/AppwriteSetupAssistant.cs.twig",
    "unity/Assets/Editor/AppwriteSetupWindow.cs.twig",
    "unity/Assets/Editor/AppwriteAndroidManifestProcessor.cs.twig",
];

/// The files of the SDK for servers.
pub fn server() -> Vec<File> {
    vec![
        File::new(Scope::Default, ".github/workflows/publish.yml", "dotnet/.github/workflows/publish.yml.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "dotnet/CHANGELOG.md.twig"),
        File::new(Scope::Copy, "icon.png", "dotnet/icon.png"),
        File::new(Scope::Default, "LICENSE", "dotnet/LICENSE.twig"),
        File::new(Scope::Default, "README.md", "dotnet/README.md.twig"),
        File::new(Scope::Copy, ".editorconfig", "dotnet/.editorconfig"),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "dotnet/docs/example.md.twig",
        ),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}.sln", "dotnet/Package.sln"),
        File::new(Scope::Default, "Directory.Build.props", "dotnet/Directory.Build.props.twig"),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/{{ spec.info.title | caseUcfirst }}.csproj",
            "dotnet/Package/Package.csproj.twig",
        ),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/Client.cs", "dotnet/Package/Client.cs.twig"),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/{{ spec.info.title | caseUcfirst }}Exception.cs",
            "dotnet/Package/Exception.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/StreamEvent.cs",
            "dotnet/Package/StreamEvent.cs.twig",
        ),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/ID.cs", "dotnet/Package/ID.cs.twig"),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/Topic.cs", "dotnet/Package/Topic.cs.twig"),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Permission.cs",
            "dotnet/Package/Permission.cs.twig",
        ),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/Query.cs", "dotnet/Package/Query.cs.twig"),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Query/Builder.cs",
            "dotnet/Package/Query/Builder.cs.twig",
        ),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/Operator.cs", "dotnet/Package/Operator.cs.twig"),
        File::new(Scope::Default, "{{ spec.info.title | caseUcfirst }}/Role.cs", "dotnet/Package/Role.cs.twig"),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Converters/ValueClassConverter.cs",
            "dotnet/Package/Converters/ValueClassConverter.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Converters/ObjectToInferredTypesConverter.cs",
            "dotnet/Package/Converters/ObjectToInferredTypesConverter.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Extensions/Extensions.cs",
            "dotnet/Package/Extensions/Extensions.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Models/OrderType.cs",
            "dotnet/Package/Models/OrderType.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Models/UploadProgress.cs",
            "dotnet/Package/Models/UploadProgress.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Models/InputFile.cs",
            "dotnet/Package/Models/InputFile.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Services/Service.cs",
            "dotnet/Package/Services/Service.cs.twig",
        ),
        File::new(
            Scope::Service,
            "{{ spec.info.title | caseUcfirst }}/Services/{{service.name | caseUcfirst}}.cs",
            "dotnet/Package/Services/ServiceTemplate.cs.twig",
        ),
        File::new(
            Scope::Definition,
            "{{ spec.info.title | caseUcfirst }}/Models/{{ definitionName | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Models/Model.cs.twig",
        ),
        File::new(
            Scope::RequestModel,
            "{{ spec.info.title | caseUcfirst }}/Models/{{ requestModelName | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Models/RequestModel.cs.twig",
        ),
        File::new(
            Scope::Enum,
            "{{ spec.info.title | caseUcfirst }}/Enums/{{ enum.title | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Enums/Enum.cs.twig",
        ),
        File::new(
            Scope::Default,
            "{{ spec.info.title | caseUcfirst }}/Enums/IEnum.cs",
            "dotnet/Package/Enums/IEnum.cs.twig",
        ),
    ]
}

/// The files of the Unity package, whose root is the `Assets` of a project.
pub fn unity() -> Vec<File> {
    assets()
        .into_iter()
        .map(|file| match file.destination.strip_prefix("Assets/") {
            Some(destination) => File { destination: destination.to_owned(), ..file },
            None => file,
        })
        .collect()
}

/// The files of a Unity project that runs the tests of the package.
pub fn unity_project() -> Vec<File> {
    assets().into_iter().filter(|file| !UNTESTED.contains(&file.template.as_str())).collect()
}

fn assets() -> Vec<File> {
    let mut files = vec![
        File::new(Scope::Copy, ".editorconfig", "dotnet/.editorconfig"),
        File::new(Scope::Default, "CHANGELOG.md", "unity/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "unity/LICENSE.twig"),
        File::new(Scope::Default, "README.md", "unity/README.md.twig"),
        File::new(
            Scope::Method,
            "Assets/docs~/examples/{{service.name | caseLower}}/{{(method | methodName) | caseDash}}.md",
            "unity/docs/example.md.twig",
        ),
        File::new(Scope::Default, "Assets/package.json", "unity/package.json.twig"),
        File::new(
            Scope::Default,
            "Assets/Runtime/{{ spec.info.title | caseUcfirst }}.asmdef",
            "unity/Assets/Runtime/Appwrite.asmdef.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/{{ spec.info.title | caseUcfirst }}.asmdef.meta",
            "unity/Assets/Runtime/Appwrite.asmdef.meta.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/{{ spec.info.title | caseUcfirst }}Config.cs",
            "unity/Assets/Runtime/AppwriteConfig.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/{{ spec.info.title | caseUcfirst }}Manager.cs",
            "unity/Assets/Runtime/AppwriteManager.cs.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Realtime.cs", "unity/Assets/Runtime/Realtime.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Push.cs", "unity/Assets/Runtime/Push.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Channel.cs", "unity/Assets/Runtime/Channel.cs.twig"),
        File::new(
            Scope::Default,
            "Assets/Runtime/Utilities/{{ spec.info.title | caseUcfirst }}Utilities.cs",
            "unity/Assets/Runtime/Utilities/AppwriteUtilities.cs.twig",
        ),
        File::new(Scope::Copy, "Assets/Runtime/Core/csc.rsp", "unity/Assets/Runtime/Core/csc.rsp"),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/{{ spec.info.title | caseUcfirst }}.Core.asmdef",
            "unity/Assets/Runtime/Core/Appwrite.Core.asmdef.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/{{ spec.info.title | caseUcfirst }}.Core.asmdef.meta",
            "unity/Assets/Runtime/Core/Appwrite.Core.asmdef.meta.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Core/Client.cs", "unity/Assets/Runtime/Core/Client.cs.twig"),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/{{ spec.info.title | caseUcfirst }}Exception.cs",
            "dotnet/Package/Exception.cs.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Core/ID.cs", "dotnet/Package/ID.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Topic.cs", "dotnet/Package/Topic.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Permission.cs", "dotnet/Package/Permission.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Query.cs", "dotnet/Package/Query.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Query/Builder.cs", "dotnet/Package/Query/Builder.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Role.cs", "dotnet/Package/Role.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Operator.cs", "dotnet/Package/Operator.cs.twig"),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/CookieContainer.cs",
            "unity/Assets/Runtime/Core/CookieContainer.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/Converters/ValueClassConverter.cs",
            "dotnet/Package/Converters/ValueClassConverter.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/Converters/ObjectToInferredTypesConverter.cs",
            "dotnet/Package/Converters/ObjectToInferredTypesConverter.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/Extensions/Extensions.cs",
            "dotnet/Package/Extensions/Extensions.cs.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Core/Models/OrderType.cs", "dotnet/Package/Models/OrderType.cs.twig"),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/Models/UploadProgress.cs",
            "dotnet/Package/Models/UploadProgress.cs.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Core/Models/InputFile.cs", "dotnet/Package/Models/InputFile.cs.twig"),
        File::new(Scope::Default, "Assets/Runtime/Core/Services/Service.cs", "dotnet/Package/Services/Service.cs.twig"),
        File::new(
            Scope::Service,
            "Assets/Runtime/Core/Services/{{service.name | caseUcfirst}}.cs",
            "unity/Assets/Runtime/Core/Services/ServiceTemplate.cs.twig",
        ),
        File::new(
            Scope::Definition,
            "Assets/Runtime/Core/Models/{{ definitionName | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Models/Model.cs.twig",
        ),
        File::new(
            Scope::RequestModel,
            "Assets/Runtime/Core/Models/{{ requestModelName | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Models/RequestModel.cs.twig",
        ),
        File::new(
            Scope::Enum,
            "Assets/Runtime/Core/Enums/{{ enum.title | caseUcfirst | overrideIdentifier }}.cs",
            "dotnet/Package/Enums/Enum.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Runtime/Core/WebAuthComponent.cs",
            "unity/Assets/Runtime/Core/WebAuthComponent.cs.twig",
        ),
        File::new(Scope::Default, "Assets/Runtime/Core/Enums/IEnum.cs", "dotnet/Package/Enums/IEnum.cs.twig"),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/Microsoft.Bcl.AsyncInterfaces.dll",
            "unity/Assets/Runtime/Core/Plugins/Microsoft.Bcl.AsyncInterfaces.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/Microsoft.Bcl.AsyncInterfaces.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/Microsoft.Bcl.AsyncInterfaces.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.IO.Pipelines.dll",
            "unity/Assets/Runtime/Core/Plugins/System.IO.Pipelines.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.IO.Pipelines.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/System.IO.Pipelines.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Runtime.CompilerServices.Unsafe.dll",
            "unity/Assets/Runtime/Core/Plugins/System.Runtime.CompilerServices.Unsafe.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Runtime.CompilerServices.Unsafe.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/System.Runtime.CompilerServices.Unsafe.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Text.Encodings.Web.dll",
            "unity/Assets/Runtime/Core/Plugins/System.Text.Encodings.Web.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Text.Encodings.Web.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/System.Text.Encodings.Web.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/WebGLCookies.jslib",
            "unity/Assets/Runtime/Core/Plugins/WebGLCookies.jslib",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Text.Json.dll",
            "unity/Assets/Runtime/Core/Plugins/System.Text.Json.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/System.Text.Json.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/System.Text.Json.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/MQTTnet.dll",
            "unity/Assets/Runtime/Core/Plugins/MQTTnet.dll",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/MQTTnet.dll.meta",
            "unity/Assets/Runtime/Core/Plugins/MQTTnet.dll.meta",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/THIRD_PARTY_NOTICES.md",
            "unity/Assets/Runtime/Core/Plugins/THIRD_PARTY_NOTICES.md",
        ),
        File::new(
            Scope::Copy,
            "Assets/Runtime/Core/Plugins/dependencies.lock.json",
            "unity/Assets/Runtime/Core/Plugins/dependencies.lock.json",
        ),
        File::new(
            Scope::Default,
            "Assets/Editor/{{ spec.info.title | caseUcfirst }}.Editor.asmdef",
            "unity/Assets/Editor/Appwrite.Editor.asmdef.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Editor/{{ spec.info.title | caseUcfirst }}.Editor.asmdef.meta",
            "unity/Assets/Editor/Appwrite.Editor.asmdef.meta.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Editor/{{ spec.info.title | caseUcfirst }}SetupAssistant.cs",
            "unity/Assets/Editor/AppwriteSetupAssistant.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Editor/{{ spec.info.title | caseUcfirst }}SetupWindow.cs",
            "unity/Assets/Editor/AppwriteSetupWindow.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Editor/{{ spec.info.title | caseUcfirst }}AndroidManifestProcessor.cs",
            "unity/Assets/Editor/AppwriteAndroidManifestProcessor.cs.twig",
        ),
        File::new(
            Scope::Default,
            "Assets/Samples~/{{ spec.info.title | caseUcfirst }}Example/{{ spec.info.title | caseUcfirst }}Example.cs",
            "unity/Assets/Samples~/AppwriteExample/AppwriteExample.cs.twig",
        ),
        File::new(Scope::Copy, "Packages/manifest.json", "unity/Packages/manifest.json"),
        File::new(Scope::Copy, "Packages/packages-lock.json", "unity/Packages/packages-lock.json"),
        File::new(Scope::Copy, "ProjectSettings/AudioManager.asset", "unity/ProjectSettings/AudioManager.asset"),
        File::new(Scope::Copy, "ProjectSettings/boot.config", "unity/ProjectSettings/boot.config"),
        File::new(
            Scope::Copy,
            "ProjectSettings/ClusterInputManager.asset",
            "unity/ProjectSettings/ClusterInputManager.asset",
        ),
        File::new(Scope::Copy, "ProjectSettings/DynamicsManager.asset", "unity/ProjectSettings/DynamicsManager.asset"),
        File::new(
            Scope::Copy,
            "ProjectSettings/EditorBuildSettings.asset",
            "unity/ProjectSettings/EditorBuildSettings.asset",
        ),
        File::new(Scope::Copy, "ProjectSettings/EditorSettings.asset", "unity/ProjectSettings/EditorSettings.asset"),
        File::new(
            Scope::Copy,
            "ProjectSettings/GraphicsSettings.asset",
            "unity/ProjectSettings/GraphicsSettings.asset",
        ),
        File::new(Scope::Copy, "ProjectSettings/InputManager.asset", "unity/ProjectSettings/InputManager.asset"),
        File::new(Scope::Copy, "ProjectSettings/MemorySettings.asset", "unity/ProjectSettings/MemorySettings.asset"),
        File::new(Scope::Copy, "ProjectSettings/NavMeshAreas.asset", "unity/ProjectSettings/NavMeshAreas.asset"),
        File::new(Scope::Copy, "ProjectSettings/NetworkManager.asset", "unity/ProjectSettings/NetworkManager.asset"),
        File::new(
            Scope::Copy,
            "ProjectSettings/PackageManagerSettings.asset",
            "unity/ProjectSettings/PackageManagerSettings.asset",
        ),
        File::new(
            Scope::Copy,
            "ProjectSettings/Physics2DSettings.asset",
            "unity/ProjectSettings/Physics2DSettings.asset",
        ),
        File::new(Scope::Copy, "ProjectSettings/PresetManager.asset", "unity/ProjectSettings/PresetManager.asset"),
        File::new(
            Scope::Default,
            "ProjectSettings/ProjectSettings.asset",
            "unity/ProjectSettings/ProjectSettings.asset.twig",
        ),
        File::new(Scope::Copy, "ProjectSettings/ProjectVersion.txt", "unity/ProjectSettings/ProjectVersion.txt"),
        File::new(Scope::Copy, "ProjectSettings/QualitySettings.asset", "unity/ProjectSettings/QualitySettings.asset"),
        File::new(Scope::Copy, "ProjectSettings/TagManager.asset", "unity/ProjectSettings/TagManager.asset"),
        File::new(Scope::Copy, "ProjectSettings/TimeManager.asset", "unity/ProjectSettings/TimeManager.asset"),
        File::new(
            Scope::Copy,
            "ProjectSettings/UnityConnectSettings.asset",
            "unity/ProjectSettings/UnityConnectSettings.asset",
        ),
        File::new(
            Scope::Copy,
            "ProjectSettings/VersionControlSettings.asset",
            "unity/ProjectSettings/VersionControlSettings.asset",
        ),
        File::new(Scope::Copy, "ProjectSettings/VFXManager.asset", "unity/ProjectSettings/VFXManager.asset"),
        File::new(Scope::Copy, "ProjectSettings/XRSettings.asset", "unity/ProjectSettings/XRSettings.asset"),
    ];
    for file in &mut files {
        file.test = ["Packages/", "ProjectSettings/"].iter().any(|directory| file.destination.starts_with(directory));
    }
    files
}
