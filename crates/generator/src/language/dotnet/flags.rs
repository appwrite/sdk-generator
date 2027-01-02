//! The flags of the services a Unity project enables. Projects save them as one
//! integer, so a service keeps its bit once it is released.

use twig_rs::{Array, Value};

use crate::{Arguments, Filters, Node, Result, case};

/// The services in the order they were released. A new one goes to the end.
const SERVICES: [&str; 17] = [
    "account",
    "avatars",
    "databases",
    "documentsdb",
    "functions",
    "graphql",
    "locale",
    "messaging",
    "organization",
    "presences",
    "storage",
    "tablesdb",
    "teams",
    "vectorsdb",
    "analytics",
    "apps",
    "oauth2",
];

/// How many services there were when projects did not save which ones they knew
/// yet, up to 0.9.0.
const UNTRACKED: i64 = 15;

/// Adds the filters that read the flags.
pub fn add(filters: &mut Filters) {
    filters.add("serviceFlags", &["services"], |_, arguments| {
        Ok(Value::list(read(arguments)?.into_iter().map(|(bit, service)| {
            let mut flag = Array::new();
            flag.insert_str("service", service);
            flag.insert_str("bit", bit.into());
            flag.into()
        })))
    });
    filters.add("untrackedServiceMask", &["services"], |_, arguments| {
        let flags = read(arguments)?;
        let mask = flags.iter().filter(|(bit, _)| *bit < UNTRACKED).fold(0_i64, |mask, (bit, _)| mask | 1 << bit);
        Ok(mask.into())
    });
}

/// The services by bit. One that is not released takes the next free bit.
fn read(arguments: &Arguments) -> Result<Vec<(i64, Value)>> {
    let mut next = (0_i64..).skip(SERVICES.len());
    let mut flags = Vec::new();
    for service in arguments.array(0)?.values() {
        let Some(Node::Tag(tag)) = Node::of(service) else { return Err(arguments.invalid("a list of services")) };
        let name = case::lower(&tag.name);
        let bit =
            (0_i64..).zip(SERVICES).find(|(_, released)| *released == name).map(|(bit, _)| bit).or_else(|| next.next());
        flags.extend(bit.map(|bit| (bit, service.clone())));
    }
    flags.sort_by_key(|(bit, _)| *bit);
    Ok(flags)
}
