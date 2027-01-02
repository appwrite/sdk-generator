use crate::{File, Scope};

/// The files of the SDK.
pub fn all() -> Vec<File> {
    vec![
        File::new(Scope::Default, "README.md", "ruby/README.md.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "ruby/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "ruby/LICENSE.twig"),
        File::new(Scope::Default, "Gemfile", "ruby/Gemfile.twig"),
        File::new(Scope::Copy, ".rubocop.yml", "ruby/.rubocop.yml"),
        File::new(Scope::Default, "{{ spec.info.title | caseDash }}.gemspec", "ruby/gemspec.twig"),
        File::new(Scope::Default, "lib/{{ spec.info.title | caseDash }}.rb", "ruby/lib/container.rb.twig"),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/client.rb",
            "ruby/lib/container/client.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/permission.rb",
            "ruby/lib/container/permission.rb.twig",
        ),
        File::new(Scope::Default, "lib/{{ spec.info.title | caseDash }}/role.rb", "ruby/lib/container/role.rb.twig"),
        File::new(Scope::Default, "lib/{{ spec.info.title | caseDash }}/id.rb", "ruby/lib/container/id.rb.twig"),
        File::new(Scope::Default, "lib/{{ spec.info.title | caseDash }}/topic.rb", "ruby/lib/container/topic.rb.twig"),
        File::new(Scope::Default, "lib/{{ spec.info.title | caseDash }}/query.rb", "ruby/lib/container/query.rb.twig"),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/query/builder.rb",
            "ruby/lib/container/query/builder.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/operator.rb",
            "ruby/lib/container/operator.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/service.rb",
            "ruby/lib/container/service.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/input_file.rb",
            "ruby/lib/container/input_file.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/exception.rb",
            "ruby/lib/container/exception.rb.twig",
        ),
        File::new(
            Scope::Default,
            "lib/{{ spec.info.title | caseDash }}/stream_event.rb",
            "ruby/lib/container/stream_event.rb.twig",
        ),
        File::new(
            Scope::Service,
            "/lib/{{ spec.info.title | caseDash}}/services/{{service.name | caseSnake}}.rb",
            "ruby/lib/container/services/service.rb.twig",
        ),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "ruby/docs/example.md.twig",
        ),
        File::new(Scope::Default, ".github/workflows/publish.yml", "ruby/.github/workflows/publish.yml.twig"),
        File::new(
            Scope::Definition,
            "/lib/{{ spec.info.title | caseDash }}/models/{{ definitionName | caseSnake }}.rb",
            "ruby/lib/container/models/model.rb.twig",
        ),
        File::new(
            Scope::RequestModel,
            "/lib/{{ spec.info.title | caseDash }}/models/{{ requestModelName | caseSnake }}.rb",
            "ruby/lib/container/models/request_model.rb.twig",
        ),
        File::new(
            Scope::Enum,
            "lib/{{ spec.info.title | caseSnake}}/enums/{{ enum.title | caseSnake }}.rb",
            "ruby/lib/container/enums/enum.rb.twig",
        ),
    ]
}
