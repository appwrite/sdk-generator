<?php

namespace Appwrite\SDK\Language;

use Utopia\OpenAPI\Model\ArraySchema;
use Utopia\OpenAPI\Model\Operation;
use Utopia\OpenAPI\Model\Parameter;
use Utopia\OpenAPI\Model\Schema;
use Utopia\OpenAPI\Specification;
use Override;
use Appwrite\SDK\Language;
use Twig\TwigFilter;

class Rust extends Language
{
    protected const RUSTFMT_MAX_WIDTH = 100;
    protected const RUSTFMT_FN_CALL_WIDTH = 60;
    protected const RUSTFMT_CHAIN_WIDTH = 60;

    #[Override]
    public function getParams(): array
    {
        $params = parent::getParams();
        $params['cratePackage'] ??= ($params['namespace'] ?? '') ?: 'appwrite';

        return $params;
    }

    public function setCratePackage(string $name): self
    {
        $this->setParam("cratePackage", $name);

        return $this;
    }

    public function getName(): string
    {
        return "Rust";
    }

    #[Override]
    public function supportsStreams(): bool
    {
        return true;
    }

    /**
     * Get Language Keywords List
     */
    public function getKeywords(): array
    {
        return [
            "abstract",
            "as",
            "become",
            "box",
            "break",
            "const",
            "continue",
            "crate",
            "do",
            "else",
            "enum",
            "extern",
            "false",
            "final",
            "fn",
            "for",
            "if",
            "impl",
            "in",
            "let",
            "loop",
            "macro",
            "match",
            "mod",
            "move",
            "mut",
            "override",
            "priv",
            "pub",
            "ref",
            "return",
            "self",
            "static",
            "struct",
            "super",
            "trait",
            "true",
            "type",
            "typeof",
            "unsafe",
            "unsized",
            "use",
            "virtual",
            "where",
            "while",
            "yield",
            "async",
            "await",
            "dyn",
            "union",
            "gen",
            "try",
            "Self",
        ];
    }

    public function getIdentifierOverrides(): array
    {
        return [
            "type" => "r#type",
            "ref" => "r#ref",
            "move" => "r#move",
            "static" => "r#static",
            "const" => "r#const",
            "struct" => "r#struct",
            "enum" => "r#enum",
            "trait" => "r#trait",
            "impl" => "r#impl",
            "fn" => "r#fn",
            "let" => "r#let",
            "mut" => "r#mut",
            "use" => "r#use",
            "pub" => "r#pub",
            "crate" => "r#crate",
            "mod" => "r#mod",
            "super" => "r#super",
            "self" => "r#self",
            "where" => "r#where",
            "async" => "r#async",
            "gen" => "r#gen",
            "try" => "r#try",
            "Self" => "r#Self",
            "await" => "r#await",
            "loop" => "r#loop",
            "while" => "r#while",
            "for" => "r#for",
            "if" => "r#if",
            "else" => "r#else",
            "match" => "r#match",
            "return" => "r#return",
            "break" => "r#break",
            "continue" => "r#continue",
        ];
    }

