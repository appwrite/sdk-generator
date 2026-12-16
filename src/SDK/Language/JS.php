<?php

namespace Appwrite\SDK\Language;

use Utopia\OpenAPI\Model\ArraySchema;
use Utopia\OpenAPI\Model\ObjectSchema;
use Utopia\OpenAPI\Model\Operation;
use Utopia\OpenAPI\Model\Parameter;
use Utopia\OpenAPI\Model\ParameterLocation;
use Utopia\OpenAPI\Model\ReferenceSchema;
use Utopia\OpenAPI\Model\Schema;
use Utopia\OpenAPI\Model\StringSchema;
use Utopia\OpenAPI\Specification;
use Override;
use Appwrite\SDK\Language;
use Closure;
use stdClass;
use Twig\TwigFilter;

abstract class JS extends Language
{
    /** Prettier's default print width, mirrored by the generated .prettierrc. */
    protected const int PRINT_WIDTH = 80;

    /**
     * The widest lone argument Prettier will keep beside its callee.
     *
     * When an assignment's right-hand side is a call with a single argument,
     * Prettier breaks after the `=` and leaves the call intact rather than
     * exploding the argument list — but only while that argument is short
     * enough to be worth carrying. The cutoff is fitted to Prettier's observed
     * output rather than derived from its layout algorithm, and holds for every
     * generated call site across the Web, Node, and React Native SDKs.
     */
    protected const int HUGGABLE_ARGUMENT_WIDTH = 20;

    protected $params = [
        'npmPackage' => 'packageName',
    ];

    public function setNPMPackage(string $name): self
    {
        $this->setParam('npmPackage', $name);

        return $this;
    }

    /**
     * Get Language Keywords List
     */
    public function getKeywords(): array
    {
        return [
            'abstract',
            'arguments',
            'await', // new in ECMAScript 5 and 6.
            'boolean',
            'break',
            'byte',
            'case',
            'catch',
            'char',
            'class', // new in ECMAScript 5 and 6.
            'console',
            'const',
            'continue',
            'debugger',
            'default',
            'delete',
            'do',
            'double',
            'else',
            'enum', // new in ECMAScript 5 and 6.
            'eval',
            'export', // new in ECMAScript 5 and 6.
            'extends', // new in ECMAScript 5 and 6.
            'false',
            'final',
            'finally',
            'float',
            'for',
            'function',
            'goto',
            'if',
            'implements',
            'import', // new in ECMAScript 5 and 6.
            'in',
            'instanceof',
            'int',
            'interface',
            'let', // new in ECMAScript 5 and 6.
            'long',
            'native',
            'new',
            'null',
            'package',
            'private',
            'protected',
            'public',
            'return',
            'short',
            'static',
            'super', // new in ECMAScript 5 and 6.
            'switch',
            'synchronized',
            'this',
            'throw',
            'throws',
            'transient',
            'true',
            'try',
            'typeof',
            'var',
            'void',
            'volatile',
            'while',
            'with',
            'yield',
            'path'
        ];
    }

    public function getIdentifierOverrides(): array
    {
        return [];
    }

    public function getTypeName(Schema|Parameter $parameter, ?Specification $spec = null): string
    {
        $schema = $this->getSchema($parameter);
        $model = $this->getSchemaModel($parameter);
        if ($model !== null) {
            $type = $this->toPascalCase($model);
            return $schema instanceof ArraySchema ? $type . '[]' : $type;
        }
        return match ($this->getSchemaType($parameter)) {
            self::TYPE_INTEGER, self::TYPE_NUMBER => 'number',
            self::TYPE_STRING => 'string',
            self::TYPE_BOOLEAN => 'boolean',
            self::TYPE_ARRAY => $this->isUntypedNestedArray($parameter, $schema)
                ? 'any[][]'
                : $this->getTypeName($this->getArraySchema($parameter) ?? $schema) . '[]',
            self::TYPE_FILE => 'File',
            self::TYPE_OBJECT => 'object',
            default => 'any',
        };
    }

    #[Override]
    public function keepsOpenEnumType(): bool
    {
        return true;
    }

