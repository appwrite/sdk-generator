use crate::{File, Scope};

/// The files of the SDK.
pub fn files() -> Vec<File> {
    vec![
        File::new(Scope::Default, "go.mod", "go/go.mod.twig"),
        File::new(Scope::Default, "README.md", "go/README.md.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "go/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "go/LICENSE.twig"),
        File::new(Scope::Default, "appwrite/appwrite.go", "go/appwrite.go.twig"),
        File::new(Scope::Default, "client/client.go", "go/client.go.twig"),
        File::new(Scope::Default, "file/inputFile.go", "go/inputFile.go.twig"),
        File::new(Scope::Default, "query/query.go", "go/query.go.twig"),
        File::new(Scope::Default, "query/builder.go", "go/query/builder.go.twig"),
        File::new(Scope::Default, "operator/operator.go", "go/operator.go.twig"),
        File::new(Scope::Default, "permission/permission.go", "go/permission.go.twig"),
        File::new(Scope::Default, "role/role.go", "go/role.go.twig"),
        File::new(Scope::Default, "id/id.go", "go/id.go.twig"),
        File::new(Scope::Default, "topic/topic.go", "go/topic.go.twig"),
        File::new(Scope::Default, "topic/topic_test.go", "go/topic_test.go.twig"),
        File::new(Scope::Default, "id/id_test.go", "go/id_test.go.twig"),
        File::new(Scope::Default, "role/role_test.go", "go/role_test.go.twig"),
        File::new(Scope::Default, "permission/permission_test.go", "go/permission_test.go.twig"),
        File::new(Scope::Default, "query/query_test.go", "go/query_test.go.twig"),
        File::new(Scope::Default, "operator/operator_test.go", "go/operator_test.go.twig"),
        File::new(Scope::Default, "client/client_test.go", "go/client_test.go.twig"),
        File::new(Scope::Default, "models/model_interface.go", "go/models/model_interface.go.twig"),
        File::new(
            Scope::Service,
            "{{ service.name | caseLower}}/{{service.name | caseSnake}}.go",
            "go/services/service.go.twig",
        ),
        File::new(
            Scope::Service,
            "{{ service.name | caseLower}}/{{service.name | caseSnake}}_test.go",
            "go/services/service_test.go.twig",
        ),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "go/docs/example.md.twig",
        ),
        File::new(Scope::Definition, "models/{{ definitionName | caseCamel }}.go", "go/models/model.go.twig"),
        File::new(Scope::Definition, "models/{{ definitionName | caseCamel }}_test.go", "go/models/model_test.go.twig"),
        File::new(
            Scope::RequestModel,
            "models/{{ requestModelName | caseCamel }}.go",
            "go/models/request_model.go.twig",
        ),
    ]
}
