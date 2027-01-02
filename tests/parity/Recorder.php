<?php

declare(strict_types=1);

namespace Tests\Parity;

use Appwrite\SDK\Language;
use Appwrite\SDK\SDK;
use BackedEnum;
use Override;
use ReflectionFunction;
use RuntimeException;
use stdClass;
use Twig\Environment;
use Twig\Extension\CoreExtension;
use Twig\Markup;
use Twig\Node\Nodes;
use Twig\TemplateWrapper;
use Twig\TwigFilter;
use Twig\TwigFunction;
use Utopia\OpenAPI\Model\Parameter;
use Utopia\OpenAPI\Specification;

/**
 * Generates an SDK and writes JSON lines: the filters and functions there are,
 * then one line per object, call and render, so a port can replay each alone.
 *
 * Values: null, booleans and strings are literal; `{"i":1}` is an integer,
 * `{"f":"1.5"}` a float, `{"a":[[key,value],...]}` an ordered array,
 * `{"m":"..."}` safe markup and `{"o":1}` the object of that id.
 */
final class Recorder extends SDK
{
    /** @var resource|null */
    private $output;

    /** @var array<int, object> Keeps every recorded object alive, so that no id is reused. */
    private array $objects = [];

    /** @var array<int, int> */
    private array $aliases = [];

    /** @var array<string, int> */
    private array $structures = [];

    /** @var list<object> */
    private array $pending = [];

    /** @var array<string, string> */
    private array $calls = [];

    /** @var list<array{kind: string, name: string, safe: bool}> */
    private array $callables = [];

    /** @var array<string, mixed> */
    private array $context = [];

    public function __construct(Language $language, Specification $spec)
    {
        parent::__construct($language, $spec);

        $core = new CoreExtension();
        $builtin = \array_map(
            fn (TwigFilter|TwigFunction $callable): string => $callable->getName(),
            [...$core->getFilters(), ...$core->getFunctions()],
        );
        $source = $this->twig;
        $this->twig = new Environment($source->getLoader(), ['debug' => true]);

        foreach ([...$source->getFilters(), ...$source->getFunctions()] as $callable) {
            if (\in_array($callable->getName(), [...$builtin, 'dump', 'escape', 'e', 'raw'], true)) {
                continue;
            }
            $this->wrap($callable);
        }
    }

    public function record(string $target, string $path): void
    {
        $output = \fopen($path, 'w');
        if ($output === false) {
            throw new RuntimeException("Could not open {$path}");
        }
        $this->output = $output;
        $this->write(['type' => 'callables', 'callables' => $this->callables]);
        $this->generate($target);
        \fclose($output);
        $this->output = null;
    }

    #[Override]
    protected function render(TemplateWrapper $template, string $target, string $destination, ?string $block, array $params = [], bool $minify = false): void
    {
        $set = [];
        foreach ($params as $name => $value) {
            if (!\array_key_exists($name, $this->context) || $this->context[$name] !== $value) {
                $set[] = [$name, $this->encode($value)];
            }
        }
        $unset = \array_keys(\array_diff_key($this->context, $params));
        $this->context = $params;
        $this->flush();

        $path = $this->resolveDestination($target, $destination, $params);
        parent::render($template, $target, $destination, $block, $params, $minify);

        $this->write([
            'type' => 'render',
            'template' => $template->getTemplateName(),
            'destination' => $destination,
            'path' => \substr($path, \strlen($target) + 1),
            'set' => $set,
            'unset' => $unset,
        ]);
    }

    private function wrap(TwigFilter|TwigFunction $callable): void
    {
        $name = $callable->getName();
        $original = $callable->getCallable();
        if (!\is_callable($original)) {
            return;
        }
        // Twig calls filters without strict types, and some rely on the conversion.
        $function = new ReflectionFunction($original(...));
        $kind = $callable instanceof TwigFilter ? 'filter' : 'function';
        $safe = $callable->getSafe(new Nodes()) ?? [];
        $this->callables[] = ['kind' => $kind, 'name' => $name, 'safe' => $safe !== []];
        $recorded = function (mixed ...$arguments) use ($function, $kind, $name): mixed {
            $result = $function->invokeArgs($arguments);
            $this->call($kind, $name, \array_values($arguments), $result);

            return $result;
        };

        if ($callable instanceof TwigFilter) {
            $this->twig->addFilter(new TwigFilter($name, $recorded, ['is_safe' => $safe]));
        } else {
            $this->twig->addFunction(new TwigFunction($name, $recorded, ['is_safe' => $safe]));
        }
    }

    /**
     * @param list<mixed> $arguments
     */
    private function call(string $kind, string $name, array $arguments, mixed $result): void
    {
        $arguments = \array_map($this->encode(...), $arguments);
        $result = $this->encode($result);
        $key = \md5(\serialize([$kind, $name, $arguments]), true);
        $digest = \md5(\serialize($result), true);

        if (isset($this->calls[$key])) {
            if ($this->calls[$key] !== $digest) {
                throw new RuntimeException("The {$kind} {$name} returned two results for the same arguments");
            }

            return;
        }

        $this->calls[$key] = $digest;
        $this->write([
            'type' => 'call',
            'kind' => $kind,
            'name' => $name,
            'arguments' => $arguments,
            'result' => $result,
        ]);
        $this->flush();
    }

    private function encode(mixed $value): mixed
    {
        return match (true) {
            $value === null, \is_bool($value), \is_string($value) => $value,
            \is_int($value) => ['i' => $value],
            \is_float($value) => ['f' => \var_export($value, true)],
            \is_array($value) => ['a' => \array_map(
                fn (int|string $key, mixed $item): array => [$key, $this->encode($item)],
                \array_keys($value),
                \array_values($value),
            )],
            $value instanceof Markup => ['m' => (string) $value],
            \is_object($value) => ['o' => $this->identify($value)],
            default => throw new RuntimeException('Cannot record a ' . \get_debug_type($value)),
        };
    }

    /**
     * Filters build new parameters and plain objects on every call. They are
     * equal by content, so they share the id of the first one recorded.
     */
    private function identify(object $value): int
    {
        $id = \spl_object_id($value);
        if (isset($this->aliases[$id])) {
            return $this->aliases[$id];
        }

        $alias = $id;
        if ($value instanceof Parameter || $value instanceof stdClass) {
            $alias = $this->structures[\md5(\serialize([$value::class, $this->properties($value)]))] ??= $id;
        }

        $this->objects[$id] = $value;
        $this->aliases[$id] = $alias;
        if ($alias === $id) {
            $this->pending[] = $value;
        }

        return $alias;
    }

    /**
     * @return list<array{string, mixed}>
     */
    private function properties(object $value): array
    {
        $properties = $value instanceof BackedEnum
            ? ['name' => $value->name, 'value' => $value->value]
            : \get_object_vars($value);

        return \array_map(
            fn (int|string $name, mixed $property): array => [(string) $name, $this->encode($property)],
            \array_keys($properties),
            \array_values($properties),
        );
    }

    private function flush(): void
    {
        while (($value = \array_pop($this->pending)) !== null) {
            $this->write([
                'type' => 'object',
                'id' => \spl_object_id($value),
                'class' => $value::class,
                'properties' => $this->properties($value),
            ]);
        }
    }

    /**
     * @param array<string, mixed> $record
     */
    private function write(array $record): void
    {
        if ($this->output === null) {
            throw new RuntimeException('Call record() instead of generate()');
        }
        \fwrite($this->output, \json_encode($record, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n");
    }
}
