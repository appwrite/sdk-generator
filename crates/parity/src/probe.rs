use sdk_generator::{Api, File, Language, Result, Scope, Subject, language::Graphql};

/// A language that prints what every shared filter returns for every part of
/// the document, so the filters are compared before a language uses them.
pub struct Probe;

impl Language for Probe {
    fn name(&self) -> &'static str {
        "Probe"
    }

    fn files(&self) -> Vec<File> {
        vec![
            File::new(Scope::Default, "document.txt", "parity/document.txt.twig"),
            File::new(Scope::Service, "services/{{ service.name }}.txt", "parity/service.txt.twig"),
            File::new(Scope::Definition, "definitions/{{ definitionName }}.txt", "parity/model.txt.twig"),
            File::new(Scope::RequestModel, "requests/{{ requestModelName }}.txt", "parity/request.txt.twig"),
            File::new(Scope::Enum, "enums/{{ enum.title | caseKebab }}.txt", "parity/enum.txt.twig"),
        ]
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Graphql.type_name(subject, api)
    }

    fn example(&self, subject: Subject<'_>) -> String {
        Graphql.example(subject)
    }

    fn supports_streams(&self) -> bool {
        true
    }
}