    protected function getEnumTypeName(Schema|Parameter $parameter, ?Specification $spec = null): ?string
    {
        $schema = $this->getSchema($parameter);
        $enumSchema = $this->getEnumSchema($parameter);
        if ($enumSchema->enum === []) {
            return null;
        }

        $type = $this->toPascalCase($this->getSchemaEnumName($parameter, $spec));
        if (!$this->isOpenStringEnum($parameter)) {
            return $schema instanceof ArraySchema ? $type . '[]' : $type;
        }

        $type .= ' | (string & {})';
        return $schema instanceof ArraySchema ? '(' . $type . ')[]' : $type;
    }

    /**
     * Render an `if (...)` guard, breaking one operand per line when the
     * single-line form exceeds the print width.
     *
     * @param array<int, string> $operands
     */
    protected function formatGuard(array $operands, int $indent, string $operator = '&&'): string
    {
        $operands = array_values(array_filter(array_map(trim(...), $operands), fn(string $o): bool => $o !== ''));
        $pad = str_repeat(' ', $indent);
        $glue = ' ' . $operator . ' ';
        $oneLine = $pad . 'if (' . implode($glue, $operands) . ') {';

        if (mb_strlen($oneLine) <= self::PRINT_WIDTH) {
            return 'if (' . implode($glue, $operands) . ') {';
        }

        $inner = $pad . str_repeat(' ', 4);

        return "if (\n" . $inner . implode(' ' . $operator . "\n" . $inner, $operands) . "\n" . $pad . ') {';
    }

    /**
     * Render the guard that rejects a missing required argument.
     *
     * A required path parameter also rejects the empty string: it would
     * disappear from the interpolated URL and silently turn, say, a fetch of
     * one deployment into a listing of all of them. Only the empty string is
     * rejected — `'0'`, `0` and `false` are legitimate identifiers — and only
     * for plain string parameters, since an enum-typed argument cannot be
     * compared to `''` without a TypeScript error.
     */
    protected function formatRequiredGuard(Parameter $parameter, string $variable, int $indent): string
    {
        $operands = ['typeof ' . $variable . " === 'undefined'"];

        if ($this->rejectsEmptyValue($parameter)) {
            $operands[] = $variable . " === ''";
        }

        return $this->formatGuard($operands, $indent, '||');
    }

    private function rejectsEmptyValue(Parameter $parameter): bool
    {
        $schema = $this->getSchema($parameter);

        return $parameter->location === ParameterLocation::PATH
            && $schema instanceof StringSchema
            && $schema->format !== 'binary'
            && !$this->isStringEnum($parameter);
    }

    /**
     * Render the `new Client()` setup chain for a documentation example.
     *
     * Prettier collapses a single-call chain onto one line (breaking the
     * argument out when it overflows) and keeps a multi-call chain broken.
     *
     * @param array<int, array{call: string, argument: string, comment: string}> $calls
     */
    protected function formatClientChain(array $calls, string $constructor = 'new Client()'): string
    {
        if ($calls === []) {
            return 'const client = ' . $constructor . ';';
        }

        if (count($calls) === 1) {
            $call = $calls[0];
            $comment = $call['comment'] === '' ? '' : ' // ' . $call['comment'];
            $oneLine = 'const client = ' . $constructor . '.' . $call['call']
                . "('" . $call['argument'] . "');";

            if (mb_strlen($oneLine) <= self::PRINT_WIDTH) {
                return $oneLine . $comment;
            }

            return 'const client = ' . $constructor . '.' . $call['call'] . "(\n    '"
                . $call['argument'] . "',\n);" . $comment;
        }

        $lines = 'const client = ' . $constructor;
        $last = array_key_last($calls);
        foreach ($calls as $key => $call) {
            $comment = $call['comment'] === '' ? '' : ' // ' . $call['comment'];
            $lines .= "\n    ." . $call['call'] . "('" . $call['argument'] . "')"
                . ($key === $last ? ';' : '') . $comment;
        }

        return $lines;
    }

