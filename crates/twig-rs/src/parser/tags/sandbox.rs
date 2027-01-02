use super::TokenParser;
use crate::ast::{Node, NodeKind, stmt};
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};

/// `{% sandbox %}...{% endsandbox %}` (deprecated; registered by the sandbox extension).
pub struct SandboxTokenParser;

impl TokenParser for SandboxTokenParser {
    fn tag(&self) -> &str {
        "sandbox"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        parser.deprecate(Deprecation::twig(
            "3.15",
            format!(
                "The \"sandbox\" tag is deprecated in \"{}\" at line {}.",
                parser.stream().source().name(),
                token.line()
            ),
        ));
        parser.expect(TokenType::BlockEnd)?;
        let end = |t: &Token| t.test_name("endsandbox");
        let mut body = parser.subparse(Some(&EndTest::new("sandbox", &end)), true)?;
        parser.expect(TokenType::BlockEnd)?;
        // in a sandbox tag, only include tags are allowed
        if body.kind().is_include() {
            body.set_attr("sandboxed", true);
        } else {
            for (_, node) in body.children_mut() {
                let blank_text = node.kind() == NodeKind::TextNode
                    && node.attr("data").and_then(|d| d.as_str()).is_some_and(|d| {
                        !d.is_empty()
                            && d.bytes()
                                .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
                    });
                if blank_text {
                    continue;
                }
                if !node.kind().is_include() {
                    return Err(parser.error(
                        "Only \"include\" tags are allowed within a \"sandbox\" section.",
                        node.line(),
                    ));
                }
                node.set_attr("sandboxed", true);
            }
        }
        Ok(stmt::sandbox(body, token.line()))
    }
}