    public function getFiles(): array
    {
        return [
            [
                "scope" => "default",
                "destination" => "Cargo.toml",
                "template" => "rust/Cargo.toml.twig",
            ],
            [
                "scope" => "default",
                "destination" => "README.md",
                "template" => "rust/README.md.twig",
            ],
            [
                "scope" => "method",
                "destination" => "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
                "template" => "rust/docs/example.md.twig",
            ],
            [
                "scope" => "default",
                "destination" => "CHANGELOG.md",
                "template" => "rust/CHANGELOG.md.twig",
            ],
            [
                "scope" => "default",
                "destination" => "LICENSE",
                "template" => "rust/LICENSE.twig",
            ],
            [
                "scope" => "copy",
                "destination" => ".gitignore",
                "template" => "rust/.gitignore",
            ],
            [
                "scope" => "default",
                "destination" => "src/lib.rs",
                "template" => "rust/src/lib.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/client.rs",
                "template" => "rust/src/client.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/error.rs",
                "template" => "rust/src/error.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/input_file.rs",
                "template" => "rust/src/input_file.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/query/mod.rs",
                "template" => "rust/src/query/mod.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/query/builder.rs",
                "template" => "rust/src/query/builder.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/permission.rs",
                "template" => "rust/src/permission.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/role.rs",
                "template" => "rust/src/role.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/id.rs",
                "template" => "rust/src/id.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/topic.rs",
                "template" => "rust/src/topic.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/operator.rs",
                "template" => "rust/src/operator.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/models/mod.rs",
                "template" => "rust/src/models/mod.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/services/mod.rs",
                "template" => "rust/src/services/mod.rs.twig",
            ],
            [
                "scope" => "service",
                "destination" => "src/services/{{ service.name | caseSnake }}.rs",
                "template" => "rust/src/services/service.rs.twig",
            ],

            [
                "scope" => "definition",
                "destination" => "src/models/{{ definitionName | caseSnake }}.rs",
                "template" => "rust/src/models/model.rs.twig",
            ],
            [
                "scope" => "requestModel",
                "destination" => "src/models/{{ requestModelName | caseSnake }}.rs",
                "template" => "rust/src/models/request_model.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => "src/enums/mod.rs",
                "template" => "rust/src/enums/mod.rs.twig",
            ],
            [
                "scope" => "enum",
                "destination" => "src/enums/{{ enum.title | caseSnake }}.rs",
                "template" => "rust/src/enums/enum.rs.twig",
            ],
            [
                "scope" => "default",
                "destination" => ".github/workflows/publish.yml",
                "template" => "rust/.github/workflows/publish.yml.twig",
            ],
            [
                "scope" => "copy",
                "destination" => ".github/workflows/stale.yml",
                "template" => "rust/.github/workflows/stale.yml",
            ],
            [
                "scope" => "copy",
                "destination" => ".github/workflows/autoclose.yml",
                "template" => "rust/.github/workflows/autoclose.yml",
            ],
        ];
    }

    public function getTypeName(Schema|Parameter $parameter, ?Specification $spec = null): string
    {
        $schema = $this->getSchema($parameter);
        if ($this->usesEnumType($parameter)) {
            $type = 'crate::enums::' . $this->toPascalCase($this->getSchemaEnumName($parameter, $spec));
            return $schema instanceof ArraySchema ? 'Vec<' . $type . '>' : $type;
        }

        $model = $schema instanceof ArraySchema
            ? $this->getArraySchemaModel($schema)
            : $this->getSchemaModel($schema);
        if ($model !== null) {
            $type = $model === 'any' ? 'serde_json::Value' : 'crate::models::' . $this->toPascalCase($model);
            return $schema instanceof ArraySchema ? 'Vec<' . $type . '>' : $type;
        }
        return match ($this->getSchemaType($parameter)) {
            self::TYPE_INTEGER => 'i64',
            self::TYPE_NUMBER => 'f64',
            self::TYPE_FILE => 'InputFile',
            self::TYPE_STRING => 'String',
            self::TYPE_BOOLEAN => 'bool',
            self::TYPE_OBJECT => 'serde_json::Value',
            self::TYPE_ARRAY => $this->isUntypedNestedArray($parameter, $schema)
                ? 'Vec<Vec<String>>'
                : 'Vec<' . $this->getTypeName($schema->items) . '>',
            default => 'serde_json::Value',
        };
    }

    public function getStaticAccessOperator(): string
    {
        return '::';
    }

    public function getStringQuote(): string
    {
        return '"';
    }

    public function getArrayOf(string $elements): string
    {
        return 'vec![' . $elements . ']';
    }

    public function getParamExample(Schema|Parameter $param, string $lang = ''): string
    {
        $type = $this->getSchemaType($param);
        $example = $this->getSchemaExample($param);

        $output = "";

        if ($example === null || $example === '') {
            switch ($type) {
                case self::TYPE_NUMBER:
                case self::TYPE_INTEGER:
                    $output .= "0";
                    break;
                case self::TYPE_BOOLEAN:
                    $output .= "false";
                    break;
                case self::TYPE_STRING:
                    $output .= '""';
                    break;
                case self::TYPE_OBJECT:
                    $output .= "serde_json::json!({})";
                    break;
                case self::TYPE_ARRAY:
                    $output .= "vec![]";
                    break;
                case self::TYPE_FILE:
                    $output .= 'InputFile::from_path("file.png")';
                    break;
            }
        } else {
            switch ($type) {
                case self::TYPE_NUMBER:
                case self::TYPE_INTEGER:
                    $output .= $example;
                    break;
                case self::TYPE_BOOLEAN:
                    $output .= $example ? "true" : "false";
                    break;
                case self::TYPE_STRING:
                    $output .= "\"" . addslashes((string) $example) . "\"";
                    break;
                case self::TYPE_OBJECT:
                    $output .= "serde_json::json!({})";
                    break;
                case self::TYPE_ARRAY:
                    if (\is_string($example) && $this->isPermissionString($example)) {
                        return $this->getPermissionExample($example);
                    }
                    if (\is_string($example) && $this->isQueryString($example)) {
                        return $this->getQueryExample($example, '        ');
                    }

                    $items = $this->getArraySchema($param) ?? $this->getSchema($param);

                    if (\is_string($example) && $example !== "") {
                        $decoded = json_decode($example, true);

                        if (\is_array($decoded)) {
                            $formatted = array_map(
                                fn ($value): string => $this->formatArrayItemExample($value, $items),
                                $decoded,
                            );

                            return "vec![" . implode(", ", $formatted) . "]";
                        }
                    } elseif (\is_array($example)) {
                        $formatted = array_map(
                            fn ($value): string => $this->formatArrayItemExample($value, $items),
                            $example,
                        );

                        return "vec![" . implode(", ", $formatted) . "]";
                    }

                    if (preg_match('/^\[(.*)]$/s', (string) $example, $match)) {
                        $example = $match[1];
                    }
                    $output .= "vec![" . $example . "]";
                    break;
                case self::TYPE_FILE:
                    $output .= 'InputFile::from_path("file.png")';
                    break;
            }
        }

        return $output;
    }

