use super::TokenParser;
use super::include::parse_include_arguments;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};

/// `{% embed expr %}...{% endembed %}`.
pub struct EmbedTokenParser;

impl TokenParser for EmbedTokenParser {
    fn tag(&self) -> &str {
        "embed"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let parent = parser.parse_expression(0)?;
        let (variables, only, ignore_missing) = parse_include_arguments(parser)?;
        let line = token.line();
        // inject a fake parent to make the parent() function work
        parser.stream_mut().inject_tokens(vec![
            Token::new(TokenType::BlockStart, "", line),
            Token::new(TokenType::Name, "extends", line),
            Token::new(TokenType::String, "__parent__", line),
            Token::new(TokenType::BlockEnd, "", line),
        ]);
        let end = |t: &Token| t.test_name("endembed");
        let module = parser.parse_embedded_template(parent, &EndTest::new("embed", &end))?;
        let index = parser.embed_template(module);
        parser.expect(TokenType::BlockEnd)?;
        let name = parser.stream().source().name().to_owned();
        Ok(stmt::embed(
            &name,
            index,
            variables,
            only,
            ignore_missing,
            line,
        ))
    }
}
