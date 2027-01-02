use crate::error::Error;
use crate::runtime::natives::{Params, normalize, precheck};

#[derive(Clone, Copy)]
pub(crate) enum ArgBinding {
    Slot(usize),
    ExtraPosition,
    ExtraNamed,
    Ignore,
}

/// Static argument-to-parameter mapping for a call site.
pub(crate) struct CallPlan {
    pub bindings: Vec<ArgBinding>,
    pub precheck_error: Option<(Error, Option<usize>)>,
    pub valid: bool,
    pub leading_extra: bool,
}

impl CallPlan {
    pub(crate) fn new(
        params: &Params,
        keys: &[&str],
        leading: usize,
        kind: &str,
        name: &str,
    ) -> Self {
        let precheck_error = precheck(params, keys, leading, kind, name)
            .err()
            .map(|error| *error);
        let mut bindings = Vec::with_capacity(keys.len());
        let mut assigned = vec![false; params.list.len()];
        let mut positional = 0;
        let mut named = false;
        let mut valid = true;
        for slot in assigned.iter_mut().take(leading) {
            *slot = true;
        }
        for key in keys {
            if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) {
                if named {
                    valid = false;
                }
                let index = leading + positional;
                positional += 1;
                if index < params.list.len() {
                    assigned[index] = true;
                    bindings.push(ArgBinding::Slot(index));
                } else if params.variadic {
                    bindings.push(ArgBinding::ExtraPosition);
                } else {
                    bindings.push(ArgBinding::Ignore);
                }
            } else {
                named = true;
                let normalized = normalize(key);
                match params
                    .list
                    .iter()
                    .position(|param| normalize(param.name) == normalized)
                {
                    Some(index) => {
                        if assigned[index] {
                            valid = false;
                        }
                        assigned[index] = true;
                        bindings.push(ArgBinding::Slot(index));
                    }
                    None if params.variadic => bindings.push(ArgBinding::ExtraNamed),
                    None => {
                        valid = false;
                        bindings.push(ArgBinding::Ignore);
                    }
                }
            }
        }
        valid &= params
            .list
            .iter()
            .zip(assigned)
            .all(|(param, assigned)| assigned || param.default.is_some());
        // A call site with a binding error always takes the general path, which reports it.
        valid &= precheck_error.is_none();
        Self {
            bindings,
            precheck_error,
            valid,
            leading_extra: leading > params.list.len() && params.variadic,
        }
    }
}