    #[Override]
    public function getPermissionExample(string $example): string
    {
        $permissions = [];

        foreach ($this->extractPermissionParts($example) as $permission) {
            $action = $this->transformPermissionAction($permission["action"]);
            $roleName = $this->transformPermissionRole($permission["role"]);
            $roleId = $permission["id"] ?? null;
            $innerRole = $permission["innerRole"] ?? null;

            if ($roleId === null && str_contains($roleName, "/")) {
                [$roleName, $innerRole] = explode("/", $roleName, 2);
            }

            $roleExpr = match ($roleName) {
                "any" => "Role::any()",
                "guests" => "Role::guests()",
                "users" => "Role::users(" . ($innerRole !== null ? 'Some("' . addslashes($innerRole) . '")' : "None") . ")",
                "user" => 'Role::user("' . addslashes((string)$roleId) . '", ' . ($innerRole !== null ? 'Some("' . addslashes($innerRole) . '")' : "None") . ")",
                "team" => 'Role::team("' . addslashes((string)$roleId) . '", ' . ($innerRole !== null ? 'Some("' . addslashes($innerRole) . '")' : "None") . ")",
                "member" => 'Role::member("' . addslashes((string)$roleId) . '")',
                "label" => 'Role::label("' . addslashes((string)$roleId) . '")',
                default => 'Role::from("' . addslashes($roleName) . '")',
            };

            $permissions[] = "Permission::{$action}({$roleExpr}).to_string()";
        }

        return $this->getArrayOf(implode(", ", $permissions));
    }

    protected function getInputType(Schema|Parameter $property, ?Specification $spec = null): string
    {
        return match ($type = $this->getTypeName($property, $spec)) {
            'String' => 'impl Into<String>',
            'Vec<String>' => 'impl IntoIterator<Item = impl Into<String>>',
            default => $type,
        };
    }

    protected function getParamValue(Schema|Parameter $property, string $paramName, ?Specification $spec = null): string
    {
        return match ($this->getTypeName($property, $spec)) {
            'String' => $paramName . '.into()',
            'Vec<String>' => $paramName . '.into_iter().map(|s| s.into()).collect::<Vec<String>>()',
            default => $paramName,
        };
    }

    protected function getReturnType(Operation $method, Specification $spec): string
    {
        if ($this->isTextResponse($method, $spec)) {
            return 'crate::error::Result<String>';
        }
        if ($this->isStreamResponse($method)) {
            return 'crate::error::Result<crate::client::EventStream>';
        }

        return match ($this->getMethodType($method, $spec)) {
            Language::METHOD_TYPE_WEB_AUTH => 'crate::error::Result<String>',
            Language::METHOD_TYPE_LOCATION => 'crate::error::Result<Vec<u8>>',
            default => $this->getResponseReturnType($method),
        };
    }

    protected function getResponseReturnType(Operation $method): string
    {
        $models = \array_values(\array_filter(
            $this->getOperationResponseModels($method),
            static fn(string $model): bool => $model !== 'any',
        ));
        if (\count($models) > 1) {
            return 'crate::error::Result<serde_json::Value>';
        }
        if ($models !== []) {
            return 'crate::error::Result<crate::models::' . $this->toPascalCase($models[0]) . '>';
        }

        // Response content determines whether a body exists, independently
        // of the default Accept header used for content negotiation.
        return $this->getProducedTypes($method) === []
            ? 'crate::error::Result<()>'
            : 'crate::error::Result<serde_json::Value>';
    }

