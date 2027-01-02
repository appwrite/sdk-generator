//! Dependency-free backtracking PCRE matcher for `matches`.
//!
//! Supports the subset templates use (classes, quantifiers, groups, backreferences, lookaround,
//! inline flags); everything else is `NotImplemented`. Backtracking follows PCRE's priority order.

mod ast;
mod class;
mod compile;
mod escape;
mod parser;
mod uni;
mod vm;

use super::{DEFAULT_BACKTRACK_LIMIT, Request, invalid, limit_error};
use crate::error::Error;
use compile::Program;
use parser::Fail;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;

const PROGRAM_CACHE_CAPACITY: usize = 64;
/// Larger patterns and programs are compiled per call, so the per-thread cache stays small.
const MAX_CACHED_PATTERN_BYTES: usize = 1_024;
const MAX_CACHED_INSTS: usize = 4_096;

thread_local! {
    static PROGRAM_CACHE: RefCell<VecDeque<(String, String, Arc<Program>)>> = const {
        RefCell::new(VecDeque::new())
    };
}

pub(super) fn run(req: &Request<'_>) -> Result<bool, Error> {
    let prog = cached_program(req)?;
    let limit = req.match_limit.unwrap_or(DEFAULT_BACKTRACK_LIMIT);
    vm::is_match(&prog, req.subject, limit).map_err(|vm::Limit| limit_error(req.pattern))
}

fn cached_program(req: &Request<'_>) -> Result<Arc<Program>, Error> {
    let cached = PROGRAM_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = cache
            .iter()
            .position(|(body, flags, _)| body == req.body && flags == req.flags)?;
        let entry = cache.remove(index)?;
        let program = Arc::clone(&entry.2);
        cache.push_front(entry);
        Some(program)
    });
    if let Some(program) = cached {
        return Ok(program);
    }

    let parsed = parser::parse(req.body, req.flags).map_err(|fail| to_error(req.pattern, fail))?;
    let program = Arc::new(
        compile::compile(&parsed.node, parsed.groups)
            .map_err(|fail| to_error(req.pattern, fail))?,
    );
    if req.body.len() <= MAX_CACHED_PATTERN_BYTES && program.insts.len() <= MAX_CACHED_INSTS {
        PROGRAM_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() == PROGRAM_CACHE_CAPACITY {
                cache.pop_back();
            }
            cache.push_front((
                req.body.to_owned(),
                req.flags.to_owned(),
                Arc::clone(&program),
            ));
        });
    }
    Ok(program)
}

fn to_error(pattern: &str, fail: Fail) -> Error {
    match fail {
        Fail::Syntax(msg, at) => invalid(pattern, format!(": {msg} at offset {at}")),
        Fail::Invalid(msg) => invalid(pattern, format!(": {msg}")),
        Fail::Unsupported(what) => Error::not_implemented(what),
    }
}

#[cfg(test)]
mod tests;
