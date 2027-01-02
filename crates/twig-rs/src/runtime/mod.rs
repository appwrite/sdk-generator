//! The tree-walking interpreter.

mod api;
mod api_macros;
mod block_chain;
mod builtin;
pub(crate) mod closure;
mod embed;
mod escape_pass;
mod interp;
mod macros;
mod natives;
mod pcre;
pub(crate) mod render_sandboxed;
mod scope;
mod size;
mod template;
mod template_object;

pub use api::{RenderOutput, TemplateRef};
pub use block_chain::{BlockChain, ChainEntry};
pub use closure::Closure;
#[doc(hidden)]
pub use interp::Interp;
pub use natives::{Arg, Builtin, Call, Native, NativeFn, Natives, Param, Params, bind, precheck};
#[doc(hidden)]
pub use scope::{BlockOwner, BlockTable, Macros, Scope};
pub use template::Template;
pub use template_object::TemplateObject;
