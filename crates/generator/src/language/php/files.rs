use crate::{File, Scope};

/// The files of the SDK.
pub fn all() -> Vec<File> {
    vec![
        File::new(Scope::Default, "README.md", "php/README.md.twig"),
        File::new(Scope::Default, ".gitignore", "php/.gitignore"),
        File::new(Scope::Default, "CHANGELOG.md", "php/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "php/LICENSE.twig"),
        File::new(Scope::Default, "composer.json", "php/composer.json.twig"),
        File::new(Scope::Copy, "phpstan.neon", "php/phpstan.neon"),
        File::new(Scope::Copy, "pint.json", "php/pint.json"),
        File::new(Scope::Copy, "rector.php", "php/rector.php"),
        File::new(Scope::Default, "phpunit.xml", "php/phpunit.xml.twig"),
        File::new(Scope::Service, "docs/{{ service.name | caseLower }}.md", "php/docs/service.md.twig"),
        File::new(
            Scope::Method,
            "docs/examples/{{ service.name | caseLower }}/{{ (method | methodName) | caseKebab }}.md",
            "php/docs/example.md.twig",
        ),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/Client.php", "php/src/Client.php.twig"),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/ClientTest.php",
            "php/tests/ClientTest.php.twig",
        ),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/Permission.php",
            "php/src/Permission.php.twig",
        ),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/PermissionTest.php",
            "php/tests/PermissionTest.php.twig",
        ),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/Role.php", "php/src/Role.php.twig"),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/RoleTest.php",
            "php/tests/RoleTest.php.twig",
        ),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/ID.php", "php/src/ID.php.twig"),
        File::new(Scope::Default, "tests/{{ namespace | caseNamespacePath }}/IDTest.php", "php/tests/IDTest.php.twig"),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/Topic.php", "php/src/Topic.php.twig"),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/TopicTest.php",
            "php/tests/TopicTest.php.twig",
        ),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/Query.php", "php/src/Query.php.twig"),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/Query/Builder.php",
            "php/src/Query/Builder.php.twig",
        ),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/QueryTest.php",
            "php/tests/QueryTest.php.twig",
        ),
        File::new(Scope::Default, "src/{{ namespace | caseNamespacePath }}/Operator.php", "php/src/Operator.php.twig"),
        File::new(
            Scope::Default,
            "tests/{{ namespace | caseNamespacePath }}/OperatorTest.php",
            "php/tests/OperatorTest.php.twig",
        ),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/InputFile.php",
            "php/src/InputFile.php.twig",
        ),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/{{ namespace | split('\\\\') | last | caseUcfirst}}Exception.php",
            "php/src/Exception.php.twig",
        ),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/EventStream.php",
            "php/src/EventStream.php.twig",
        ),
        File::new(
            Scope::Default,
            "src/{{ namespace | caseNamespacePath }}/StreamEvent.php",
            "php/src/StreamEvent.php.twig",
        ),
        File::new(Scope::Default, "/src/{{ namespace | caseNamespacePath }}/Service.php", "php/src/Service.php.twig"),
        File::new(
            Scope::Default,
            "/src/{{ namespace | caseNamespacePath }}/Models/ArraySerializable.php",
            "php/src/Models/ArraySerializable.php.twig",
        ),
        File::new(
            Scope::Service,
            "/src/{{ namespace | caseNamespacePath }}/Services/{{service.name | caseUcfirst}}.php",
            "php/src/Services/Service.php.twig",
        ),
        File::new(
            Scope::Service,
            "/tests/{{ namespace | caseNamespacePath }}/Services/{{service.name | caseUcfirst}}Test.php",
            "php/tests/Services/ServiceTest.php.twig",
        ),
        File::new(
            Scope::Enum,
            "/src/{{ namespace | caseNamespacePath }}/Enums/{{ enum.title | caseUcfirst | overrideIdentifier }}.php",
            "php/src/Enums/Enum.php.twig",
        ),
        File::new(
            Scope::Definition,
            "/src/{{ namespace | caseNamespacePath }}/Models/{{ definitionName | caseUcfirst | overrideIdentifier }}.php",
            "php/src/Models/Model.php.twig",
        ),
        File::new(
            Scope::RequestModel,
            "/src/{{ namespace | caseNamespacePath }}/Models/{{ requestModelName | caseUcfirst | overrideIdentifier }}.php",
            "php/src/Models/RequestModel.php.twig",
        ),
    ]
}
