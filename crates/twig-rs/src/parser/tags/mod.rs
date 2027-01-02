//! Tag parsers (`Twig\TokenParser\*`): one per `{% tag %}`.

mod apply;
mod autoescape;
mod block;
mod deprecated;
mod do_flush;
mod embed;
mod extends;
mod for_tag;
mod from_import;
mod guard;
mod if_tag;
mod include;
mod macro_tag;
mod sandbox;
mod set;
mod types;
mod use_tag;
mod with;

pub use apply::ApplyTokenParser;
pub use autoescape::AutoEscapeTokenParser;
pub use block::BlockTokenParser;
pub use deprecated::DeprecatedTokenParser;
pub use do_flush::{DoTokenParser, FlushTokenParser};
pub use embed::EmbedTokenParser;
pub use extends::ExtendsTokenParser;
pub use for_tag::ForTokenParser;
pub use from_import::{FromTokenParser, ImportTokenParser};
pub use guard::GuardTokenParser;
pub use if_tag::IfTokenParser;
pub use include::IncludeTokenParser;
pub use macro_tag::MacroTokenParser;
pub use sandbox::SandboxTokenParser;
pub use set::SetTokenParser;
pub use types::TypesTokenParser;
pub use use_tag::UseTokenParser;
pub use with::WithTokenParser;

use crate::ast::{Node, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::parser::docs;
use crate::parser::util::starts_with_name;
use crate::token::{Token, TokenType, Values};
use std::sync::Arc;

/// `Twig\TokenParser\TokenParserInterface`.
pub trait TokenParser: Send + Sync {
    /// The tag handled by this parser.
    fn tag(&self) -> &str;

    /// Parses the tag. The tag name was consumed; `token` is the name token.
    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error>;

    /// Whether the tag may be used in a sandbox without being allow-listed.
    fn is_always_allowed_in_sandbox(&self) -> bool {
        false
    }
}

/// All tag parsers of the core extension, in registration order.
pub fn core_token_parsers() -> Vec<Arc<dyn TokenParser>> {
    vec![
        Arc::new(ApplyTokenParser),
        Arc::new(ForTokenParser),
        Arc::new(IfTokenParser),
        Arc::new(ExtendsTokenParser),
        Arc::new(IncludeTokenParser),
        Arc::new(BlockTokenParser),
        Arc::new(UseTokenParser),
        Arc::new(MacroTokenParser),
        Arc::new(ImportTokenParser),
        Arc::new(FromTokenParser),
        Arc::new(SetTokenParser),
        Arc::new(TypesTokenParser),
        Arc::new(FlushTokenParser),
        Arc::new(DoTokenParser),
        Arc::new(EmbedTokenParser),
        Arc::new(WithTokenParser),
        Arc::new(DeprecatedTokenParser),
        Arc::new(GuardTokenParser),
    ]
}

/// `$token->test(['a', 'b'])`: a name token with one of the values.
pub(crate) fn is_tag(token: &Token, names: &[&str]) -> bool {
    token.test(TokenType::Name, Values::OneOf(names))
}

/// `AbstractTokenParser::parseAssignmentExpression()`: `a, b, c` assignment targets.
pub(crate) fn parse_assignment_expression(parser: &mut Parser<'_>) -> Result<Node, Error> {
    let mut targets = Vec::new();
    loop {
        let token = parser.current_token().clone();
        if parser.test(TokenType::Operator, Values::Any) && starts_with_name(token.str_value()) {
            // in this context, string operators are variable names
            parser.stream_mut().next()?;
        } else {
            parser.expect_msg(
                TokenType::Name,
                Values::Any,
                "Only variables can be assigned to",
            )?;
        }
        let mut target = expr::assign_context_variable(token.str_value(), token.line())?;
        docs::add(&mut target, &[&token]);
        targets.push(target);
        if parser
            .next_if(TokenType::Punctuation, Values::One(","))?
            .is_none()
        {
            break;
        }
    }
    Ok(expr::nodes(targets, 0))
}