    /**
     * Render a call expression, breaking one argument per line when the
     * single-line form exceeds the print width.
     *
     * @param array<int, string> $arguments
     */
    protected function formatArgumentList(string $callee, array $arguments, int $indent, string $suffix = ';', int $prefixWidth = 0): string
    {
        $arguments = array_values(array_filter(array_map(trim(...), $arguments), fn(string $a): bool => $a !== ''));
        $oneLine = str_repeat(' ', $indent + $prefixWidth) . $callee . '(' . implode(', ', $arguments) . ')' . $suffix;

        // The caller emits no separator before this expression, so an unbroken
        // result supplies its own leading space while a broken one starts
        // cleanly on the next line instead of leaving trailing whitespace.
        $lead = $prefixWidth > 0 ? ' ' : '';

        if ($arguments === [] || mb_strlen($oneLine) <= self::PRINT_WIDTH) {
            return $lead . $callee . '(' . implode(', ', $arguments) . ')' . $suffix;
        }

        // A single short argument does not earn its own line: Prettier breaks
        // after the assignment instead and leaves the call intact. It only
        // explodes the list once an argument is long enough to be worth it.
        if (
            $prefixWidth > 0
            && count($arguments) === 1
            && mb_strlen($arguments[0]) <= self::HUGGABLE_ARGUMENT_WIDTH
        ) {
            $hung = str_repeat(' ', $indent + 4) . $callee . '(' . $arguments[0] . ')' . $suffix;

            // Breaking after the assignment only helps if the call then fits.
            if (mb_strlen($hung) <= self::PRINT_WIDTH) {
                return "\n" . $hung;
            }

            // Otherwise Prettier does both: it breaks after the assignment and
            // still explodes the argument onto its own line.
            $deep = str_repeat(' ', $indent + 8);

            return "\n" . str_repeat(' ', $indent + 4) . $callee . "(\n"
                . $deep . $arguments[0] . ",\n"
                . str_repeat(' ', $indent + 4) . ')' . $suffix;
        }

        $inner = str_repeat(' ', $indent + 4);
        $body = '';
        foreach ($arguments as $argument) {
            $body .= $inner . $argument . ",\n";
        }

        return $lead . $callee . "(\n" . $body . str_repeat(' ', $indent) . ')' . $suffix;
    }

    /**
     * Render a simple assignment, moving the right-hand side onto its own
     * indented line when the single-line form exceeds the print width.
     */
    protected function formatAssignment(string $lhs, string $rhs, int $indent): string
    {
        $oneLine = str_repeat(' ', $indent) . $lhs . ' = ' . $rhs . ';';

        if (mb_strlen($oneLine) <= self::PRINT_WIDTH) {
            return $lhs . ' = ' . $rhs . ';';
        }

        return $lhs . " =\n" . str_repeat(' ', $indent + 4) . $rhs . ';';
    }

    /**
     * Render one `key: value` entry of a documentation example, wrapping it the
     * way Prettier would when the single-line form overflows the print width.
     */
    protected function formatExampleEntry(string $key, string $value, string $comment, int $indent = 4): string
    {
        $pad = str_repeat(' ', $indent);
        $oneLine = $pad . $key . ': ' . $value . ',';
        if (mb_strlen($oneLine) <= self::PRINT_WIDTH || str_contains($value, "\n")) {
            return $key . ': ' . $value . ',' . $comment;
        }

        // An array literal breaks one element per line; anything else moves the
        // value onto its own indented line.
        if (str_starts_with($value, '[') && str_ends_with($value, ']')) {
            $body = '';
            foreach ($this->splitTopLevel(mb_substr($value, 1, -1)) as $item) {
                $body .= '        ' . $item . ",\n";
            }

            return $key . ": [\n" . $body . '    ],' . $comment;
        }

        // An object literal expands one member per line, the same way an array
        // expands its elements.
        if (str_starts_with($value, '{ ') && str_ends_with($value, ' }')) {
            $members = $this->splitTopLevel(mb_substr($value, 2, -2));
            if (count($members) > 1) {
                $body = '';
                foreach ($members as $member) {
                    $body .= $pad . '    ' . $member . ",\n";
                }

                return $key . ": {\n" . $body . $pad . '},' . $comment;
            }
        }

        // Moving the value onto its own line trades the key's width for one
        // extra indent, so Prettier only does it when the key is wider than
        // that indent. A shorter key would gain nothing and stays inline.
        if (mb_strlen($key) <= 6) {
            return $key . ': ' . $value . ',' . $comment;
        }

        return $key . ":\n" . $pad . '    ' . $value . ',' . $comment;
    }

