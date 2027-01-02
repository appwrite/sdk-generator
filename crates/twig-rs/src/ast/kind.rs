//! The node classes of Twig 3.32 (`Twig\Node\*`).
//!
//! One [`Node`](super::Node) type tagged with a [`NodeKind`]; PHP `instanceof`
//! checks are exposed as predicates on the kind.

macro_rules! node_kinds {
    ($($variant:ident),* $(,)?) => {
        /// One variant per concrete PHP node class; a variant is named like the class
        /// (`Twig\Node\Expression\ConstantExpression` is `ConstantExpression`).
        #[allow(missing_docs)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum NodeKind {
            $($variant),*
        }

        impl NodeKind {
            /// The short PHP class name, e.g. `"ConstantExpression"`.
            pub fn php_name(self) -> &'static str {
                match self {
                    $(NodeKind::$variant => stringify!($variant)),*
                }
            }

            /// Looks a kind up by its short PHP class name.
            pub fn from_php_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($variant) => Some(NodeKind::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

node_kinds! {
    AutoEscapeNode, BlockNode, BlockReferenceNode, BodyNode, CaptureNode,
    ConfigNode, DeprecatedNode, DoNode, EmbedNode, EmptyNode, FlushNode,
    ForElseNode, ForLoopNode, ForNode, IfNode, ImportNode, IncludeNode,
    MacroDeclarationNode, MacroNode, MacrosNode, ModuleNode, Nodes, PrintNode,
    SandboxNode, SetNode, TextNode, TypeNode, TypesNode, WithNode,
    CheckSecurityNode, CheckSecurityCallNode, CheckToStringNode,
    ArrayExpression, ArrowFunctionExpression, BlockReferenceExpression,
    CoalescedValueExpression,
    ConditionalTernary, ConstantExpression, EmptyExpression, GetAttrExpression,
    ListExpression, MacroReferenceExpression, ParentExpression,
    ContextVariable, AssignContextVariable, LocalVariable, MacroVariable,
    AssignMacroVariable,
    FilterExpression, DefaultFilter, EscapeFilter, RawFilter,
    FunctionExpression, EnumCasesFunction, EnumFunction, RenderSandboxedFunction,
    TestExpression, ConstantTest, DefinedTest, DivisiblebyTest, EvenTest,
    NonStringCoercingInputTest, NullTest, OddTest, SameAsFalseTest, SameAsTrueTest, SameasTest,
    TrueTest,
    NegUnary, NotUnary, PosUnary, SpreadUnary, StringCastUnary,
    AddBinary, AndBinary, BitwiseAndBinary, BitwiseOrBinary, BitwiseXorBinary,
    ConcatBinary, DivBinary, ElvisBinary, EndsWithBinary, EqualBinary,
    FloorDivBinary, GreaterBinary, GreaterEqualBinary, HasEveryBinary,
    HasSomeBinary, InBinary, LessBinary, LessEqualBinary, MatchesBinary,
    ModBinary, MulBinary, NotEqualBinary, NotInBinary, NotSameAsBinary,
    NullCoalesceBinary, ObjectDestructuringSetBinary, OrBinary, PowerBinary,
    RangeBinary, SameAsBinary, SequenceDestructuringSetBinary, SetBinary,
    SpaceshipBinary, StartsWithBinary, SubBinary, XorBinary,
}

impl NodeKind {
    /// `instanceof BinaryInterface`.
    pub fn is_binary(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            AddBinary
                | AndBinary
                | BitwiseAndBinary
                | BitwiseOrBinary
                | BitwiseXorBinary
                | ConcatBinary
                | DivBinary
                | ElvisBinary
                | EndsWithBinary
                | EqualBinary
                | FloorDivBinary
                | GreaterBinary
                | GreaterEqualBinary
                | HasEveryBinary
                | HasSomeBinary
                | InBinary
                | LessBinary
                | LessEqualBinary
                | MatchesBinary
                | ModBinary
                | MulBinary
                | NotEqualBinary
                | NotInBinary
                | NotSameAsBinary
                | NullCoalesceBinary
                | ObjectDestructuringSetBinary
                | OrBinary
                | PowerBinary
                | RangeBinary
                | SameAsBinary
                | SequenceDestructuringSetBinary
                | SetBinary
                | SpaceshipBinary
                | StartsWithBinary
                | SubBinary
                | XorBinary
        )
    }

    /// `instanceof UnaryInterface`.
    pub fn is_unary(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            NegUnary | NotUnary | PosUnary | SpreadUnary | StringCastUnary
        )
    }

    /// `instanceof TestExpression` (including its subclasses).
    pub fn is_test(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            TestExpression
                | ConstantTest
                | DefinedTest
                | DivisiblebyTest
                | EvenTest
                | NonStringCoercingInputTest
                | NullTest
                | OddTest
                | SameAsFalseTest
                | SameAsTrueTest
                | SameasTest
                | TrueTest
        )
    }

    /// `instanceof FilterExpression` (including its subclasses).
    pub fn is_filter(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            FilterExpression | DefaultFilter | EscapeFilter | RawFilter
        )
    }

    /// `instanceof FunctionExpression` (including its subclasses).
    pub fn is_function(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            FunctionExpression | EnumCasesFunction | EnumFunction | RenderSandboxedFunction
        )
    }

    /// `instanceof NameExpression` (`ContextVariable` and its subclass).
    pub fn is_name(self) -> bool {
        matches!(
            self,
            NodeKind::ContextVariable | NodeKind::AssignContextVariable
        )
    }

    /// `instanceof TempNameExpression` (`LocalVariable`, `MacroVariable`).
    pub fn is_temp_name(self) -> bool {
        matches!(self, NodeKind::LocalVariable | NodeKind::MacroVariable)
    }

    /// `instanceof AbstractExpression`.
    pub fn is_expression(self) -> bool {
        use NodeKind::*;
        self.is_binary()
            || self.is_unary()
            || self.is_test()
            || self.is_filter()
            || self.is_function()
            || self.is_name()
            || self.is_temp_name()
            || matches!(
                self,
                ArrayExpression
                    | ArrowFunctionExpression
                    | BlockReferenceExpression
                    | CoalescedValueExpression
                    | ConditionalTernary
                    | ConstantExpression
                    | EmptyExpression
                    | GetAttrExpression
                    | ListExpression
                    | MacroReferenceExpression
                    | ParentExpression
                    | AssignMacroVariable
            )
    }

    /// `instanceof SupportDefinedTestInterface`.
    pub fn supports_defined_test(self) -> bool {
        use NodeKind::*;
        self.is_name()
            || self.is_function()
            || matches!(
                self,
                ArrayExpression
                    | BlockReferenceExpression
                    | ConstantExpression
                    | GetAttrExpression
                    | MacroReferenceExpression
            )
    }

    /// `instanceof ReturnPrimitiveTypeInterface` (bool, number, string, array).
    pub fn returns_primitive(self) -> bool {
        use NodeKind::*;
        self.is_test()
            || matches!(
                self,
                ConstantExpression
                    | ArrayExpression
                    | NotUnary
                    | AddBinary
                    | AndBinary
                    | BitwiseAndBinary
                    | BitwiseOrBinary
                    | BitwiseXorBinary
                    | ConcatBinary
                    | DivBinary
                    | EndsWithBinary
                    | EqualBinary
                    | FloorDivBinary
                    | GreaterBinary
                    | GreaterEqualBinary
                    | HasEveryBinary
                    | HasSomeBinary
                    | InBinary
                    | LessBinary
                    | LessEqualBinary
                    | MatchesBinary
                    | ModBinary
                    | MulBinary
                    | NotEqualBinary
                    | NotInBinary
                    | NotSameAsBinary
                    | OrBinary
                    | PowerBinary
                    | RangeBinary
                    | SameAsBinary
                    | SpaceshipBinary
                    | StartsWithBinary
                    | SubBinary
                    | XorBinary
            )
    }

    /// `instanceof NodeOutputInterface`.
    pub fn is_output(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            PrintNode | IncludeNode | EmbedNode | TextNode | BlockReferenceNode
        )
    }

    /// `instanceof NodeCaptureInterface`.
    pub fn is_capture(self) -> bool {
        matches!(self, NodeKind::SetNode)
    }

    /// `instanceof ConfigNode` (`MacroDeclarationNode` extends it).
    pub fn is_config(self) -> bool {
        matches!(self, NodeKind::ConfigNode | NodeKind::MacroDeclarationNode)
    }

    /// `instanceof IncludeNode` (`EmbedNode` extends it).
    pub fn is_include(self) -> bool {
        matches!(self, NodeKind::IncludeNode | NodeKind::EmbedNode)
    }

    /// `Node::class === get_class($node)` or `instanceof Nodes`: a plain container.
    pub fn is_container(self) -> bool {
        matches!(self, NodeKind::Nodes)
    }
}
