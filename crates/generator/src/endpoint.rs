use indexmap::IndexSet;
use utopia_openapi::{
    Specification,
    model::{Kind, MediaType, Operation, Response, Schema, Shared},
};

use crate::{Subject, case};

const MULTIPART: &str = "multipart/form-data";
const STREAM: &str = "text/event-stream";
const TEXT: &str = "text/plain";
const SUCCESS: [&str; 11] = ["200", "201", "202", "203", "204", "205", "206", "207", "208", "226", "2XX"];
const REDIRECT: [&str; 9] = ["300", "301", "302", "303", "304", "305", "307", "308", "3XX"];

/// What a method does beyond sending JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MethodType {
    /// Sends a query to the GraphQL API.
    Graphql,
    /// Returns a file, or its URL.
    Location,
    /// Sends a file.
    Upload,
    /// Leads a browser to another page.
    WebAuth,
}

impl MethodType {
    /// The name the templates and the exclusions use.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Graphql => "graphql",
            Self::Location => "location",
            Self::Upload => "upload",
            Self::WebAuth => "webAuth",
        }
    }
}

/// What an SDK reads from an operation.
pub trait Endpoint {
    /// The name of the method, which is the operation ID without its service.
    fn method_name(&self) -> String;

    /// What the method does beyond sending JSON.
    fn method_type(&self, specification: &Specification) -> Option<MethodType>;

    /// Whether every successful response is plain text.
    fn is_text(&self, specification: &Specification) -> bool;

    /// Whether a successful response is a stream of server-sent events. The
    /// schema of the stream is the model its last event carries.
    fn is_stream(&self) -> bool;

    /// Every model a response can hold, the catch-all `any` included.
    fn response_models(&self) -> IndexSet<String>;

    /// The schema of the multipart body.
    fn multipart(&self) -> Option<&Shared<Schema>>;
}

impl Endpoint for Operation {
    fn method_name(&self) -> String {
        let service = self
            .tags
            .iter()
            .filter(|tag| self.id.len() != tag.len() && self.id.starts_with(tag.as_str()))
            .max_by_key(|tag| tag.len())
            .map_or(0, String::len);
        if service == 0 { self.id.clone() } else { case::lower_first(&self.id[service..]) }
    }

    fn method_type(&self, specification: &Specification) -> Option<MethodType> {
        if let Some(schema) = self.multipart()
            && let Kind::Object(object) = &specification.resolve_schema(schema).kind
            && object.properties.values().any(|property| is_binary(specification.resolve_schema(property)))
        {
            return Some(MethodType::Upload);
        }
        if self.tags.iter().any(|tag| tag == "graphql") {
            return Some(MethodType::Graphql);
        }

        self.responses
            .iter()
            .flat_map(|(status, response)| {
                response.content.iter().map(move |(name, media)| (status.as_str(), name, media))
            })
            .filter(|(_, name, media)| {
                !case::lower(name).contains("json")
                    && media.schema.as_ref().is_some_and(|schema| is_binary(specification.resolve_schema(schema)))
            })
            .find_map(|(status, _, _)| {
                if REDIRECT.contains(&status) {
                    Some(MethodType::WebAuth)
                } else {
                    SUCCESS.contains(&status).then_some(MethodType::Location)
                }
            })
    }

    fn is_text(&self, specification: &Specification) -> bool {
        let mut media = successes(self).flat_map(|response| &response.content).peekable();
        media.peek().is_some()
            && media.all(|(name, media)| {
                let text = media.schema.as_ref().map(|schema| specification.resolve_schema(schema));
                essence(name) == TEXT
                    && text.is_some_and(|schema| matches!(schema.kind, Kind::String(_)) && !is_binary(schema))
            })
    }

    fn is_stream(&self) -> bool {
        successes(self).flat_map(|response| response.content.keys()).any(|name| essence(name) == STREAM)
    }

    fn response_models(&self) -> IndexSet<String> {
        self.responses
            .values()
            .flat_map(|response| response.content.values())
            .filter_map(|media: &MediaType| media.schema.as_ref())
            .flat_map(|schema| Subject::from(schema).models())
            .collect()
    }

    fn multipart(&self) -> Option<&Shared<Schema>> {
        self.request_body.as_ref()?.content.get(MULTIPART)?.schema.as_ref()
    }
}

fn successes(operation: &Operation) -> impl Iterator<Item = &Response> {
    operation.responses.iter().filter(|(status, _)| SUCCESS.contains(&status.as_str())).map(|(_, response)| response)
}

fn essence(media: &str) -> String {
    case::lower(media.split(';').next().unwrap_or_default().trim())
}

fn is_binary(schema: &Schema) -> bool {
    matches!(schema.kind, Kind::String(_)) && schema.format.as_deref() == Some("binary")
}