    /**
     * Split a list on a top-level delimiter, leaving quoted and bracketed
     * segments — and, when tracking generics, `<...>` segments — intact.
     *
     * @return array<int, string>
     */
    protected function splitTopLevel(string $body, string $delimiter = ',', bool $trackGenerics = false): array
    {
        $parts = [];
        $current = '';
        $depth = 0;
        $quote = null;
        $escaped = false;

        $chars = str_split($body);
        foreach ($chars as $index => $char) {
            if ($quote !== null) {
                $current .= $char;
                if ($escaped) {
                    $escaped = false;
                } elseif ($char === '\\') {
                    $escaped = true;
                } elseif ($char === $quote) {
                    $quote = null;
                }
                continue;
            }

            if ($char === "'" || $char === '"') {
                $quote = $char;
            } elseif (in_array($char, ['{', '[', '('], true)) {
                $depth++;
            } elseif (in_array($char, ['}', ']', ')'], true)) {
                $depth--;
            } elseif ($trackGenerics && $char === '<') {
                $depth++;
            } elseif ($trackGenerics && $char === '>' && ($chars[$index - 1] ?? '') !== '=') {
                // `=>` is an arrow, not a closing generic bracket.
                $depth--;
            }

            if ($char === $delimiter && $depth === 0) {
                if (trim($current) !== '') {
                    $parts[] = trim($current);
                }
                $current = '';
                continue;
            }

            $current .= $char;
        }

        if (trim($current) !== '') {
            $parts[] = trim($current);
        }

        return $parts;
    }

    /**
     * Render a named import, expanding it across lines when the single-line
     * form would exceed Prettier's print width.
     *
     * @param array<int, string> $names
     */
    protected function formatNamedImport(array $names, string $module): string
    {
        $names = array_values(array_filter(array_map(trim(...), $names), fn(string $n): bool => $n !== ''));
        $oneLine = 'import { ' . implode(', ', $names) . " } from '" . $module . "';";

        if (mb_strlen($oneLine) <= self::PRINT_WIDTH) {
            return $oneLine;
        }

        $body = '';
        foreach ($names as $name) {
            $body .= '    ' . $name . ",\n";
        }

        return "import {\n" . $body . "} from '" . $module . "';";
    }

    /**
     * Quote a string the way Prettier would: single quotes unless the value
     * itself contains one and no double quote.
     *
     * Control characters must be re-escaped. The example arrives as JSON, so
     * `json_decode` has already turned sequences like `\n` into real control
     * characters, and emitting one raw would produce an unterminated string
     * literal that Prettier cannot even parse.
     */
    protected function getStringLiteral(string $value): string
    {
        $quote = str_contains($value, "'") && !str_contains($value, '"') ? '"' : "'";

        // NUL deliberately has no `\0` shorthand here: `\0` followed by a digit
        // forms a legacy octal escape, which is a SyntaxError in strict mode and
        // silently decodes to the wrong character otherwise. `\x00` is always safe.
        $escaped = str_replace(
            ["\\", "\n", "\r", "\t", "\v", "\f", "\x08", "\u{2028}", "\u{2029}"],
            ['\\\\', '\\n', '\\r', '\\t', '\\v', '\\f', '\\b', '\\u2028', '\\u2029'],
            $value,
        );

        // Any remaining C0/C1 control character has no shorthand escape.
        $escaped = preg_replace_callback(
            '/[\x00-\x1F\x7F]/u',
            static fn(array $match): string => sprintf('\\x%02X', ord($match[0])),
            $escaped,
        ) ?? $escaped;

        if ($quote === "'") {
            $escaped = str_replace("'", "\\'", $escaped);
        }

        return $quote . $escaped . $quote;
    }

