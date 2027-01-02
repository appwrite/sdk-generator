mod call;
mod command;
mod example;
mod files;
mod flag;
mod help;

use indexmap::IndexMap;
use twig_rs::{Array, Key, Value};
use utopia_openapi::model::{Operation, Parameter, Shared, Tag};

use self::{call::Plan, flag::Flag};
use super::{Go, Language};
use crate::{Api, Arguments, Endpoint, File, Filters, Node, Result, Settings, Subject, case, node::list};

/// A command line in Go, which calls the SDK in Go.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cli;

impl Language for Cli {
    fn name(&self) -> &'static str {
        "cli"
    }

    fn files(&self) -> Vec<File> {
        files::files()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Go.type_name(subject, api)
    }

    fn example(&self, subject: Subject<'_>) -> String {
        example::value(subject, php_std::Value::Null)
    }

    fn parameters(&self, settings: &Settings) -> IndexMap<String, String> {
        let defaults = [
            ("executableName", "appwrite"),
            // The package on npm and every asset of a release, which the installers download.
            ("npmPackage", "appwrite-cli"),
            // Ends with the major version that `templates/cli/go.mod.twig` pins.
            ("sdkImportPath", "github.com/appwrite/sdk-for-go/v7"),
            ("sdkPath", ""),
            ("logo", ""),
            ("logoUnescaped", ""),
            ("homebrewTapOwner", "appwrite"),
            ("homebrewTapName", "appwrite"),
            ("homebrewTapBranch", "main"),
            // What the certificate of a release claims: the publish workflow checks it and the clients pin it.
            ("releaseWorkflowTrigger", "release"),
            ("releaseRunnerEnvironment", "github-hosted"),
        ];
        let mut parameters: IndexMap<String, String> =
            defaults.map(|(name, value)| (name.to_owned(), value.to_owned())).into();
        parameters.extend(settings.language.clone());
        parameters
    }

    fn keywords(&self) -> &'static [&'static str] {
        Go.keywords()
    }

    fn supports_streams(&self) -> bool {
        Go.supports_streams()
    }

    fn add_filters(&self, filters: &mut Filters) {
        Go.add_filters(filters);
        add_commands(filters);
        add_calls(filters);
        add_help(filters);
    }
}

fn add_commands(filters: &mut Filters) {
    filters.add("cliServiceScope", &["resourceHeader"], |_, arguments| {
        Ok(command::scope(&arguments.text(0)?)
            .map(|scope| {
                record([
                    ("label", scope.label.into()),
                    ("idVar", scope.variable.into()),
                    ("flag", flag::name(scope.variable).into()),
                ])
            })
            .into())
    });
    filters.add("cliTopLevelAliases", &["service", "methods"], |_, arguments| {
        let methods: Vec<String> = operations(arguments, 1)?.map(|method| method.method_name()).collect();
        let promoted = command::promoted(&tag(arguments, 0)?.name).iter();
        Ok(list(promoted.filter(|name| methods.iter().any(|method| method == *name)), |name| {
            record([("method", (*name).into())])
        }))
    });
    filters.add("cliCommandTargets", &["method", "service"], |_, arguments| {
        let (method, service) = (arguments.operation(0)?.method_name(), &tag(arguments, 1)?.name);
        let fallback = command::fallback(service, &method);
        let standalone = if command::is_promoted(service, &method) { &[false, true][..] } else { &[false] };
        Ok(list(standalone, |standalone| {
            record([("standalone", (*standalone).into()), ("implementation", fallback.into())])
        }))
    });
    filters.add("cliIsTopLevelAlias", &["method", "service"], |_, arguments| {
        Ok(command::is_promoted(&tag(arguments, 1)?.name, &arguments.operation(0)?.method_name()).into())
    });
    filters.add_function("cliExample", &["method", "service"], false, |api, arguments| {
        Ok(list(example::arguments(api, arguments.operation(0)?), Value::from))
    });
}