    /** @return list<string> */
    protected function getProducedTypes(Operation $method): array
    {
        $produces = [];
        foreach ($method->responses as $response) {
            foreach (\array_keys($response->content) as $contentType) {
                if ($contentType !== '' && !\in_array($contentType, $produces, true)) {
                    $produces[] = $contentType;
                }
            }
        }
        return $produces;
    }

    #[Override]
    public function getFilters(): array
    {
        return [
            new TwigFilter(
                "rustdocComment",
                function ($value, $indent = 0): string {
                    $value = trim((string) $value);
                    $value = explode("\n", $value);
                    $indent = \str_repeat(" ", $indent);
                    foreach ($value as $key => $line) {
                        $trimmed = trim($line);
                        $value[$key] = $trimmed === ''
                            ? "///"
                            : "/// " . wordwrap($trimmed, 75, "\n" . $indent . "/// ");
                    }
                    return implode("\n" . $indent, $value);
                },
                ["is_safe" => ["html"]],
            ),
            new TwigFilter("rustfmtFn", fn(array $params, int $indent, string $prefix, string $returnType): string => $this->rustfmtFn($indent, $prefix, $params, $returnType), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtCall", fn(array $args, int $indent, string $callee, string $terminator = ';'): string => $this->rustfmtCall($indent, $callee, $args, $terminator), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtClientAwait", fn(array $args, int $indent, string $method): string => $this->rustfmtClientAwait($indent, $method, $args), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtPath", fn(array $replaces, int $indent, string $path): string => $this->rustfmtPath($indent, $path, $replaces), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtMatchArm", fn(string $value, int $indent, string $pattern): string => $this->rustfmtMatchArm($indent, $pattern, $value), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtAssign", fn(string $rhs, int $indent, string $lhs, string $terminator = ';'): string => $this->rustfmtAssign($indent, $lhs, $rhs, $terminator), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtChain", fn(string $suffix, int $indent, string $receiver): string => $this->rustfmtChain($indent, $receiver, $suffix), ["is_safe" => ["html"]]),
            new TwigFilter("rustfmtHeaderInsert", fn(string $valueExpr, int $indent, string $key): string => $this->rustfmtHeaderInsert($indent, $key, $valueExpr), ["is_safe" => ["html"]]),
            new TwigFilter("propertyType", fn(Schema $property, ?Specification $spec = null, string $generic = "serde_json::Value"): string => $this->getTypeName($property, $spec)),
            new TwigFilter("returnType", fn(Operation $method, Specification $spec, string $namespace, string $generic = "serde_json::Value"): string => $this->getReturnType($method, $spec)),
            new TwigFilter("caseEnumKey", fn(string $value): string => $this->toPascalCase($value)),
            new TwigFilter("docsArgumentExample", function (Schema|Parameter $param, string $crateName): string {
                if ($this->shouldOmitExample($param)) {
                    return 'None';
                }

                if ($this->getSchemaType($param) === self::TYPE_FILE) {
                    $value = $this->toCaseSnake($param instanceof Parameter ? $param->name : 'file');
                    if (isset($this->getIdentifierOverrides()[$value])) {
                        $value = $this->getIdentifierOverrides()[$value];
                    }
                } elseif ($this->getEnumSchema($param)->enum !== []) {
                    $schema = $this->getSchema($param);
                    $enumSchema = $this->getEnumSchema($param);
                    $enumName = $this->toPascalCase($this->getSchemaEnumName($param));
                    $example = $this->getSchemaExample($param) ?? $enumSchema->enum[0];

                    // An array parameter carries its example as a JSON string,
                    // so every member has to be resolved separately — searching
                    // for the whole string finds nothing and silently renders
                    // enum[0] instead.
                    $members = [$example];
                    if ($schema instanceof ArraySchema) {
                        $decoded = \is_string($example) ? \json_decode($example, true) : $example;
                        $members = \is_array($decoded) && $decoded !== [] ? $decoded : [$enumSchema->enum[0] ?? $example];
                    }

                    $keys = $this->resolveEnumKeys($param);
                    $variants = [];
                    foreach ($members as $member) {
                        $index = \array_search($member, $enumSchema->enum, true);

                        // An example that is not one of the enum's values names
                        // no variant, so fall back to the first member rather
                        // than inventing one from the example text.
                        $key = match (true) {
                            $index !== false && ($keys[$index] ?? '') !== '' => $keys[$index],
                            $index !== false => $enumSchema->enum[$index],
                            default => $keys[0] ?? $enumSchema->enum[0] ?? $member,
                        };
                        if ((string) $key === '') {
                            continue;
                        }
                        $variants[] = $crateName . '::enums::' . $enumName . '::' . $this->toPascalCase((string) $key);
                    }

                    $value = $schema instanceof ArraySchema
                        ? 'vec![' . \implode(', ', $variants) . ']'
                        : ($variants[0] ?? '');
                } else {
                    $value = $this->getParamExample($param);
                }
                $required = $param instanceof Parameter && $param->required;
                return $required && !$this->getSchema($param)->nullable ? $value : "Some({$value})";
            }, ["is_safe" => ["html"]]),
            new TwigFilter("inputType", fn(Schema|Parameter $property, ?Specification $spec = null, string $generic = "serde_json::Value"): string => $this->getInputType($property, $spec)),
            new TwigFilter("paramValue", fn(Schema|Parameter $property, string $paramName, ?Specification $spec = null): string => $this->getParamValue($property, $paramName, $spec), ["is_safe" => ["html"]]),
            new TwigFilter("rustDefault", fn(Schema $property, ?Specification $spec = null): string => $this->getRustDefault($property, $spec), ["is_safe" => ["html"]]),
            new TwigFilter("rustType", fn($value): string|array => str_replace(['&lt;', '&gt;'], ['<', '>'], $value), ["is_safe" => ["html"]]),
            new TwigFilter("rustCrateName", fn($value): string|array => str_replace('-', '_', $value)),
            new TwigFilter("stripProtocol", fn($value): string|array => str_replace(['https://', 'http://'], '', $value)),
        ];
    }