    /**
     * The example for a number or boolean param the spec gives no example: `null` only where the
     * param accepts it, otherwise its spec default, so the snippet compiles under strict types.
     */
    protected function getScalarExampleFallback(Schema|Parameter $param): string
    {
        $schema = $this->getSchema($param);
        if ($schema->nullable) {
            return 'null';
        }
        if (\is_scalar($schema->default)) {
            return (string) \json_encode($schema->default);
        }

        return $this->getSchemaType($param) === self::TYPE_BOOLEAN ? 'false' : '0';
    }

    protected function getResponseDefaults(Operation $method, Specification $spec, int $indent): string
    {
        $type = $this->getMethodType($method, $spec);
        if ($type === self::METHOD_TYPE_LOCATION || $type === self::METHOD_TYPE_WEB_AUTH || $this->isTextResponse($method, $spec) || $this->isStreamResponse($method)) {
            return '';
        }

        $shapes = [];
        foreach ($method->responses as $code => $response) {
            if (!\str_starts_with((string) $code, '2')) {
                continue;
            }
            foreach ($response->content as $mediaType) {
                if ($mediaType->schema !== null) {
                    $shapes[] = $this->getDefaultsShape($mediaType->schema, $spec);
                }
            }
        }
        $shapes = \array_values(\array_unique($shapes, SORT_REGULAR));
        if (\count($shapes) !== 1 || $shapes[0] === null) {
            return '';
        }
        $root = $shapes[0];

        $models = [];
        $pending = [$this->getShapeModel($root)];
        while (($name = \array_shift($pending)) !== null) {
            $model = $spec->schemas[$name] ?? null;
            if (isset($models[$name]) || !$model instanceof ObjectSchema) {
                continue;
            }
            $models[$name] = ['defaults' => [], 'properties' => []];
            foreach ($model->properties as $key => $property) {
                $default = $this->getModelDefault($property, \in_array($key, $model->required, true));
                if ($default !== null) {
                    // An empty `{}` default decodes to `[]`; keep it an object unless the field is a list
                    if ($default === [] && !$property instanceof ArraySchema) {
                        $default = new stdClass();
                    }
                    $models[$name]['defaults'][$key] = fn(int $indent, int $used): string => $this->getFittedLiteral($default, $indent, $used);
                }
                $shape = $this->getDefaultsShape($property, $spec);
                if ($shape !== null) {
                    $models[$name]['properties'][$key] = $shape;
                    $pending[] = $this->getShapeModel($shape);
                }
            }
        }

        $filled = \array_keys(\array_filter($models, static fn(array $model): bool => $model['defaults'] !== []));
        do {
            $count = \count($filled);
            foreach ($models as $name => $model) {
                if (!\in_array($name, $filled, true) && \array_any($model['properties'], fn(string|array $shape): bool => \in_array($this->getShapeModel($shape), $filled, true))) {
                    $filled[] = $name;
                }
            }
        } while (\count($filled) !== $count);

        if (!\in_array($this->getShapeModel($root), $filled, true)) {
            return '';
        }

        $entries = [];
        foreach ($models as $name => $model) {
            if (!\in_array($name, $filled, true)) {
                continue;
            }
            $properties = \array_filter($model['properties'], fn(string|array $shape): bool => \in_array($this->getShapeModel($shape), $filled, true));
            $entries[$name] = \array_filter([
                'defaults' => $model['defaults'],
                'properties' => \array_map($this->renderShape(...), $properties),
            ], static fn(array $branch): bool => $branch !== []);
        }

        return $this->renderObject(['root' => $this->renderShape($root), 'models' => $entries], $indent);
    }

    /** @return string|array{items: string|array<string, mixed>}|null */
    private function getDefaultsShape(Schema $schema, Specification $spec): string|array|null
    {
        if ($schema instanceof ArraySchema) {
            $items = $this->getDefaultsShape($schema->items, $spec);
            return $items === null ? null : ['items' => $items];
        }
        if (!$schema instanceof ReferenceSchema) {
            return null;
        }

        $name = $this->normalizeSchemaReference($schema->reference);
        return ($spec->schemas[$name] ?? null) instanceof ObjectSchema ? $name : null;
    }

