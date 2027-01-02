//! The operator table of `CoreExtension::getExpressionParsers()`.

use crate::ast::NodeKind as K;
use crate::parser::operators::arrow::ArrowParser;
use crate::parser::operators::assignment::AssignmentParser;
use crate::parser::operators::binary::BinaryOperatorParser as Bin;
use crate::parser::operators::bracket::SquareBracketParser;
use crate::parser::operators::call::{FilterParser, FunctionCallParser};
use crate::parser::operators::dot::DotParser;
use crate::parser::operators::grouping::GroupingParser;
use crate::parser::operators::is_test::{IsNotParser, IsParser};
use crate::parser::operators::literal::LiteralParser;
use crate::parser::operators::ternary::TernaryParser;
use crate::parser::operators::unary::{SpreadParser, UnaryOperatorParser as Un};
use crate::parser::operators::{ExpressionParser, PrecedenceChange};

fn change(precedence: i32) -> PrecedenceChange {
    PrecedenceChange::new("twig/twig", "3.15", precedence)
}

/// Prefix and infix parsers in registration order.
pub fn expression_parsers() -> Vec<ExpressionParser> {
    let infix = |p: Bin| ExpressionParser::infix(p);
    vec![
        ExpressionParser::prefix(Un::new(K::NotUnary, "not", 50).precedence_change(change(70))),
        ExpressionParser::prefix(SpreadParser),
        ExpressionParser::prefix(Un::new(K::NegUnary, "-", 500)),
        ExpressionParser::prefix(Un::new(K::PosUnary, "+", 500)),
        infix(
            Bin::new(K::ElvisBinary, "?:", 5)
                .right()
                .description("Elvis operator (a ?: b)")
                .aliases(&["? :"]),
        ),
        infix(
            Bin::new(K::NullCoalesceBinary, "??", 300)
                .right()
                .precedence_change(change(5))
                .description("Null coalescing operator (a ?? b)"),
        ),
        infix(Bin::new(K::OrBinary, "or", 10)),
        infix(Bin::new(K::XorBinary, "xor", 12)),
        infix(Bin::new(K::AndBinary, "and", 15)),
        infix(Bin::new(K::BitwiseOrBinary, "b-or", 16)),
        infix(Bin::new(K::BitwiseXorBinary, "b-xor", 17)),
        infix(Bin::new(K::BitwiseAndBinary, "b-and", 18)),
        infix(Bin::new(K::EqualBinary, "==", 20)),
        infix(Bin::new(K::NotEqualBinary, "!=", 20)),
        infix(Bin::new(K::SpaceshipBinary, "<=>", 20)),
        infix(Bin::new(K::LessBinary, "<", 20)),
        infix(Bin::new(K::GreaterBinary, ">", 20)),
        infix(Bin::new(K::GreaterEqualBinary, ">=", 20)),
        infix(Bin::new(K::LessEqualBinary, "<=", 20)),
        infix(Bin::new(K::NotInBinary, "not in", 20)),
        infix(Bin::new(K::InBinary, "in", 20)),
        infix(Bin::new(K::MatchesBinary, "matches", 20)),
        infix(Bin::new(K::StartsWithBinary, "starts with", 20)),
        infix(Bin::new(K::EndsWithBinary, "ends with", 20)),
        infix(Bin::new(K::HasSomeBinary, "has some", 20)),
        infix(Bin::new(K::HasEveryBinary, "has every", 20)),
        infix(Bin::new(K::SameAsBinary, "===", 20)),
        infix(Bin::new(K::NotSameAsBinary, "!==", 20)),
        infix(Bin::new(K::RangeBinary, "..", 25)),
        infix(Bin::new(K::AddBinary, "+", 30)),
        infix(Bin::new(K::SubBinary, "-", 30)),
        infix(Bin::new(K::ConcatBinary, "~", 40).precedence_change(change(27))),
        infix(Bin::new(K::MulBinary, "*", 60)),
        infix(Bin::new(K::DivBinary, "/", 60)),
        infix(Bin::new(K::FloorDivBinary, "//", 60).description("Floor division")),
        infix(Bin::new(K::ModBinary, "%", 60)),
        infix(
            Bin::new(K::PowerBinary, "**", 200)
                .right()
                .description("Exponentiation operator"),
        ),
        ExpressionParser::infix(TernaryParser),
        ExpressionParser::infix(AssignmentParser::new("=")),
        ExpressionParser::infix(IsParser),
        ExpressionParser::infix(IsNotParser),
        ExpressionParser::infix(FilterParser),
        ExpressionParser::infix(FunctionCallParser),
        ExpressionParser::infix(DotParser),
        ExpressionParser::infix(SquareBracketParser),
        ExpressionParser::prefix(GroupingParser),
        ExpressionParser::infix(ArrowParser),
        ExpressionParser::prefix(LiteralParser),
    ]
}