fn add_calls(filters: &mut Filters) {
    filters.add("goPackage", &["service"], |_, arguments| Ok(call::package(&arguments.text(0)?).into()));
    filters.add("goString", &["value"], |_, arguments| Ok(call::string(&arguments.text(0)?).into()));
    filters.add("hasCliQueryParam", &["methods"], |api, arguments| {
        Ok(operations(arguments, 0)?.any(|method| flag::queries(&api.parameters(method)).is_some()).into())
    });
    filters.add("cliQueryConfig", &["method"], |api, arguments| {
        let method = arguments.operation(0)?;
        let queries = flag::QueryFlags::of(&method.method_name(), &api.parameters(method));
        Ok(record([
            ("hasQueries", queries.raw.into()),
            ("hasFiltering", queries.filtering.into()),
            ("hasPagination", queries.pagination.into()),
            ("hasCursors", queries.filtering.into()),
            ("hasSelect", queries.select.into()),
        ]))
    });
    filters.add("cliUsesModels", &["service", "methods"], |api, arguments| {
        let service = tag(arguments, 0)?;
        Ok(operations(arguments, 1)?.any(|method| Plan::new(api, method, service).uses_models()).into())
    });
    filters.add_function("getCliOption", &["parameter", "service"], false, |_, arguments| {
        let flag = Flag::new(parameter(arguments, 0)?, tag(arguments, 1)?);
        Ok(record([
            ("flag", flag.name.into()),
            ("var", flag.variable.into()),
            ("register", flag.kind.register().into()),
            ("goType", flag.kind.type_name().into()),
            ("required", flag.required.into()),
            ("noOptDefault", (flag.kind == flag::Kind::Bool && !flag.required).then_some("true").into()),
        ]))
    });
    filters.add_function("getGoCallPlan", &["method", "service"], false, |api, arguments| {
        let method = arguments.operation(0)?;
        let plan = Plan::new(api, method, tag(arguments, 1)?);
        let name = case::pascal(&method.method_name());
        Ok(record([
            ("package", plan.package.into()),
            ("optionType", format!("{name}Option").into()),
            ("method", name.into()),
            (
                "decodes",
                list(plan.decodes, |decode| {
                    let mut fields = Array::new();
                    fields.insert_str("var", decode.variable.into());
                    fields.insert_str("source", decode.source.into());
                    fields.insert_str("helper", decode.helper.into());
                    if let Some(cleanup) = decode.cleanup {
                        fields.insert_str("cleanup", cleanup.into());
                    }
                    fields.into()
                }),
            ),
            ("required", list(plan.required, |expression| record([("expression", expression.into())]))),
            (
                "optional",
                list(plan.optional, |option| {
                    record([
                        ("flag", option.flag.into()),
                        ("setter", option.setter.into()),
                        ("expression", option.expression.into()),
                    ])
                }),
            ),
        ]))
    });
}

fn add_help(filters: &mut Filters) {
    filters.add_function("cliHelpGroups", &[], false, |_, _| {
        Ok(list(help::GROUPS, |group| {
            record([
                ("title", group.title.into()),
                ("dim", group.dim.into()),
                ("commands", list(group.commands, |command| (*command).into())),
            ])
        }))
    });
    filters.add_function("cliHelpSummaries", &["title"], false, |_, arguments| {
        let title = arguments.text(0)?;
        let summaries =
            help::SUMMARIES.iter().map(|(name, summary)| (Key::from(*name), summary.replace("%title%", &title).into()));
        Ok(Value::array(summaries.collect()))
    });
    filters.add_function("cliHelpOptionOrder", &[], false, |_, _| Ok(list(help::OPTIONS, |option| (*option).into())));
    filters.add_function("cliMethodDescription", &["method", "service"], false, |_, arguments| {
        Ok(help::method(arguments.operation(0)?, tag(arguments, 1)?).into())
    });
    filters.add_function("cliParameterDescription", &["parameter", "method", "service"], false, |_, arguments| {
        Ok(help::parameter(parameter(arguments, 0)?, arguments.operation(1)?, tag(arguments, 2)?).into())
    });
}

fn record<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::array(fields.into_iter().map(|(name, value)| (Key::from(name), value)).collect())
}

fn tag(arguments: &Arguments, index: usize) -> Result<&Tag> {
    match arguments.node(index)? {
        Node::Tag(tag) => Ok(tag),
        _ => Err(arguments.invalid("a tag")),
    }
}

fn parameter(arguments: &Arguments, index: usize) -> Result<&Shared<Parameter>> {
    match arguments.node(index)? {
        Node::Parameter(parameter) => Ok(parameter),
        _ => Err(arguments.invalid("a parameter")),
    }
}

fn operations(arguments: &Arguments, index: usize) -> Result<impl Iterator<Item = &Shared<Operation>>> {
    Ok(arguments.array(index)?.values().filter_map(|value| match Node::of(value)? {
        Node::Operation(operation) => Some(operation),
        _ => None,
    }))
}