    /**
     * Layout a function signature the way rustfmt 1.88 does at max_width 100.
     *
     * @param list<string> $params
     */
    protected function rustfmtFn(int $indent, string $prefix, array $params, string $returnType): string
    {
        $pad = str_repeat(' ', $indent);
        $joined = implode(', ', $params);
        $suffix = $returnType === '' ? ' {' : ' -> ' . $returnType . ' {';
        $one = $pad . $prefix . '(' . $joined . ')' . $suffix;
        if (strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        $lines = [$pad . $prefix . '('];
        foreach ($params as $param) {
            $lines[] = $pad . '    ' . $param . ',';
        }
        $lines[] = $pad . ')' . $suffix;

        return implode("\n", $lines);
    }

    /**
     * Layout a function call the way rustfmt 1.88 does (fn_call_width 60, max_width 100).
     *
     * @param list<string> $args
     */
    protected function rustfmtCall(int $indent, string $callee, array $args, string $terminator = ';'): string
    {
        $pad = str_repeat(' ', $indent);
        $joined = implode(', ', $args);
        $one = $pad . $callee . '(' . $joined . ')' . $terminator;
        if (strlen($joined) <= self::RUSTFMT_FN_CALL_WIDTH && strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        $inner = str_repeat(' ', $indent + 4);
        $lines = [$pad . $callee . '('];
        foreach ($args as $arg) {
            $lines[] = $inner . $this->rustfmtJsonArg($indent + 4, $arg) . ',';
        }
        $lines[] = $pad . ')' . $terminator;

        return implode("\n", $lines);
    }

    /**
     * rustfmt wraps method chains inside `json!(...)` when they exceed chain_width.
     */
    protected function rustfmtJsonArg(int $argIndent, string $arg): string
    {
        $prefix = 'json!(';
        $marker = '.into_iter().map(|s| s.into()).collect::<Vec<String>>()';
        if (!str_starts_with($arg, $prefix) || !str_ends_with($arg, ')')) {
            return $arg;
        }

        $inner = substr($arg, strlen($prefix), -1);
        if (!str_ends_with($inner, $marker) || strlen($inner) <= self::RUSTFMT_CHAIN_WIDTH) {
            return $arg;
        }

        $receiver = substr($inner, 0, -strlen($marker));
        $innerPad = str_repeat(' ', $argIndent + 4);

        return $prefix . $receiver . "\n"
            . $innerPad . ".into_iter()\n"
            . $innerPad . ".map(|s| s.into())\n"
            . $innerPad . '.collect::<Vec<String>>())';
    }

    /**
     * Layout `self.client.<method>(...).await` as a rustfmt method chain.
     *
     * @param list<string> $args
     */
    protected function rustfmtClientAwait(int $indent, string $method, array $args): string
    {
        $pad = str_repeat(' ', $indent);
        $inner = str_repeat(' ', $indent + 4);
        $joined = implode(', ', $args);
        $call = '.' . $method . '(' . $joined . ')';
        if (strlen($joined) <= self::RUSTFMT_FN_CALL_WIDTH && strlen($inner . $call) <= self::RUSTFMT_MAX_WIDTH) {
            $callLine = $inner . $call;
        } else {
            $argPad = str_repeat(' ', $indent + 8);
            $lines = [$inner . '.' . $method . '('];
            foreach ($args as $arg) {
                $lines[] = $argPad . $arg . ',';
            }
            $lines[] = $inner . ')';
            $callLine = implode("\n", $lines);
        }

        return $pad . "self.client\n" . $callLine . "\n" . $inner . '.await';
    }

    /**
     * Layout `let path = "...".to_string().replace(...)` the way rustfmt 1.88 does.
     *
     * @param list<string> $replaces Each entry starts with `.replace(...)`
     */
    protected function rustfmtPath(int $indent, string $path, array $replaces): string
    {
        $pad = str_repeat(' ', $indent);
        $pathLit = '"' . $path . '"';
        if ($replaces === []) {
            return $pad . 'let path = ' . $pathLit . '.to_string();';
        }

        $parts = [];
        foreach ($replaces as $replace) {
            if (preg_match('/^\.replace\("([^"]+)", (.+)\)$/', $replace, $match) !== 1) {
                $parts[] = ['kind' => 'raw', 'raw' => $replace];
                continue;
            }
            $parts[] = ['kind' => 'replace', 'key' => $match[1], 'expr' => $match[2]];
        }

        $oneLineReplaces = '';
        $allOneLine = true;
        foreach ($parts as $part) {
            if ($part['kind'] !== 'replace' || strlen('"' . $part['key'] . '", ' . $part['expr']) > self::RUSTFMT_FN_CALL_WIDTH) {
                $allOneLine = false;
                break;
            }
            $oneLineReplaces .= '.replace("' . $part['key'] . '", ' . $part['expr'] . ')';
        }

        $rhsOne = $pathLit . '.to_string()' . $oneLineReplaces;
        $fullOne = $pad . 'let path = ' . $rhsOne . ';';
        if ($allOneLine && strlen($rhsOne) <= self::RUSTFMT_CHAIN_WIDTH && strlen($fullOne) <= self::RUSTFMT_MAX_WIDTH) {
            return $fullOne;
        }

        if (count($parts) === 1 && $parts[0]['kind'] === 'replace') {
            $joined = '"' . $parts[0]['key'] . '", ' . $parts[0]['expr'];
            $collapsedChain = $pathLit . '.to_string().replace(';
            $prefix = $pad . 'let path = ' . $collapsedChain;
            if (
                strlen($joined) > self::RUSTFMT_FN_CALL_WIDTH
                && strlen($collapsedChain) <= self::RUSTFMT_CHAIN_WIDTH
                && strlen($prefix) <= self::RUSTFMT_MAX_WIDTH
            ) {
                return $prefix . "\n"
                    . $this->rustfmtReplaceArgLines($indent + 4, $parts[0]['key'], $parts[0]['expr'])
                    . $pad . ');';
            }
        }

        $letLine = $pad . 'let path = ' . $pathLit;
        if (strlen($letLine) > self::RUSTFMT_MAX_WIDTH) {
            $chainIndent = $indent + 8;
            $lines = [$pad . 'let path =', $pad . '    ' . $pathLit];
        } else {
            $chainIndent = $indent + 4;
            $lines = [$letLine];
        }

        $chainPad = str_repeat(' ', $chainIndent);
        $lines[] = $chainPad . '.to_string()';
        foreach ($parts as $i => $part) {
            $terminator = $i === array_key_last($parts) ? ';' : '';
            if ($part['kind'] === 'raw') {
                $lines[] = $chainPad . $part['raw'] . $terminator;
                continue;
            }
            $lines[] = $this->rustfmtReplaceSegment($chainIndent, $part['key'], $part['expr'], $terminator);
        }

        return implode("\n", $lines);
    }

    protected function rustfmtReplaceSegment(int $dotIndent, string $key, string $expr, string $terminator): string
    {
        $pad = str_repeat(' ', $dotIndent);
        $joined = '"' . $key . '", ' . $expr;
        $one = $pad . '.replace(' . $joined . ')' . $terminator;
        if (strlen($joined) <= self::RUSTFMT_FN_CALL_WIDTH && strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        return $pad . ".replace(\n"
            . $this->rustfmtReplaceArgLines($dotIndent + 4, $key, $expr)
            . $pad . ')' . $terminator;
    }

    protected function rustfmtReplaceArgLines(int $argIndent, string $key, string $expr): string
    {
        $argPad = str_repeat(' ', $argIndent);

        return $argPad . '"' . $key . "\",\n"
            . $argPad . $this->rustfmtChainExpr($argIndent, $expr) . ",\n";
    }

    /**
     * rustfmt splits long method chains onto one call per line (chain_width 60).
     */
    protected function rustfmtChainExpr(int $indent, string $expr): string
    {
        if (strlen($expr) <= self::RUSTFMT_CHAIN_WIDTH) {
            return $expr;
        }

        // A call taking one argument too long for its line, such as
        // `&Client::encode_path(&self.client...)`: rustfmt puts the argument
        // on its own lines inside the call, with a trailing comma.
        $argument = $this->rustfmtSingleCallArgument($expr);
        if ($argument !== null) {
            $callee = substr($expr, 0, strlen($expr) - strlen($argument) - 1);

            return $callee . "\n"
                . str_repeat(' ', $indent + 4) . $this->rustfmtChainExpr($indent + 4, $argument) . ",\n"
                . str_repeat(' ', $indent) . ')';
        }

        $segments = preg_split('/(?=\.[A-Za-z_])/', $expr, -1, PREG_SPLIT_NO_EMPTY);
        if ($segments === false || count($segments) < 2) {
            return $expr;
        }

        $inner = str_repeat(' ', $indent + 4);

        return $segments[0] . "\n" . $inner . implode("\n" . $inner, array_slice($segments, 1));
    }

    /**
     * The argument of `path(argument)` when the expression is exactly one
     * call of a plain path with one argument, or null otherwise.
     */
    protected function rustfmtSingleCallArgument(string $expr): ?string
    {
        if (preg_match('/^&?[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\(/', $expr, $match) !== 1 || !str_ends_with($expr, ')')) {
            return null;
        }

        $argument = substr($expr, strlen($match[0]), -1);
        $depth = 0;
        $quoted = false;
        for ($i = 0, $length = strlen($argument); $i < $length; $i++) {
            $char = $argument[$i];
            if ($quoted) {
                if ($char === '\\') {
                    $i++;
                } elseif ($char === '"') {
                    $quoted = false;
                }
                continue;
            }
            if ($char === '"') {
                $quoted = true;
            } elseif ($char === '(') {
                $depth++;
            } elseif ($char === ')' && --$depth < 0) {
                return null;
            } elseif ($char === ',' && $depth === 0) {
                return null;
            }
        }

        return $depth === 0 && !$quoted ? $argument : null;
    }

    protected function rustfmtMatchArm(int $indent, string $pattern, string $value): string
    {
        $pad = str_repeat(' ', $indent);
        $one = $pad . $pattern . ' => "' . $value . '",';
        if (strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        return $pad . $pattern . " => {\n"
            . $pad . '    "' . $value . "\"\n"
            . $pad . '}';
    }

    protected function rustfmtAssign(int $indent, string $lhs, string $rhs, string $terminator = ';'): string
    {
        $pad = str_repeat(' ', $indent);
        $one = $pad . $lhs . ' = ' . $rhs . $terminator;
        if (strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        return $pad . $lhs . " =\n" . $pad . '    ' . $rhs . $terminator;
    }

    protected function rustfmtChain(int $indent, string $receiver, string $suffix): string
    {
        $pad = str_repeat(' ', $indent);
        $one = $pad . $receiver . $suffix;
        if (strlen($receiver . $suffix) <= self::RUSTFMT_CHAIN_WIDTH && strlen($one) <= self::RUSTFMT_MAX_WIDTH) {
            return $one;
        }

        return $pad . $receiver . "\n" . $pad . '    ' . $suffix;
    }

    protected function rustfmtHeaderInsert(int $indent, string $key, string $valueExpr): string
    {
        $args = ['"' . $key . '"', $valueExpr];
        $joined = implode(', ', $args);
        $chainInsert = str_repeat(' ', $indent + 4) . '.insert(' . $joined . ');';
        if (strlen($joined) <= self::RUSTFMT_FN_CALL_WIDTH && strlen($chainInsert) <= self::RUSTFMT_MAX_WIDTH) {
            $pad = str_repeat(' ', $indent);

            return $pad . "next.config\n"
                . $pad . "    .headers\n"
                . $chainInsert;
        }

        return $this->rustfmtCall($indent, 'next.config.headers.insert', $args);
    }

    protected function getRustDefault(Schema $property, ?Specification $spec = null): string
    {
        $value = $this->getModelDefault($this->getSchema($property), true);
        $json = is_array($value) && $this->getSchemaType($property) === self::TYPE_OBJECT
            ? $this->getRustJsonMap($value)
            : $this->getRustJson($value);

        return match ($this->getTypeName($property, $spec)) {
            'String' => $json . '.to_string()',
            'i64', 'bool' => $json,
            'f64' => is_float($value) ? $json : $json . '.0',
            'serde_json::Value' => 'serde_json::json!(' . $json . ')',
            default => 'serde_json::from_value(serde_json::json!(' . $json . ')).unwrap()',
        };
    }

    protected function getRustJson(mixed $value): string
    {
        return match (true) {
            is_string($value) => $this->getRustString($value),
            is_array($value) && array_is_list($value) => '[' . implode(', ', array_map($this->getRustJson(...), $value)) . ']',
            is_array($value) => $this->getRustJsonMap($value),
            default => json_encode($value, JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR),
        };
    }

    protected function getRustJsonMap(array $value): string
    {
        $pairs = [];
        foreach ($value as $key => $item) {
            $pairs[] = $this->getRustString((string) $key) . ': ' . $this->getRustJson($item);
        }

        return '{' . implode(', ', $pairs) . '}';
    }

    protected function getRustString(string $value): string
    {
        $escaped = preg_replace_callback(
            '/[\\\\"\x00-\x1f\x7f]/',
            static fn(array $match): string => match ($match[0]) {
                '\\' => '\\\\',
                '"' => '\\"',
                "\n" => '\\n',
                "\r" => '\\r',
                "\t" => '\\t',
                "\0" => '\\0',
                default => sprintf('\\u{%02x}', ord($match[0])),
            },
            $value,
        );

        return '"' . $escaped . '"';
    }

    /**
     * Snake-case using the same algorithm as the caseSnake Twig filter (SDK.php),
     * so PHP-generated variable references match template-generated declarations.
     */
    protected function toCaseSnake(string $value): string
    {
        preg_match_all('!([A-Za-z][A-Z0-9]*(?=$|[A-Z][a-z0-9])|[A-Za-z][a-z0-9]+)!', $value, $matches);
        $ret = $matches[0];

        foreach ($ret as &$match) {
            $match = $match === strtoupper($match)
                ? strtolower($match)
                : lcfirst($match);
        }

        return implode('_', $ret);
    }

    protected function formatArrayItemExample(mixed $value, Schema $items): string
    {
        $itemType = $this->getSchemaType($items);

        return match ($itemType) {
            self::TYPE_INTEGER, self::TYPE_NUMBER => (string)$value,
            self::TYPE_BOOLEAN => $value ? "true" : "false",
            self::TYPE_OBJECT => "serde_json::json!(" . json_encode($value, JSON_UNESCAPED_SLASHES) . ")",
            self::TYPE_STRING => '"' . addslashes((string)$value) . '"' . ".into()",
            default => match (true) {
                \is_string($value) => '"' . addslashes($value) . '"' . ".into()",
                \is_bool($value) => $value ? "true" : "false",
                \is_int($value), \is_float($value) => (string)$value,
                \is_array($value) => "serde_json::json!(" . json_encode($value, JSON_UNESCAPED_SLASHES) . ")",
                default => "serde_json::Value::Null",
            },
        };
    }

    #[Override]
    public function postGenerate(string $target): void
    {
        $legacy = $target . '/src/query.rs';
        if (\is_file($legacy) && \is_dir($target . '/src/query')) {
            \unlink($legacy);
        }
    }

    #[Override]
    protected function getQueryCall(string $method, string $arguments, string $lang = ''): string
    {
        return 'Query::' . \strtolower((string) \preg_replace('/(?<!^)[A-Z]/', '_$0', $method)) . '(' . $arguments . ').to_string()';
    }

    #[Override]
    protected function getQueryListDelimiters(string $lang = ''): array
    {
        return ['vec![', ']'];
    }

    #[Override]
    protected function hasQueryTrailingComma(string $lang = ''): bool
    {
        return true;
    }
}