    /** @param string|array{items: string|array<string, mixed>} $shape */
    private function getShapeModel(string|array $shape): string
    {
        return \is_string($shape) ? $shape : $this->getShapeModel($shape['items']);
    }

    /**
     * @param string|array{items: string|array<string, mixed>} $shape
     * @return string|array{items: string|array<string, mixed>}
     */
    private function renderShape(string|array $shape): string|array
    {
        return \is_string($shape) ? $this->getStringLiteral($shape) : ['items' => $this->renderShape($shape['items'])];
    }

    /** @param array<string, mixed> $object */
    private function renderObject(array $object, int $indent): string
    {
        $padding = \str_repeat(' ', $indent + 4);
        $lines = [];
        foreach ($object as $key => $value) {
            $key = $this->getObjectKeyLiteral((string) $key);
            $value = match (true) {
                $value instanceof Closure => $value($indent + 4, \mb_strwidth($key) + 2),
                \is_array($value) => $this->renderObject($value, $indent + 4),
                default => $value,
            };
            $lines[] = $padding . $key . ': ' . $value . ',';
        }

        return "{\n" . \implode("\n", $lines) . "\n" . \str_repeat(' ', $indent) . '}';
    }

    private function getFittedLiteral(mixed $value, int $indent, int $used): string
    {
        $literal = $this->getLiteral($value);
        if ($indent + $used + \mb_strwidth($literal) + 1 <= self::PRINT_WIDTH) {
            return $literal;
        }

        $padding = \str_repeat(' ', $indent + 4);
        $closing = "\n" . \str_repeat(' ', $indent);
        if (\is_array($value) && \array_is_list($value) && $value !== []) {
            if (\array_all($value, static fn(mixed $item): bool => \is_int($item) || \is_float($item))) {
                $lines = [];
                $line = '';
                foreach ($value as $item) {
                    $item = $this->getLiteral($item) . ',';
                    if ($line !== '' && \mb_strwidth($padding . $line . ' ' . $item) > self::PRINT_WIDTH) {
                        $lines[] = $padding . $line;
                        $line = $item;
                        continue;
                    }
                    $line = $line === '' ? $item : $line . ' ' . $item;
                }
                $lines[] = $padding . $line;

                return "[\n" . \implode("\n", $lines) . $closing . ']';
            }

            $items = \array_map(fn(mixed $item): string => $padding . $this->getFittedLiteral($item, $indent + 4, 0) . ',', $value);

            return "[\n" . \implode("\n", $items) . $closing . ']';
        }
        if ((array) $value !== [] && ($value instanceof stdClass || \is_array($value))) {
            $members = [];
            foreach ((array) $value as $key => $member) {
                $key = $this->getObjectKeyLiteral((string) $key);
                $members[] = $padding . $key . ': ' . $this->getFittedLiteral($member, $indent + 4, \mb_strwidth($key) + 2) . ',';
            }

            return "{\n" . \implode("\n", $members) . $closing . '}';
        }

        return $literal;
    }

    protected function getLiteral(mixed $value): string
    {
        if ($value instanceof stdClass || (\is_array($value) && !\array_is_list($value))) {
            $members = [];
            foreach ((array) $value as $key => $member) {
                $members[] = $this->getObjectKeyLiteral((string) $key) . ': ' . $this->getLiteral($member);
            }
            return $members === [] ? '{}' : '{ ' . \implode(', ', $members) . ' }';
        }

        return match (true) {
            \is_array($value) => '[' . \implode(', ', \array_map($this->getLiteral(...), $value)) . ']',
            \is_string($value) => $this->getStringLiteral($value),
            default => (string) \json_encode($value),
        };
    }

    /**
     * Render an object literal key, quoting it only when it is not a valid
     * ECMAScript identifier. Prettier removes redundant quotes, so emitting
     * them unconditionally would make generated output fail its own check.
     */
    protected function getObjectKeyLiteral(string $value): string
    {
        if (preg_match('/^[A-Za-z_$][A-Za-z0-9_$]*$/', $value)) {
            return $value;
        }

        return $this->getStringLiteral($value);
    }

