use crate::{File, Scope};

/// The files of the SDK.
pub fn files() -> Vec<File> {
    vec![
        File::new(Scope::Default, "Cargo.toml", "rust/Cargo.toml.twig"),
        File::new(Scope::Default, "README.md", "rust/README.md.twig"),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "rust/docs/example.md.twig",
        ),
        File::new(Scope::Default, "CHANGELOG.md", "rust/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "rust/LICENSE.twig"),
        File::new(Scope::Copy, ".gitignore", "rust/.gitignore"),
        File::new(Scope::Default, "src/lib.rs", "rust/src/lib.rs.twig"),
        File::new(Scope::Default, "src/client.rs", "rust/src/client.rs.twig"),
        File::new(Scope::Default, "src/error.rs", "rust/src/error.rs.twig"),
        File::new(Scope::Default, "src/input_file.rs", "rust/src/input_file.rs.twig"),
        File::new(Scope::Default, "src/query/mod.rs", "rust/src/query/mod.rs.twig"),
        File::new(Scope::Default, "src/query/builder.rs", "rust/src/query/builder.rs.twig"),
        File::new(Scope::Default, "src/permission.rs", "rust/src/permission.rs.twig"),
        File::new(Scope::Default, "src/role.rs", "rust/src/role.rs.twig"),
        File::new(Scope::Default, "src/id.rs", "rust/src/id.rs.twig"),
        File::new(Scope::Default, "src/topic.rs", "rust/src/topic.rs.twig"),
        File::new(Scope::Default, "src/operator.rs", "rust/src/operator.rs.twig"),
        File::new(Scope::Default, "src/models/mod.rs", "rust/src/models/mod.rs.twig"),
        File::new(Scope::Default, "src/services/mod.rs", "rust/src/services/mod.rs.twig"),
        File::new(
            Scope::Service,
            "src/services/{{ service.name | caseSnake }}.rs",
            "rust/src/services/service.rs.twig",
        ),
        File::new(Scope::Definition, "src/models/{{ definitionName | caseSnake }}.rs", "rust/src/models/model.rs.twig"),
        File::new(
            Scope::RequestModel,
            "src/models/{{ requestModelName | caseSnake }}.rs",
            "rust/src/models/request_model.rs.twig",
        ),
        File::new(Scope::Default, "src/enums/mod.rs", "rust/src/enums/mod.rs.twig"),
        File::new(Scope::Enum, "src/enums/{{ enum.title | caseSnake }}.rs", "rust/src/enums/enum.rs.twig"),
        File::new(Scope::Default, ".github/workflows/publish.yml", "rust/.github/workflows/publish.yml.twig"),
        File::new(Scope::Copy, ".github/workflows/stale.yml", "rust/.github/workflows/stale.yml"),
        File::new(Scope::Copy, ".github/workflows/autoclose.yml", "rust/.github/workflows/autoclose.yml"),
    ]
}
