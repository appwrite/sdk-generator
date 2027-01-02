//! A from-scratch Rust implementation of the [Twig](https://twig.symfony.com) template
//! language, tracking Twig 3.32.1.
//!
//! The engine lexes, parses and interprets templates directly (no PHP code generation).
//! PHP scalar semantics are reproduced and checked against the PHP reference.
//!
//! # Quick start
//!
//! ```
//! use twig_rs::loader::ArrayLoader;
//! use twig_rs::{Array, Environment, Value};
//!
//! let mut env = Environment::new();
//! env.set_loader(ArrayLoader::with_templates([(
//!     "hello.twig",
//!     "Hello {{ name|upper }}!",
//! )]));
//!
//! let mut context = Array::new();
//! context.insert_str("name", Value::str("world"));
//! assert_eq!(env.render("hello.twig", &context)?, "Hello WORLD!");
//! # Ok::<(), twig_rs::Error>(())
//! ```
//!
//! Further entry points: [`loader::FilesystemLoader`], [`loader::ChainLoader`], extensions via
//! [`env::Extension`], the [`sandbox`] module, and one [`Error`] type with an [`ErrorKind`].
//!
//! # Features
//!
//! * `unstable-ast` (default): makes the [`ast`] module public. Its shape follows Twig 3.32
//!   and may change until 1.0.
//! * `date` (default): the `date` filter and function, `date_modify` and the
//!   `DateTime`/`DateInterval` host values (zero-dependency TZif parser; reads
//!   `/usr/share/zoneinfo` on Unix or host-supplied data through an environment's
//!   `Environment::set_tz_provider` (or the thread-default `ext::core::date::set_tz_provider`).
//! * `derive` (opt-in): `#[derive(ToValue)]` and `#[derive(Template)]`; `embed` (opt-in,
//!   implies `derive`): `templates!`, `embed_templates!`, `template!`.
//!
//! Full non-UTF-8 charset support (`convert_encoding`, WHATWG charsets) lives in the separate
//! `twig-encoding` crate.
//!
//! The crate compiles for `wasm32-unknown-unknown`; see [`sync::MaybeSendSync`] for the
//! thread-safety bounds there.
#![cfg_attr(
    not(feature = "unstable-ast"),
    allow(private_interfaces, private_bounds)
)]
#![warn(missing_docs)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
// Single-threaded wasm drops the `Send + Sync` bound of host objects (see `sync`), so `Value` is `!Send` there.
#![cfg_attr(
    all(target_arch = "wasm32", not(target_feature = "atomics")),
    allow(clippy::arc_with_non_send_sync)
)]

#[cfg(feature = "unstable-ast")]
pub mod ast;
#[cfg(not(feature = "unstable-ast"))]
#[allow(unreachable_pub)]
pub(crate) mod ast;
pub mod charset;
pub mod deprecation;
#[cfg(feature = "derive")]
pub mod derive;
#[cfg(feature = "embed")]
pub mod embed;
pub mod env;
pub mod error;
pub mod escaper;
pub mod ext;
pub(crate) mod hash;
pub mod lexer;
pub mod loader;
pub mod parser;
pub mod runtime;
pub mod sandbox;
pub mod source;
pub mod sync;
pub mod testing;
pub mod token;
pub mod util;
pub mod value;

pub use deprecation::Deprecation;
pub use env::{Environment, Module};
pub use error::{Error, ErrorKind};
pub use lexer::{Lexer, LexerOptions, OperatorSet};
pub use runtime::{BlockChain, ChainEntry, RenderOutput, TemplateRef};
pub use sandbox::{Sandbox, SandboxConfig, SandboxRuntime, SecurityPolicy};
pub use source::Source;
pub use token::{Token, TokenStream, TokenType, TokenValue, Values};
pub use value::{Array, InvalidUtf8, Key, Markup, Object, ToValue, Value};

/// `#[derive(ToValue)]` (feature `derive`); the trait of the same name is [`value::ToValue`].
#[cfg(feature = "derive")]
pub use twig_embed::{Template, ToValue};