    #[Override]
    public function getFilters(): array
    {
        return [
            new TwigFilter('caseEnumKey', fn(string $value): string => $this->toPascalCase($value)),
            new TwigFilter('jsGuard', fn(array $operands, int $indent = 8, string $operator = '&&'): string => $this->formatGuard($operands, $indent, $operator), ['is_safe' => ['html']]),
            new TwigFilter('jsRequiredGuard', fn(Parameter $parameter, string $variable, int $indent = 8): string => $this->formatRequiredGuard($parameter, $variable, $indent), ['is_safe' => ['html']]),
            new TwigFilter('jsClientChain', fn(array $calls, string $constructor = 'new Client()'): string => $this->formatClientChain($calls, $constructor), ['is_safe' => ['html']]),
            new TwigFilter('jsArgs', fn(string $callee, array $arguments, int $indent = 8, string $suffix = ';', int $prefixWidth = 0): string => $this->formatArgumentList($callee, $arguments, $indent, $suffix, $prefixWidth), ['is_safe' => ['html']]),
            new TwigFilter('jsAssign', fn(string $lhs, string $rhs, int $indent = 8): string => $this->formatAssignment($lhs, $rhs, $indent), ['is_safe' => ['html']]),
            new TwigFilter('jsExampleEntry', fn(string $key, string $value, string $comment = '', int $indent = 4): string => $this->formatExampleEntry($key, $value, $comment, $indent), ['is_safe' => ['html']]),
            new TwigFilter('jsImport', fn(array $names, string $module): string => $this->formatNamedImport($names, $module), ['is_safe' => ['html']]),
            new TwigFilter('trimLines', fn(string $value): string => preg_replace('/[ \t]+$/m', '', $value) ?? $value),
            new TwigFilter('jsString', fn(?string $value): string => $this->getStringLiteral($value ?? ''), ['is_safe' => ['html']]),
            new TwigFilter('jsKey', fn(string $value): string => $this->getObjectKeyLiteral($value), ['is_safe' => ['html']]),
            new TwigFilter('responseDefaults', fn(Operation $method, Specification $spec, int $indent): string => $this->getResponseDefaults($method, $spec, $indent), ['is_safe' => ['html']]),
            new TwigFilter('enumExample', function (Schema|Parameter $param): string {
                $schema = $this->getSchema($param);
                $enumSchema = $this->getEnumSchema($param);
                $enumValues = $enumSchema->enum;
                if ($enumValues === []) {
                    return '';
                }

                $enumKeys = $this->resolveEnumKeys($param);
                $enumName = $this->toPascalCase(($enumSchema instanceof StringSchema ? $enumSchema->enumName : null) ?? ($param instanceof Parameter ? $param->name : $enumSchema->title ?? ''));
                $example = $this->getSchemaExample($param);
                $isArray = $schema instanceof ArraySchema;
                $prefix = $this->getPermissionPrefix();

                $resolveKey = function ($value) use ($enumValues, $enumKeys): string {
                    $index = array_search($value, $enumValues, true);
                    if ($index !== false && isset($enumKeys[$index]) && $enumKeys[$index] !== '') {
                        return $this->toPascalCase($enumKeys[$index]);
                    }
                    if ($index !== false && isset($enumValues[$index])) {
                        return $this->toPascalCase($enumValues[$index]);
                    }
                    $fallback = $enumKeys[0] ?? $enumValues[0] ?? $value;
                    return $this->toPascalCase((string)$fallback);
                };

                if ($isArray) {
                    $values = [];
                    if (is_string($example) && $example !== '') {
                        $decoded = json_decode($example, true);
                        if (is_array($decoded)) {
                            $values = $decoded;
                        }
                    } elseif (is_array($example)) {
                        $values = $example;
                    }

                    if ($values === []) {
                        $values = [$enumValues[0]];
                    }

                    $items = array_map(fn($value): string => $prefix . $enumName . '.' . $resolveKey($value), $values);

                    return '[' . implode(', ', $items) . ']';
                }

                $value = ($example !== null && $example !== '') ? $example : $enumValues[0];
                return $prefix . $enumName . '.' . $resolveKey($value);
            }),
        ];
    }
}
