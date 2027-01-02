use crate::{File, Scope};

/// The files of the SDK.
pub fn all() -> Vec<File> {
    vec![
        File::new(Scope::Default, "README.md", "python/README.md.twig"),
        File::new(Scope::Default, "CHANGELOG.md", "python/CHANGELOG.md.twig"),
        File::new(Scope::Default, "LICENSE", "python/LICENSE.twig"),
        File::new(Scope::Default, "setup.py", "python/setup.py.twig"),
        File::new(Scope::Default, "setup.cfg", "python/setup.cfg.twig"),
        File::new(Scope::Default, "requirements.txt", "python/requirements.txt.twig"),
        File::new(Scope::Default, "pyproject.toml", "python/pyproject.toml.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/__init__.py", "python/package/__init__.py.twig"),
        File::new(Scope::Default, "test/__init__.py", "python/test/__init__.py.twig"),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/utils/deprecated.py",
            "python/package/utils/deprecated.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/utils/__init__.py",
            "python/package/utils/__init__.py.twig",
        ),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/client.py", "python/package/client.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/permission.py", "python/package/permission.py.twig"),
        File::new(Scope::Default, "test/test_permission.py", "python/test/test_permission.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/role.py", "python/package/role.py.twig"),
        File::new(Scope::Default, "test/test_role.py", "python/test/test_role.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/id.py", "python/package/id.py.twig"),
        File::new(Scope::Default, "test/test_id.py", "python/test/test_id.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/topic.py", "python/package/topic.py.twig"),
        File::new(Scope::Default, "test/test_topic.py", "python/test/test_topic.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/query.py", "python/package/query.py.twig"),
        File::new(Scope::Default, "test/test_query.py", "python/test/test_query.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/operator.py", "python/package/operator.py.twig"),
        File::new(Scope::Default, "test/test_operator.py", "python/test/test_operator.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/exception.py", "python/package/exception.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/input_file.py", "python/package/input_file.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/event_stream.py", "python/package/event_stream.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/stream_event.py", "python/package/stream_event.py.twig"),
        File::new(Scope::Default, "{{ namespace | caseSnake}}/service.py", "python/package/service.py.twig"),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/models/__init__.py",
            "python/package/models/__init__.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/models/base_model.py",
            "python/package/models/base_model.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/services/__init__.py",
            "python/package/services/__init__.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/encoders/__init__.py",
            "python/package/services/__init__.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/enums/__init__.py",
            "python/package/services/__init__.py.twig",
        ),
        File::new(Scope::Default, "test/services/__init__.py", "python/test/services/__init__.py.twig"),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/encoders/value_class_encoder.py",
            "python/package/encoders/value_class_encoder.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/encoders/__init__.py",
            "python/package/encoders/__init__.py.twig",
        ),
        File::new(
            Scope::Service,
            "{{ namespace | caseSnake}}/services/{{service.name | caseSnake}}.py",
            "python/package/services/service.py.twig",
        ),
        File::new(
            Scope::Service,
            "test/services/test_{{service.name | caseSnake}}.py",
            "python/test/services/test_service.py.twig",
        ),
        File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "python/docs/example.md.twig",
        ),
        File::new(Scope::Default, ".github/workflows/publish.yml", "python/.github/workflows/publish.yml.twig"),
        File::new(
            Scope::Enum,
            "{{ namespace | caseSnake}}/enums/{{ enum.title | caseSnake }}.py",
            "python/package/enums/enum.py.twig",
        ),
        File::new(
            Scope::Default,
            "{{ namespace | caseSnake}}/enums/__init__.py",
            "python/package/enums/__init__.py.twig",
        ),
        File::new(
            Scope::RequestModel,
            "{{ namespace | caseSnake}}/models/{{ requestModelName | caseSnake }}.py",
            "python/package/models/request_model.py.twig",
        ),
        File::new(
            Scope::Definition,
            "{{ namespace | caseSnake}}/models/{{ definitionName | caseSnake }}.py",
            "python/package/models/model.py.twig",
        ),
    ]
}
