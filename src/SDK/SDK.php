<?php

namespace Appwrite\SDK;

use UnexpectedValueException;
use Utopia\OpenAPI\Model\AnySchema;
use Utopia\OpenAPI\Model\ArraySchema;
use Utopia\OpenAPI\Model\BooleanSchema;
use Utopia\OpenAPI\Model\CompositeSchema;
use MatthiasMullie\Minify\JS;
use MatthiasMullie\Minify\CSS;
use Appwrite\SDK\Extension\Appwrite;
use Exception;
use Throwable;
use Utopia\OpenAPI\Model\Composition;
use Utopia\OpenAPI\Model\Discriminator;
use Utopia\OpenAPI\Model\IntegerSchema;
use Utopia\OpenAPI\Model\MediaType;
use Utopia\OpenAPI\Model\NumberSchema;
use Utopia\OpenAPI\Model\ObjectSchema;
use Utopia\OpenAPI\Model\Operation;
use Utopia\OpenAPI\Model\Parameter;
use Utopia\OpenAPI\Model\ParameterLocation;
use Utopia\OpenAPI\Model\ReferenceSchema;
use Utopia\OpenAPI\Model\RequestBody;
use Utopia\OpenAPI\Model\Response;
use Utopia\OpenAPI\Model\Schema;
use Utopia\OpenAPI\Model\SecurityScheme;
use Utopia\OpenAPI\Model\SecuritySchemeType;
use Utopia\OpenAPI\Model\StringSchema;
use Utopia\OpenAPI\Model\Tag;
use Utopia\OpenAPI\Specification;
use Twig\Environment;
use Twig\Error\LoaderError;
use Twig\Error\RuntimeError;
use Twig\Error\SyntaxError;
use Twig\Extension\DebugExtension;
use Twig\Loader\FilesystemLoader;
use Twig\TemplateWrapper;
use Twig\TwigFilter;
use Twig_Error_Loader;
use Twig_Error_Syntax;

class SDK
{
    private const string MULTIPART_MEDIA_TYPE = 'multipart/form-data';

    /**
     * What a name or value from the spec may contain, by role. Templates print
     * these as identifiers (a model property is a field name in TypeScript,
     * Kotlin and Swift) or between quotes (paths, header names, enum values,
     * the endpoint) without escaping, so a quote, backslash, `$`, backtick or
     * line break in one would be code in the generated SDK. The `D` modifier
     * keeps `$` from accepting a final line break.
     */
    private const array SAFE = [
        'name' => '/^[A-Za-z0-9_-]+$/D',
        'field' => '/^\$?[A-Za-z0-9_-]+$/D',
        'path' => '/^\/[A-Za-z0-9_\/{}.~:@!()+,;=-]*$/D',
        'url' => '/^https?:\/\/[^\s"\'`\\\\$\p{Cc}\x{2028}\x{2029}]+$/Du',
        'title' => '/^[A-Za-z0-9 _-]+$/D',
        'version' => '/^[A-Za-z0-9.+_-]*$/D',
        'media' => '/^(?:[A-Za-z0-9!#&*+.^_|~-]+\/[A-Za-z0-9!#&*+.^_|~-]+(?: *; *[A-Za-z0-9!#&*+.^_|~-]+=[A-Za-z0-9!#&*+.^_|~-]+)*)?$/D',
    ];

    /** Characters an enum value may not contain, for the same reason. */
    private const string UNSAFE_ENUM_VALUE = '/["\'`\\\\$]|[\p{Cc}\x{2028}\x{2029}]/u';

    /**
     * Enum names are cased into type names, but some templates also print them
     * raw inside line comments, so they may not hold a line break. The spec
     * uses titles such as `teams.read` and `Côte d'Ivoire`, so nothing else
     * is refused.
     */
    private const string UNSAFE_ENUM_NAME = '/[\p{Cc}\x{2028}\x{2029}]/u';

    protected ?Environment $twig = null;

    protected array $defaultHeaders = [];

    protected array $params = [
        'namespace' => '',
        'name' => '',
        'description' => '',
        'shortDescription' => '',
        'version' => '',
        'platform' => '',
        'license' => '',
        'licenseContent' => '',
        'gitURL' => '',
        'gitRepo' => '',
        'gitRepoName' => '',
        'gitUserName' => '',
        'coverImage' => '',
        'logo' => '',
        'url' => '',
        'warning' => '',
        'gettingStarted' => '',
        'readme' => '',
        'changelog' => '',
        'examples' => '',
        'test' => 'false'
    ];

    protected array $excludeRules = [
        'services' => [],
        'methods' => [],
        'definitions' => []
    ];

    protected ?array $excludeIndex = null;

    protected ?array $filteredServicesCache = null;

    protected ?array $filteredModelDataCache = null;

    /** @var array<string, list<Operation>>|null */
    protected ?array $operationsByServiceCache = null;

    protected array $schemaNames = [];

    protected array $requiredSchemas = [];

    protected array $schemaEnumNames = [];

    protected array $multipartSchemas = [];

    /**
     * SDK constructor.
     */
    public function __construct(protected Language $language, protected Specification $spec)
    {
        $this->validate();
        $this->indexSchemas();
        $this->twig = new Environment(new FilesystemLoader(__DIR__ . '/../../templates'), [
            'debug' => true
        ]);

        /**
         * Add language-specific functions
         */
        foreach ($this->language->getFunctions() as $function) {
            $this->twig->addFunction($function);
        }

        /**
         * Add language specific filters
         */
        foreach ($this->language->getFilters() as $filter) {
            $this->twig->addFilter($filter);
        }

        $this->twig->addExtension(new DebugExtension());

        $this->twig->addFilter(new TwigFilter('caseLower', fn($value): string => strtolower((string)$value)));
        $this->twig->addFilter(new TwigFilter('caseUpper', fn($value): string => strtoupper((string)$value)));
        $this->twig->addFilter(new TwigFilter('caseUcfirst', fn(?string $value): string => ucfirst($this->helperCamelCase($value))));
        $this->twig->addFilter(new TwigFilter('caseUcwords', fn($value): string => ucwords((string) $value, " -_")));
        $this->twig->addFilter(new TwigFilter('caseLcfirst', fn($value): string => lcfirst((string)$value)));
        $this->twig->addFilter(new TwigFilter('caseCamel', fn(?string $value): string => $this->helperCamelCase($value)));
        $this->twig->addFilter(new TwigFilter('caseDash', fn($value): string => str_replace([' ', '_'], '-', strtolower((string) preg_replace('/([a-zA-Z])(?=[A-Z])/', '$1-', (string) $value)))));
        $this->twig->addFilter(new TwigFilter('caseKebab', function ($value): string {
            $value = preg_replace('/(?<!^)([A-Z][a-z]|(?<=[a-z])[^a-z\s_]|(?<=[A-Z])\d)/', '-$1', (string) $value);
            $value = str_replace(['_', ' '], '-', strtolower((string) $value));
            return trim((string) preg_replace('/-+/', '-', $value), '-');
        }));
        $this->twig->addFilter(new TwigFilter('caseSlash', fn($value): string => str_replace([' ', '_', '.'], '/', strtolower((string) preg_replace('/([a-zA-Z])(?=[A-Z])/', '$1/', (string) $value)))));
        $this->twig->addFilter(new TwigFilter('caseDot', fn($value): string => str_replace([' ', '_'], '.', strtolower((string) preg_replace('/([a-zA-Z])(?=[A-Z])/', '$1.', (string) $value)))));
        $this->twig->addFilter(new TwigFilter('caseSnake', function ($value): string {
            preg_match_all('!([A-Za-z][A-Z0-9]*(?=$|[A-Z][a-z0-9])|[A-Za-z][a-z0-9]+)!', (string) $value, $matches);
            $ret = $matches[0];
            foreach ($ret as &$match) {
                $match = $match === strtoupper($match)
                    ? strtolower($match)
                    : lcfirst($match);
            }
            return implode('_', $ret);
        }));
        $this->twig->addFilter(new TwigFilter('caseJson', fn($value) => (is_array($value)) ? json_encode($value) : $value, ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('typeName', fn(Schema|Parameter $value, ?Specification $spec = null): string => $this->language->getTypeName($value, $spec ?? $this->spec), ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('getValidResponseModels', fn(Operation $value): array => $this->getValidResponseModels($value)));
        $this->twig->addFilter(new TwigFilter('omitExample', fn(Schema|Parameter $value): bool => $this->language->shouldOmitExample($value)));
        $this->twig->addFilter(new TwigFilter('paramExample', fn(Schema|Parameter $value): string => $this->language->isOpenStringEnum($value)
            ? $this->language->getSuggestedEnumExample($value)
            : $this->language->getParamExample($value), ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('methodName', fn(Operation $operation): string => $this->language->getMethodName($operation)));
        $this->twig->addFilter(new TwigFilter('methodType', fn(Operation $operation): string|false => $this->language->getMethodType($operation, $this->spec)));
        $this->twig->addFilter(new TwigFilter('textResponse', fn(Operation $operation): bool => $this->language->isTextResponse($operation, $this->spec)));
        $this->twig->addFilter(new TwigFilter('streamResponse', fn(Operation $operation): bool => $this->language->isStreamResponse($operation)));
        $this->twig->addFilter(new TwigFilter('parameters', fn(Operation $operation, string $location = 'all'): array => $this->getOperationParameters($operation, $location)));
        $this->twig->addFilter(new TwigFilter('responseModel', fn(Operation $operation): string => $this->getResponseModel($operation)));
        $this->twig->addFilter(new TwigFilter('responseModels', fn(Operation $operation): array => $this->getValidResponseModels($operation)));
        $this->twig->addFilter(new TwigFilter('schemaName', fn(Schema $schema): string => $this->getSchemaName($schema)));
        $this->twig->addFilter(new TwigFilter('schemaType', fn(Schema|Parameter $value): string => $this->getSchemaType($value)));
        $this->twig->addFilter(new TwigFilter('schemaModel', fn(Schema|Parameter $value): string => $this->getSchemaModel($value)));
        $this->twig->addFilter(new TwigFilter('schemaModels', fn(Schema|Parameter $value): array => $this->getSchemaModels($value)));
        $this->twig->addFilter(new TwigFilter('schemaSecret', fn(Schema|Parameter $value): bool => $this->isSecret($this->getSchema($value))));
        $this->twig->addFilter(new TwigFilter('schemaRequired', fn(Schema|Parameter $value): bool => $value instanceof Parameter ? $value->required : isset($this->requiredSchemas[\spl_object_id($value)])));
        $this->twig->addFilter(new TwigFilter('schemaExample', fn(Schema|Parameter $value): mixed => $this->getSchema($value)->example));
        $this->twig->addFilter(new TwigFilter('schemaDefault', fn(Schema|Parameter $value): mixed => $this->getSchema($value)->default));
        $this->twig->addFilter(new TwigFilter('modelDefault', fn(Schema $value): mixed => $this->language->getModelDefault($value, isset($this->requiredSchemas[\spl_object_id($value)]))));
        $this->twig->addFilter(new TwigFilter('enumName', fn(Schema|Parameter $value): string => $this->getEnumName($value)));
        $this->twig->addFilter(new TwigFilter('enumKeys', fn(Schema|Parameter $value): array => $this->language->resolveEnumKeys($value)));
        $this->twig->addFilter(new TwigFilter('operations', fn(Tag $tag): array => $this->getFilteredMethods($this->getMethods($tag->name), $tag->name)));
        $this->twig->addFilter(new TwigFilter('consumes', fn(Operation $operation): array => \array_keys($operation->requestBody?->content ?? [])));
        $this->twig->addFilter(new TwigFilter('uploadIdParameter', $this->uploadIdParameter(...)));
        $this->twig->addFilter(new TwigFilter('produces', fn(Operation $operation): array => $this->getProduces($operation)));
        $this->twig->addFilter(new TwigFilter('endpoint', fn(Specification $spec): string => $spec->servers[0]->url ?? 'https://example.com'));
        $this->twig->addFilter(new TwigFilter('appwrite', fn(Operation|SecurityScheme $value, string $key, mixed $default = null): mixed => $value->extensions[Extension::APPWRITE->value][$key] ?? $default));
        $this->twig->addFilter(new TwigFilter('configKey', fn(Parameter $parameter, Operation $operation): string => $this->getParameterConfigKey($parameter, $operation)));
        $this->twig->addFilter(new TwigFilter('extension', fn(Schema|Parameter $value, string $key, mixed $default = null): mixed => $this->getSchema($value)->extensions[$key] ?? $default));
        $this->twig->addFilter(new TwigFilter('methodHeaders', fn(Operation $operation): array => $this->getMethodHeaders($operation)));
        $this->twig->addFilter(new TwigFilter('responseDiscriminator', fn(Operation $operation): array => $this->getResponseDiscriminator($operation)));
        $this->twig->addFilter(new TwigFilter('responseCases', fn(Operation $operation): array => $this->getResponseCases($operation)));
        $this->twig->addFilter(new TwigFilter('securitySchemes', fn(Operation $operation): array => $this->getOperationAuthSchemes($operation)));
        $this->twig->addFilter(new TwigFilter('locationSchemes', fn(Operation $operation): array => $this->getOperationAuthSchemes($operation, true)));
        $this->twig->addFilter(new TwigFilter('securityHeaders', fn(Operation $operation): array => $this->getOperationSecuritySchemes($operation, ParameterLocation::HEADER, false)));
        $this->twig->addFilter(new TwigFilter('securityQueries', fn(Operation $operation): array => $this->getOperationSecuritySchemes($operation, ParameterLocation::QUERY)));
        $this->twig->addFilter(new TwigFilter('schemaNullable', fn(Schema|Parameter $value): bool => !isset($this->multipartSchemas[\spl_object_id($this->getSchema($value))]) && $this->getSchema($value)->nullable));
        $this->twig->addFilter(new TwigFilter('enumValues', fn(Schema|Parameter $value): array => $this->language->isOpenStringEnum($value) && !$this->language->keepsOpenEnumType()
            ? []
            : $this->language->getEnumSchema($value)->enum));
        $this->twig->addFilter(new TwigFilter('enumSuggestions', fn(Schema|Parameter $value): array => $this->language->getEnumSchema($value)->enum));
        $this->twig->addFilter(new TwigFilter('usesEnumType', fn(Schema|Parameter $value): bool => $this->language->usesEnumType($value)));
        $this->twig->addFilter(new TwigFilter('openEnum', fn(Schema|Parameter $value): bool => $this->language->isOpenStringEnum($value)));
        $this->twig->addFilter(new TwigFilter('arraySchema', fn(Schema|Parameter $value): ?Schema => ($schema = $this->getSchema($value)) instanceof ArraySchema ? $schema->items : null));
        $this->twig->addFilter(new TwigFilter('fullPath', fn(Operation $operation): string => (\parse_url($this->spec->servers[0]->url ?? '', PHP_URL_PATH) ?: '') . $operation->path));
        $this->twig->addFilter(new TwigFilter('wrap', function ($value, int $width = 75, string $prefix = ''): string {
            $lines = explode("\n", (string) $value);
            foreach ($lines as $key => $line) {
                $lines[$key] = $prefix . wordwrap($line, $width, "\n" . $prefix);
            }
            return implode("\n", $lines);
        }, ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('escapeDollarSign', function ($value): string|array {
            $value = str_replace('\\', '\\\\', $value ?? ''); // Escape backslashes first
            $value = str_replace('"', '\\"', $value);   // Escape double quotes
            $value = str_replace('$', '\\$', $value);   // Escape dollar signs
            return $value;
        }, ['is_safe' => ['html']]));
        // Spec prose printed into a doc comment must not end it. Block comments
        // end at `*/` (and nest at `/*` in Kotlin and Swift); line comments end
        // at a line break, which is not always `\n` (Swift, Dart and Python also
        // break at `\r`, C# at U+0085, U+2028 and U+2029). Every break becomes
        // `\n`, so a template that prefixes each `\n` keeps every line commented.
        $this->twig->addFilter(new TwigFilter('escapeComment', fn($value): string => str_replace(
            ['*/', '/*', "\r\n", "\r", "\u{85}", "\u{2028}", "\u{2029}"],
            ['*\\/', '/\\*', "\n", "\n", "\n", "\n", "\n"],
            (string) $value,
        )));
        $this->twig->addFilter(new TwigFilter('html', fn($value) => $value, ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('escapeKeyword', fn(string $value): string => $language->escapeKeyword($value), ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('identifier', fn(string $value): string => $language->toIdentifier($value)));
        $this->twig->addFilter(new TwigFilter('caseHTML', fn($value) => $value, ['is_safe' => ['html']]));
        $this->twig->addFilter(new TwigFilter('removeDollarSign', fn($value): string|array => str_replace('$', '', $value)));
        $this->twig->addFilter(new TwigFilter('unescape', fn($value): string => html_entity_decode((string) $value)));
        $this->twig->addFilter(new TwigFilter('overrideIdentifier', fn($value) => $language->getIdentifierOverrides()[$value] ?? $value));
        $this->twig->addFilter(new TwigFilter('capitalizeFirst', fn($value): string => ucfirst((string) $value)));
        $this->twig->addFilter(new TwigFilter('caseSpace', fn($value): ?string => preg_replace('/([a-z])([A-Z])/', '$1 $2', (string) $value)));
        $this->twig->addFilter(new TwigFilter('caseSnakeExceptFirstDot', function ($value): string {
            $parts = explode('.', $value, 2);
            $toSnake = function ($str): string {
                preg_match_all('!([A-Za-z][A-Z0-9]*(?=$|[A-Z][a-z0-9])|[A-Za-z][a-z0-9]+)!', (string) $str, $matches);
                return implode('_', array_map(fn(string $m): string => $m === strtoupper($m) ? strtolower($m) : lcfirst($m), $matches[0]));
            };
            if (count($parts) < 2) {
                return $toSnake($value);
            }
            return $parts[0] . '.' . $toSnake($parts[1]);
        }));
        $this->twig->addFilter(new TwigFilter('hasPermissionParam', fn(array $value): bool => $this->language->hasPermissionParam($value)));
        $this->twig->addFilter(new TwigFilter('hasQueryParam', fn(array $value): bool => $this->language->hasQueryParam($value)));
        $this->twig->addFilter(new TwigFilter('stripMarkdown', function ($value): string|array|null {
            if ($value === null) {
                return '';
            }
            // Convert markdown links.
            // Absolute URLs (http/https) are preserved as "text (url)" so users
            // can copy or click them; relative links like "/docs/..." are
            // useless in a terminal, so we drop the URL and keep just the text.
            $value = preg_replace_callback(
                '/\[([^\]]+)\]\(([^)]+)\)/',
                function (array $m): string {
                    $text = $m[1];
                    $url = trim($m[2]);
                    if (preg_match('/^https?:\/\//i', $url)) {
                        return $text . ' (' . $url . ')';
                    }
                    return $text;
                },
                $value
            );
            // Remove bold **text** -> text (lazy to keep adjacent bold spans
            // separate; . doesn't cross newlines by default)
            $value = preg_replace('/\*\*(.+?)\*\*/', '$1', $value);
            // Remove bold __text__ -> text (lazy so inner underscores like
            // __user_id__ match correctly)
            $value = preg_replace('/__(.+?)__/', '$1', $value);
            return $value;
        }));
    }

    public function setDefaultHeaders(array $headers): SDK
    {
        $this->defaultHeaders = $headers;

        return $this;
    }

    public function setNamespace(string $namespace): SDK
    {
        $this->setParam('namespace', $namespace);
        $this->language->setParam('namespace', $namespace);

        return $this;
    }

    public function setName(string $name): SDK
    {
        $this->setParam('name', $name);

        return $this;
    }

    public function setDescription(string $text): SDK
    {
        $this->setParam('description', $text);

        return $this;
    }

    public function setShortDescription(string $text): SDK
    {
        $this->setParam('shortDescription', $text);

        return $this;
    }

    public function setVersion(string $version): SDK
    {
        $this->setParam('version', $version);

        return $this;
    }

    public function setPlatform(string $platform): SDK
    {
        $this->setParam('platform', $platform);
        $this->operationsByServiceCache = null;
        $this->filteredServicesCache = null;
        $this->filteredModelDataCache = null;

        return $this;
    }

    public function setLicense(string $license): SDK
    {
        $this->setParam('license', $license);

        return $this;
    }

    public function setLicenseContent(string $content): SDK
    {
        $this->setParam('licenseContent', $content);

        return $this;
    }

    public function setGitRepo(string $url): SDK
    {
        $this->setParam('gitRepo', $url);

        return $this;
    }

    public function setGitRepoName(string $name): SDK
    {
        $this->setParam('gitRepoName', $name);

        return $this;
    }

    public function setGitUserName(string $name): SDK
    {
        $this->setParam('gitUserName', $name);

        return $this;
    }

    public function setGitURL(string $url): SDK
    {
        $this->setParam('gitURL', $url);

        return $this;
    }

    public function setLogo(string $url): SDK
    {
        $this->setParam('logo', $url);

        return $this;
    }

    public function setCoverImage(string $url): SDK
    {
        $this->setParam('coverImage', $url);

        return $this;
    }

    public function setURL(string $url): SDK
    {
        $this->setParam('url', $url);

        return $this;
    }

    public function setWarning(string $message): SDK
    {
        $this->setParam('warning', $message);

        return $this;
    }

    /**
     * @param $message string
     */
    public function setGettingStarted(string $message): SDK
    {
        $this->setParam('gettingStarted', $message);

        return $this;
    }

    public function setReadme(string $text): SDK
    {
        $this->setParam('readme', $text);

        return $this;
    }

    public function setChangelog(string $text): SDK
    {
        $this->setParam('changelog', $text);

        return $this;
    }

    public function setExamples(string $text): SDK
    {
        $this->setParam('examples', $text);

        return $this;
    }

    public function setDiscord(string $channel, string $url): SDK
    {
        $this->setParam('discordChannel', $channel);
        $this->setParam('discordUrl', $url);

        return $this;
    }

    public function setTwitter(string $handle): SDK
    {
        $this->setParam('twitterHandle', $handle);

        return $this;
    }

    public function setTest(string $test): SDK
    {
        $this->setParam('test', $test);

        return $this;
    }

    public function setParam(string $key, string $value): SDK
    {
        $this->params[$key] = $value;

        return $this;
    }

    public function getParam(string $name): string
    {
        return $this->params[$name] ?? '';
    }

    public function getParams(): array
    {
        return $this->params;
    }

    /** @return array<string, Tag> */
    protected function getFilteredServices(): array
    {
        if ($this->filteredServicesCache !== null) {
            return $this->filteredServicesCache;
        }

        $services = [];
        foreach (\array_keys($this->getOperationsByService()) as $name) {
            $services[$name] = $this->spec->tags[$name] ?? new Tag($name);
        }

        foreach (array_keys($services) as $name) {
            $methods = $this->getFilteredMethods($this->getMethods($name), $name);
            if ($methods === [] || $this->isServiceExcluded($name, $methods)) {
                unset($services[$name]);
            }
        }

        return $this->filteredServicesCache = $services;
    }

    /** @return list<Operation> */
    protected function getMethods(string $service): array
    {
        return $this->getOperationsByService()[$service] ?? [];
    }

    /**
     * Expand generator-specific method aliases while keeping typed OpenAPI DTOs
     * throughout the rendering pipeline.
     *
     * @return array<string, list<Operation>>
     */
    protected function getOperationsByService(): array
    {
        if ($this->operationsByServiceCache !== null) {
            return $this->operationsByServiceCache;
        }

        $operations = [];
        foreach ($this->spec->operations() as $operation) {
            if (!$this->isAvailable($operation->extensions[Extension::APPWRITE->value][Appwrite::PLATFORMS->value] ?? null)) {
                continue;
            }

            $operation = $this->normalizePathConfig($operation);
            $aliases = $operation->extensions[Extension::APPWRITE->value][Appwrite::METHODS->value] ?? [];
            if (!\is_array($aliases) || $aliases === []) {
                foreach ($operation->tags as $serviceName) {
                    $operations[$serviceName][] = $operation;
                }
                continue;
            }

            foreach ($aliases as $alias) {
                if (!\is_array($alias) || !$this->isAvailable($alias['platforms'] ?? null)) {
                    continue;
                }

                $targets = isset($alias['namespace'])
                    ? [(string) $alias['namespace']]
                    : $operation->tags;
                foreach (\array_unique($targets) as $serviceName) {
                    $operations[$serviceName][] = $this->createAliasedOperation($operation, $alias, $serviceName);
                }
            }
        }

        return $this->operationsByServiceCache = $operations;
    }

    /**
     * Whether an `x-appwrite.platforms` list admits the platform this SDK is
     * generated for. Operations, method aliases and security schemes carry
     * one; a missing list means available everywhere, as does generating
     * without a platform.
     */
    protected function isAvailable(mixed $platforms): bool
    {
        $platform = $this->getParam('platform');

        return $platform === '' || !\is_array($platforms) || \in_array($platform, $platforms, true);
    }

    /** A security scheme by name, or null when unknown or not offered on this platform. */
    protected function getSecurityScheme(string $name): ?SecurityScheme
    {
        $scheme = $this->spec->securitySchemes[$name] ?? null;

        return $scheme instanceof SecurityScheme && $this->isAvailable($scheme->extensions[Extension::APPWRITE->value][Appwrite::PLATFORMS->value] ?? null) ? $scheme : null;
    }

    /**
     * The path parameters an operation fills from client configuration, as
     * parameter name => config key, read from `x-appwrite.config`.
     *
     * Older documents said the same thing with a path-bound security scheme
     * instead, so those are normalised into the operation block on the way in
     * and every reader downstream sees one shape.
     */
    protected function normalizePathConfig(Operation $operation): Operation
    {
        $appwrite = $operation->extensions[Extension::APPWRITE->value] ?? [];
        if (!\is_array($appwrite) || ($appwrite[Appwrite::CONFIG->value] ?? []) !== []) {
            return $operation;
        }

        $config = [];
        foreach ($operation->acceptedSecuritySchemeNames() as $schemeName) {
            $scheme = $this->getSecurityScheme($schemeName);
            if (!$scheme instanceof SecurityScheme || ($scheme->extensions[Extension::APPWRITE->value][Appwrite::LOCATION->value] ?? '') !== 'path') {
                continue;
            }
            $parameterName = (string) ($scheme->extensions[Extension::APPWRITE->value][Appwrite::PARAM->value] ?? $scheme->name ?? $schemeName);
            $config[$parameterName] = (string) ($scheme->extensions[Extension::APPWRITE->value][Appwrite::CONFIG->value] ?? $scheme->name ?? $schemeName);
        }
        if ($config === []) {
            return $operation;
        }

        $appwrite[Appwrite::CONFIG->value] = $config;
        $extensions = $operation->extensions;
        $extensions[Extension::APPWRITE->value] = $appwrite;

        return new Operation(
            id: $operation->id,
            method: $operation->method,
            path: $operation->path,
            tags: $operation->tags,
            summary: $operation->summary,
            description: $operation->description,
            deprecated: $operation->deprecated,
            parameters: $operation->parameters,
            requestBody: $operation->requestBody,
            responses: $operation->responses,
            security: $operation->security,
            servers: $operation->servers,
            externalDocumentation: $operation->externalDocumentation,
            extensions: $extensions,
        );
    }

    /** The client config key that fills a path parameter, or '' when the caller passes it. */
    protected function getParameterConfigKey(Parameter $parameter, Operation $operation): string
    {
        if ($parameter->location !== ParameterLocation::PATH) {
            return '';
        }

        $config = $operation->extensions[Extension::APPWRITE->value][Appwrite::CONFIG->value] ?? [];

        return \is_array($config) ? (string) ($config[$parameter->name] ?? '') : '';
    }

    /** @param array<string, mixed> $alias */
    protected function createAliasedOperation(Operation $operation, array $alias, string $serviceName): Operation
    {
        $methodName = (string) ($alias['name'] ?? $this->language->getMethodName($operation));
        $appwrite = $operation->extensions[Extension::APPWRITE->value] ?? [];
        $appwrite['auth'] = $alias['auth'] ?? [];
        if (isset($alias['deprecated'])) {
            $appwrite['deprecated'] = $alias['deprecated'];
        } else {
            unset($appwrite['deprecated']);
        }

        $extensions = $operation->extensions;
        $extensions[Extension::APPWRITE->value] = $appwrite;

        return new Operation(
            id: $serviceName . \ucfirst($methodName),
            method: $operation->method,
            path: $operation->path,
            tags: [$serviceName],
            summary: (string) ($alias['name'] ?? $operation->summary),
            description: (string) (($alias['description'] ?? '') !== '' ? $alias['description'] : $operation->description),
            deprecated: isset($alias['deprecated']),
            parameters: $operation->parameters,
            requestBody: $this->createAliasedRequestBody($operation->requestBody, $alias),
            responses: $this->createAliasedResponses($operation, $alias),
            security: $operation->security,
            servers: $operation->servers,
            externalDocumentation: $operation->externalDocumentation,
            extensions: $extensions,
        );
    }

    /** @param array<string, mixed> $alias */
    protected function createAliasedRequestBody(?RequestBody $requestBody, array $alias): ?RequestBody
    {
        if (!$requestBody instanceof RequestBody || empty($alias['parameters']) || !\is_array($alias['parameters'])) {
            return $requestBody;
        }

        $content = [];
        foreach ($requestBody->content as $contentType => $mediaType) {
            $schema = $mediaType->schema;
            if ($schema instanceof ObjectSchema) {
                $properties = \array_intersect_key($schema->properties, \array_flip($alias['parameters']));
                $schema = new ObjectSchema(
                    properties: $properties,
                    required: \array_values(\array_intersect($alias['required'] ?? [], \array_keys($properties))),
                    additionalProperties: $schema->additionalProperties,
                    minProperties: $schema->minProperties,
                    maxProperties: $schema->maxProperties,
                    title: $schema->title,
                    description: $schema->description,
                    nullable: $schema->nullable,
                    default: $schema->default,
                    enum: $schema->enum,
                    format: $schema->format,
                    readOnly: $schema->readOnly,
                    writeOnly: $schema->writeOnly,
                    deprecated: $schema->deprecated,
                    example: $schema->example,
                    extensions: $schema->extensions,
                );
            }
            $content[$contentType] = new MediaType(
                schema: $schema,
                example: $mediaType->example,
                examples: $mediaType->examples,
                encoding: $mediaType->encoding,
                extensions: $mediaType->extensions,
            );
        }

        return new RequestBody(
            description: $requestBody->description,
            required: $requestBody->required,
            content: $content,
            extensions: $requestBody->extensions,
        );
    }

    /** @param array<string, mixed> $alias @return array<string, Response> */
    protected function createAliasedResponses(Operation $operation, array $alias): array
    {
        if (!isset($alias['responses']) || !\is_array($alias['responses'])) {
            return $operation->responses;
        }

        $contentType = '';
        foreach ($operation->responses as $response) {
            $contentType = (string) (\array_key_first($response->content) ?? '');
            if ($contentType !== '') {
                break;
            }
        }

        $responses = [];
        foreach ($alias['responses'] as $descriptor) {
            if (!\is_array($descriptor) || !isset($descriptor['code'])) {
                continue;
            }
            if (!isset($descriptor['model'])) {
                $responses[(string) $descriptor['code']] = new Response(description: '');
                continue;
            }

            $models = \is_array($descriptor['model']) ? $descriptor['model'] : [$descriptor['model']];
            $schemas = \array_map(
                static fn(string $reference): ReferenceSchema => new ReferenceSchema($reference),
                $models,
            );
            $schema = \count($schemas) === 1
                ? $schemas[0]
                : new CompositeSchema(Composition::ONE_OF, $schemas);
            $responses[(string) $descriptor['code']] = new Response(
                description: '',
                content: [$contentType => new MediaType(schema: $schema)],
            );
        }

        return $responses;
    }

    /** @param list<Operation> $methods @return list<Operation> */
    protected function getFilteredMethods(array $methods, string $serviceName = ''): array
    {
        return \array_values(\array_filter(
            $methods,
            fn(Operation $method): bool => !$this->isClientMethod($method, $serviceName)
                && !$this->isMethodExcluded($method, $serviceName),
        ));
    }

    protected function isClientMethod(Operation $method, string $service): bool
    {
        return $service === 'ping' && $this->language->getMethodName($method) === 'get';
    }

    /** @return array<string, array<string, Operation>> */
    protected function getClientMethods(): array
    {
        $clientMethods = [];
        foreach ($this->spec->operations() as $method) {
            if (!$this->isAvailable($method->extensions[Extension::APPWRITE->value][Appwrite::PLATFORMS->value] ?? null)) {
                continue;
            }
            foreach ($method->tags as $serviceName) {
                if ($this->isClientMethod($method, $serviceName)) {
                    $clientMethods[$serviceName][$this->language->getMethodName($method)] = $method;
                }
            }
        }
        return $clientMethods;
    }

    /** @return array<string, Schema> */
    protected function getFilteredDefinitions(): array
    {
        return $this->getFilteredModelData()['definitions'];
    }

    /** @return array<string, Schema> */
    protected function getFilteredRequestModels(): array
    {
        return $this->getFilteredModelData()['requestModels'];
    }

    /** @return list<StringSchema> */
    protected function getFilteredRequestEnums(?array $filteredServices = null): array
    {
        $schemas = [];
        foreach ((array_keys($filteredServices ?? $this->getFilteredServices())) as $serviceName) {
            foreach ($this->getFilteredMethods($this->getMethods($serviceName), $serviceName) as $operation) {
                foreach ($this->getOperationParameters($operation) as $parameter) {
                    $enumSchema = $this->language->getEnumSchema($parameter);
                    if ($enumSchema->enum !== []) {
                        $schemas[] = new StringSchema(
                            title: $this->getEnumName($parameter),
                            default: $this->enumDefault($parameter, $enumSchema->enum),
                            enum: $enumSchema->enum,
                            enumKeys: $this->language->resolveEnumKeys($parameter),
                            open: $this->language->isOpenStringEnum($parameter),
                        );
                    }
                }
            }
        }
        return $this->mergeEnums($schemas);
    }

    /** @return list<StringSchema> */
    protected function getFilteredResponseEnums(?array $filteredDefinitions = null): array
    {
        return $this->modelEnums($filteredDefinitions ?? $this->getFilteredDefinitions());
    }

    /** @return list<StringSchema> */
    protected function getFilteredRequestModelEnums(?array $filteredRequestModels = null): array
    {
        return $this->modelEnums($filteredRequestModels ?? $this->getFilteredRequestModels());
    }

    /** @return list<StringSchema> */
    protected function getFilteredAllEnums(
        ?array $filteredRequestEnums = null,
        ?array $filteredRequestModelEnums = null,
        ?array $filteredResponseEnums = null,
    ): array {
        return $this->mergeEnums([
            ...($filteredRequestEnums ?? $this->getFilteredRequestEnums()),
            ...($filteredRequestModelEnums ?? $this->getFilteredRequestModelEnums()),
            ...($filteredResponseEnums ?? $this->getFilteredResponseEnums()),
        ]);
    }

    /** @param array<string, Schema> $models @return list<Schema> */
    protected function modelEnums(array $models): array
    {
        $enums = [];
        foreach ($models as $model) {
            if (!$model instanceof ObjectSchema) {
                continue;
            }
            foreach ($model->properties as $property) {
                $enumSchema = $this->language->getEnumSchema($property);
                if ($enumSchema->enum !== []) {
                    $enums[] = new StringSchema(
                        title: $this->getEnumName($property),
                        default: $this->enumDefault($property, $enumSchema->enum),
                        enum: $enumSchema->enum,
                        enumKeys: $this->language->resolveEnumKeys($property),
                        open: $this->language->isOpenStringEnum($property),
                    );
                }
            }
        }
        return $this->mergeEnums($enums);
    }

    /**
     * The spec default of an enum param or property, when it is one of the enum's values.
     *
     * @param list<mixed> $values
     */
    protected function enumDefault(Schema|Parameter $value, array $values): ?string
    {
        $schema = $value instanceof Parameter ? $value->schema : $value;
        $default = $schema?->default;

        return \is_string($default) && \in_array($default, $values, true) ? $default : null;
    }

    /** @param list<Schema> $schemas @return list<StringSchema> */
    protected function mergeEnums(array $schemas): array
    {
        $values = [];
        $keys = [];
        $open = [];
        $defaults = [];
        foreach ($schemas as $schema) {
            $name = $this->getEnumName($schema);
            if ($name === '') {
                continue;
            }
            $open[$name] = ($open[$name] ?? true) && $this->language->isOpenStringEnum($schema);
            // An enum shared by several params keeps a default only when they all agree on it.
            if (!\array_key_exists($name, $defaults)) {
                $defaults[$name] = $schema->default;
            } elseif ($defaults[$name] !== $schema->default) {
                $defaults[$name] = null;
            }
            foreach ($schema->enum as $index => $value) {
                if (!\in_array($value, $values[$name] ?? [], true)) {
                    $values[$name][] = $value;
                    $keys[$name][] = $schema instanceof StringSchema ? ($schema->enumKeys[$index] ?? $value) : $value;
                }
            }
        }

        $enums = [];
        foreach ($values as $name => $enumValues) {
            $merged = new StringSchema(
                title: $name,
                enum: $enumValues,
                enumKeys: $keys[$name],
                open: $open[$name],
            );
            $enums[] = new StringSchema(
                title: $name,
                default: $defaults[$name] ?? null,
                enum: $enumValues,
                enumKeys: $this->language->resolveEnumKeys($merged),
                open: $open[$name],
            );
        }
        return $enums;
    }

    /** @return array{definitions: array<string, Schema>, requestModels: array<string, Schema>} */
    protected function getFilteredModelData(): array
    {
        if ($this->filteredModelDataCache !== null) {
            return $this->filteredModelDataCache;
        }

        $excluded = $this->getExcludedDefinitions();
        $responseSeeds = [];
        $bodySeeds = [];
        foreach (array_keys($this->getFilteredServices()) as $serviceName) {
            foreach ($this->getFilteredMethods($this->getMethods($serviceName), $serviceName) as $operation) {
                foreach ($this->getValidResponseModels($operation) as $modelName) {
                    $responseSeeds[$modelName] = true;
                }
                foreach ($this->getOperationParameters($operation, 'body') as $parameter) {
                    foreach ($this->getSchemaDependencyNames($parameter) as $modelName) {
                        $bodySeeds[$modelName] = true;
                    }
                }
                foreach ($operation->parameters as $parameter) {
                    foreach ($this->getSchemaDependencyNames($parameter) as $modelName) {
                        $responseSeeds[$modelName] = true;
                    }
                }
            }
        }

        // A schema carried only by a request body is an input model: it is
        // serialised, never parsed. Anything a response can return is a
        // definition, even when a body sends it too, so no schema is
        // generated twice under two names.
        $responseReachable = $this->getReachableSchemaNames($responseSeeds, $excluded);
        $bodyReachable = $this->getReachableSchemaNames($bodySeeds, $excluded);

        $definitions = [];
        $requestModels = [];
        foreach ($this->spec->schemas as $name => $schema) {
            if (isset($responseReachable[$name])) {
                $definitions[$name] = $schema;
            } elseif (isset($bodyReachable[$name])) {
                $requestModels[$name] = $schema;
            }
        }

        return $this->filteredModelDataCache = [
            'definitions' => $definitions,
            'requestModels' => $requestModels,
        ];
    }

    /**
     * @param  array<string, true>  $seeds
     * @param  array<string, mixed>  $excluded
     * @return array<string, true>
     */
    protected function getReachableSchemaNames(array $seeds, array $excluded): array
    {
        $reachable = [];
        while ($seeds !== []) {
            $name = array_key_first($seeds);
            unset($seeds[$name]);

            if ($name === 'any' || isset($excluded[$name]) || isset($reachable[$name])) {
                continue;
            }

            $schema = $this->spec->schemas[$name] ?? null;
            if ($schema === null) {
                continue;
            }

            $reachable[$name] = true;
            foreach ($this->getSchemaDependencies($schema) as $dependency) {
                if (!isset($excluded[$dependency])) {
                    $seeds[$dependency] = true;
                }
            }
        }

        return $reachable;
    }

    /**
     * @throws Throwable
     * @throws LoaderError
     * @throws RuntimeError
     * @throws SyntaxError
     */
    public function generate(string $target): void
    {
        $filteredServices = $this->getFilteredServices();
        $filteredModelData = $this->getFilteredModelData();
        $filteredDefinitions = $filteredModelData['definitions'];
        $filteredRequestModels = $filteredModelData['requestModels'];
        $filteredRequestEnums = $this->getFilteredRequestEnums($filteredServices);
        $filteredRequestModelEnums = $this->getFilteredRequestModelEnums($filteredRequestModels);
        $filteredResponseEnums = $this->getFilteredResponseEnums($filteredDefinitions);
        $filteredAllEnums = $this->getFilteredAllEnums(
            $filteredRequestEnums,
            $filteredRequestModelEnums,
            $filteredResponseEnums
        );

        $params = [
            'spec' => $this->spec,
            'services' => $filteredServices,
            'clientMethods' => $this->getClientMethods(),
            'requestEnums' => $filteredRequestEnums,
            'requestModelEnums' => $filteredRequestModelEnums,
            'responseEnums' => $filteredResponseEnums,
            'allEnums' => $filteredAllEnums,
            'definitions' => $filteredDefinitions,
            'secretFields' => $this->getSecretFields($filteredDefinitions),
            'requestModels' => $filteredRequestModels,
            'globalHeaders' => $this->getGlobalHeaders(),
            'defaultHeaders' => array_merge(
                $this->defaultHeaders,
                $this->spec->info->version !== '' ? ['X-Appwrite-Response-Format' => $this->spec->info->version] : [],
            ),
            'namespace' => $this->getParam('namespace') ?: $this->spec->info->title,
            'endpointDocs' => $this->getEndpointDocs(),
            'language' => [
                'name' => $this->language->getName(),
                'params' => $this->language->getParams(),
            ],
            'sdk' => $this->getParams(),
        ];

        foreach ($this->language->getFiles() as $file) {
            if (($file['test'] ?? false) && $this->getParam('test') !== 'true') {
                continue;
            }

            // A companion template that references a generated service must not
            // ship when the spec carries no such service, or it names a class
            // the SDK never generates and the package stops compiling.
            if (isset($file['requires']) && !isset($filteredServices[$file['requires']])) {
                continue;
            }

            if (!\in_array($file['scope'], ['copy', 'download'], true)) {
                $template = $this->twig->load($file['template']); /* @var $template TemplateWrapper */
            }
            $destination    = $file['destination'];
            $block          = $file['block'] ?? null;
            $minify         = $file['minify'] ?? false;

            switch ($file['scope']) {
                case 'default':
                    $this->render($template, $target, $destination, $block, $params, $minify);
                    break;
                case 'copy':
                    $destination = $target . '/' . $destination;
                    if (!file_exists(dirname($destination))) {
                        mkdir(dirname($destination), 0777, true);
                    }
                    copy(realpath(__DIR__ . '/../../templates/' . $file['template']), $destination);
                    break;
                case 'download':
                    $this->download($file['template'], $target, $destination, $params);
                    break;
                case 'service':
                    foreach ($filteredServices as $key => $service) {
                        $methods = $this->getFilteredMethods($this->getMethods($key), $key);
                        $params['service'] = $service;
                        $params['methods'] = $methods;
                        $params['serviceFeatures'] = [
                            'upload' => $this->hasUploads($methods),
                            'location' => $this->hasLocation($methods),
                            'webAuth' => $this->hasWebAuth($methods),
                        ];
                        $params['isConsoleOnly'] = $this->isConsoleOnly($key);
                        $params['consoleOnlyMethods'] = $this->isConsoleOnly($key) ? [] : $this->getConsoleOnlyMethods($key);
                        $params['resourceHeader'] = $this->resourceHeaderScheme($key, $methods);

                        if ($this->exclude($file, $params)) {
                            continue;
                        }

                        $this->render($template, $target, $destination, $block, $params, $minify);
                    }
                    break;
                case 'definition':
                    foreach ($filteredDefinitions as $definitionName => $definition) {
                        $params['definition'] = $definition;
                        $params['definitionName'] = $definitionName;

                        if ($this->exclude($file, $params)) {
                            continue;
                        }

                        $this->render($template, $target, $destination, $block, $params, $minify);
                    }
                    break;
                case 'requestModel':
                    foreach ($filteredRequestModels as $requestModelName => $requestModel) {
                        $params['requestModel'] = $requestModel;
                        $params['requestModelName'] = $requestModelName;

                        if ($this->exclude($file, $params)) {
                            continue;
                        }

                        $this->render($template, $target, $destination, $block, $params, $minify);
                    }
                    break;
                case 'method':
                    foreach ($filteredServices as $key => $service) {
                        $methods = $this->getFilteredMethods($this->getMethods($key), $key);
                        $params['service'] = $service;
                        $params['methods'] = $methods;
                        $params['serviceFeatures'] = [
                            'upload' => $this->hasUploads($methods),
                            'location' => $this->hasLocation($methods),
                            'webAuth' => $this->hasWebAuth($methods),
                        ];
                        $params['isConsoleOnly'] = $this->isConsoleOnly($key);

                        foreach ($methods as $method) {
                            $params['method'] = $method;

                            if ($this->exclude($file, $params)) {
                                continue;
                            }

                            $this->render($template, $target, $destination, $block, $params, $minify);
                        }
                    }
                    break;
                case 'enum':
                    foreach ($filteredAllEnums as $enum) {
                        $params['enum'] = $enum;

                        $this->render($template, $target, $destination, $block, $params, $minify);
                    }
                    break;
            }
        }

        // Every file in an SDK repository is generator output, reviewed where its template
        // changes. Appwrite Review still reviews a release, but one too large to show does not
        // lose the approval.
        \copy(__DIR__ . '/../../templates/appwrite.review.json', $target . '/appwrite.review.json');

        $this->language->postGenerate($target);
    }

    /**
     * Add additional exclusion rules for services, methods, or definitions.
     *
     * @param array $rules Array containing exclusion rules with format:
     *                     [
     *                         'services' => [['name' => 'serviceName'], ['feature' => 'featureName']],
     *                         'methods' => [['name' => 'methodName'], ['type' => 'methodType'], ['security' => 'schemeName']],
     *                         'definitions' => [['name' => 'definitionName']]
     *                     ]
     */
    public function setExclude(array $rules): SDK
    {
        foreach (['services', 'methods', 'definitions'] as $type) {
            if (isset($rules[$type]) && is_array($rules[$type])) {
                $this->excludeRules[$type] = array_merge($this->excludeRules[$type], $rules[$type]);
            }
        }

        $this->excludeIndex = null;
        $this->filteredServicesCache = null;
        $this->filteredModelDataCache = null;

        return $this;
    }

    protected function isServiceExcluded(string $serviceName, array $methods): bool
    {
        $excludeIndex = $this->getExcludeIndex();

        if (isset($excludeIndex['services'][$serviceName])) {
            return true;
        }

        $serviceFeatures = [
            'upload' => $this->hasUploads($methods),
            'location' => $this->hasLocation($methods),
            'webAuth' => $this->hasWebAuth($methods),
        ];

        foreach ($excludeIndex['features'] as $feature) {
            if ($serviceFeatures[$feature] ?? false) {
                return true;
            }
        }

        return false;
    }

    protected function isMethodExcluded(Operation $method, string $serviceName = ''): bool
    {
        $excludeIndex = $this->getExcludeIndex();
        $methodName = $this->language->getMethodName($method);

        if (isset($excludeIndex['methods'][$methodName])) {
            foreach ($excludeIndex['methods'][$methodName] as $scope) {
                // true = global exclusion, string = service-scoped exclusion
                if ($scope === true || $scope === $serviceName) {
                    return true;
                }
            }
        }

        if (isset($excludeIndex['types'][$this->language->getMethodType($method, $this->spec) ?: ''])) {
            return true;
        }

        // A stream read as one JSON document would never return, so a language
        // without stream templates does not get the method at all.
        if (!$this->language->supportsStreams() && $this->language->isStreamResponse($method)) {
            return true;
        }

        // A method that requires a scheme this SDK cannot supply can never succeed.
        return \array_intersect_key($excludeIndex['securities'], \array_flip($method->requiredSecuritySchemeNames())) !== [];
    }

    protected function getExcludedDefinitions(): array
    {
        return $this->getExcludeIndex()['definitions'];
    }

    protected function getExcludeIndex(): array
    {
        if ($this->excludeIndex !== null) {
            return $this->excludeIndex;
        }

        $this->excludeIndex = [
            'services' => [],
            'features' => [],
            'methods' => [],
            'types' => [],
            'securities' => [],
            'definitions' => [],
        ];

        foreach ($this->excludeRules['services'] ?? [] as $service) {
            if (isset($service['name'])) {
                $this->excludeIndex['services'][$service['name']] = true;
            }

            if (isset($service['feature'])) {
                $this->excludeIndex['features'][$service['feature']] = $service['feature'];
            }
        }

        foreach ($this->excludeRules['methods'] ?? [] as $method) {
            if (isset($method['name'])) {
                // When 'service' is set, only exclude the method from that service.
                // Otherwise, exclude it globally (true).
                $this->excludeIndex['methods'][$method['name']][] = $method['service'] ?? true;
            }

            if (isset($method['type'])) {
                $this->excludeIndex['types'][$method['type']] = true;
            }

            if (isset($method['security'])) {
                $this->excludeIndex['securities'][$method['security']] = true;
            }
        }

        foreach ($this->excludeRules['definitions'] ?? [] as $definition) {
            if (isset($definition['name'])) {
                $this->excludeIndex['definitions'][$definition['name']] = true;
            }
        }

        return $this->excludeIndex;
    }

    /**
     * Determine if a file should be excluded from generation.
     *
     * Allows for files to be excluded based on:
     *   - Service name or feature
     *   - Method name or type
     *   - Definition name
     *
     * @param $file
     * @param $params
     */
    protected function exclude(array $file, array $params): bool
    {
        $exclude = array_merge_recursive($file['exclude'] ?? [], $this->excludeRules);

        $services = [];
        $features = [];
        foreach ($exclude['services'] ?? [] as $service) {
            if (isset($service['name'])) {
                $services[] = $service['name'];
            }
            if (isset($service['feature'])) {
                $features[] = $service['feature'];
            }
        }

        $methods = [];
        $scopedMethods = [];
        $types = [];
        foreach ($exclude['methods'] ?? [] as $method) {
            if (isset($method['name'])) {
                if (isset($method['service'])) {
                    $scopedMethods[] = $method;
                } else {
                    $methods[] = $method['name'];
                }
            }
            if (isset($method['type'])) {
                $types[] = $method['type'];
            }
        }

        $definitions = [];
        foreach ($exclude['definitions'] ?? [] as $definition) {
            if (isset($definition['name'])) {
                $definitions[] = $definition['name'];
            }
        }

        $serviceName = ($params['service'] ?? null) instanceof Tag ? $params['service']->name : '';
        if (\in_array($serviceName, $services, true)) {
            return true;
        }

        foreach ($features as $feature) {
            if ($params['serviceFeatures'][$feature] ?? false) {
                return true;
            }
        }

        $operation = $params['method'] ?? null;
        $currentMethodName = $operation instanceof Operation ? $this->language->getMethodName($operation) : '';
        if (\in_array($currentMethodName, $methods, true)) {
            return true;
        }

        $currentServiceName = $serviceName;
        foreach ($scopedMethods as $scopedMethod) {
            if ($scopedMethod['name'] === $currentMethodName && $scopedMethod['service'] === $currentServiceName) {
                return true;
            }
        }

        if ($operation instanceof Operation && \in_array($this->language->getMethodType($operation, $this->spec), $types, true)) {
            return true;
        }
        return \in_array($params['definitionName'] ?? '', $definitions, true);
    }

    protected function hasUploads(array $methods): bool
    {
        return array_any($methods, fn(Operation $method): bool => $this->language->getMethodType($method, $this->spec) === 'upload');
    }

    protected function hasLocation(array $methods): bool
    {
        return array_any($methods, fn(Operation $method): bool => $this->language->getMethodType($method, $this->spec) === 'location');
    }

    protected function hasWebAuth(array $methods): bool
    {
        return array_any($methods, fn(Operation $method): bool => $this->language->getMethodType($method, $this->spec) === 'webAuth');
    }

    protected function isConsoleOnly(string $serviceName): bool
    {
        $consoleOnlyServices = [
            'account',
            'console',
            'domains',
            'locale',
            'manager',
            'notifications',
            'organization',
            'organizations',
            'projects',
        ];

        return \in_array($serviceName, $consoleOnlyServices, true);
    }

    /**
     * Methods on an otherwise project-scoped service that the API only serves on
     * the console project. The `oauth2` discovery endpoints reject any other
     * project, while the rest of the service stays bound to the caller's project.
     *
     * @return array<string>
     */
    protected function getConsoleOnlyMethods(string $serviceName): array
    {
        return match ($serviceName) {
            'oauth2' => ['listOrganizations', 'listProjects'],
            default => [],
        };
    }

    /**
     * The security scheme naming a service's own resource, or null when the
     * service takes its target in the path like everything else.
     *
     * `/project` and `/organization` carry no ID: they act on whatever
     * `X-Appwrite-Project` or `X-Appwrite-Organization` names, and without that
     * header the API resolves an empty resource and answers 404. The spec says
     * which those are — a header security scheme named after the service, and
     * declared on that service's own methods:
     *
     *   project      -> Project        declared on its methods  => scoped
     *   organization -> Organization   declared on its methods  => scoped
     *   locale       -> Locale         NOT declared on them     => not scoped
     *   projects     -> no such scheme                          => not scoped
     *
     * The `Locale` case is why the scheme has to appear in the method security
     * and not merely exist: every service would otherwise match on name alone.
     */
    protected function resourceHeaderScheme(string $serviceName, array $methods): ?string
    {
        foreach (array_keys($this->getGlobalHeaders()) as $key) {
            if (\strtolower($key) !== \strtolower($serviceName)) {
                continue;
            }

            foreach ($methods as $method) {
                foreach ($method->security as $requirement) {
                    if (isset($requirement->schemes[$key])) {
                        return $key;
                    }
                }
            }
        }

        return null;
    }

    /**
     *
     * @throws Throwable
     * @throws Twig_Error_Loader
     * @throws Twig_Error_Syntax
     */
    protected function render(TemplateWrapper $template, string $target, string $destination, ?string $block, array $params = [], bool $minify = false): void
    {
        $destination    = $this->resolveDestination($target, $destination, $params);
        $output         = (empty($block)) ? $template->render($params) : $template->renderBlock($block, $params);

        if (!file_exists(dirname($destination))) {
            mkdir(dirname($destination), 0777, true);
        }

        $result = file_put_contents($destination, $output);

        if ($result === false) {
            throw new Exception('Can\'t save file: ' . $destination);
        }

        if ($minify) {
            $ext = pathinfo($destination, PATHINFO_EXTENSION);

            switch ($ext) {
                case 'js':
                    $minifier = new JS($destination);
                    $minifier->minify($destination);
                    break;
                case 'css':
                    $minifier = new CSS($destination);
                    $minifier->minify($destination);
                    break;
                default:
                    throw new Exception('No minifier found for ' . $ext . ' file');
            }
        }
    }

    /**
     *
     * @throws Exception
     */
    protected function download(string $url, string $target, string $destination, array $params = []): void
    {
        $destination = $this->resolveDestination($target, $destination, $params);

        if (!file_exists(dirname($destination))) {
            mkdir(dirname($destination), 0777, true);
        }

        $output = @file_get_contents($url);

        if ($output === false) {
            throw new Exception('Can\'t download file: ' . $url);
        }

        $result = file_put_contents($destination, $output);

        if ($result === false) {
            throw new Exception('Can\'t save file: ' . $destination);
        }
    }

    /**
     * Render a `getFiles()` destination and place it under the target.
     *
     * Destinations interpolate names taken from the spec (services, methods,
     * models, enums, the title), and some filters keep `/` and `.`, so a spec
     * naming a service `../../x` would write outside the SDK. Such a path is
     * refused rather than rewritten: the spec is wrong, not the file.
     *
     * @throws Exception
     */
    protected function resolveDestination(string $target, string $destination, array $params): string
    {
        $path = $this->twig->createTemplate($destination)->render($params);

        if (\str_contains($path, "\0") || \in_array('..', \explode('/', \str_replace('\\', '/', $path)), true)) {
            throw new Exception('Refusing to write outside the SDK directory: ' . $path);
        }

        return $target . '/' . $path;
    }

    protected function helperCamelCase(?string $str): string
    {
        if ($str == null) {
            return '';
        }
        $str = preg_replace('/[^a-z0-9' . implode("", []) . ']+/i', ' ', $str);
        $str = trim((string) $str);
        $str = ucwords($str);
        $str = str_replace(" ", "", $str);

        return lcfirst($str);
    }

    /** @return list<string> */
    protected function getValidResponseModels(Operation $method): array
    {
        return \array_values(\array_filter(
            $this->getResponseModels($method),
            static fn(string $name): bool => $name !== 'any'
        ));
    }

    /**
     * Every model a response can resolve to, including the catch-all `any`.
     *
     * `getValidResponseModels()` drops `any` because a union of one real model
     * plus `any` is not a union. `getResponseModel()` must keep it, so that an
     * `any` response still names a type in the generated code rather than
     * rendering as an empty string.
     *
     * @return list<string>
     */
    protected function getResponseModels(Operation $method): array
    {
        $models = [];
        foreach ($method->responses as $response) {
            foreach ($response->content as $mediaType) {
                if ($mediaType->schema !== null) {
                    \array_push($models, ...$this->getSchemaModels($mediaType->schema));
                }
            }
        }
        return \array_values(\array_unique($models));
    }

    protected function getResponseModel(Operation $operation): string
    {
        return $this->getResponseModels($operation)[0] ?? '';
    }

    protected function uploadIdParameter(Operation $operation): ?Parameter
    {
        $content = $operation->requestBody?->content ?? [];
        $schema = ($content[self::MULTIPART_MEDIA_TYPE] ?? null)?->schema;
        if (!$schema instanceof ObjectSchema) {
            return null;
        }

        $uploadId = null;
        $binaryProperties = 0;
        foreach ($schema->properties as $name => $property) {
            if (!$property instanceof StringSchema || $property->format !== 'binary') {
                continue;
            }

            $binaryProperties++;
            if ($binaryProperties > 1) {
                return null;
            }

            $idName = $name . 'Id';
            $idProperty = $schema->properties[$idName] ?? null;
            if (!$idProperty instanceof StringSchema || $idProperty->format === 'binary') {
                continue;
            }

            $uploadId = $this->requestBodyParameter($idName, $idProperty, $schema);
        }

        return $uploadId;
    }

    /** @return list<Parameter> */
    protected function getOperationParameters(Operation $operation, string $location = 'all'): array
    {
        $parameters = [];
        if ($location !== 'body') {
            foreach ($operation->parameters as $parameter) {
                if ($location === 'all' && $this->getParameterConfigKey($parameter, $operation) !== '') {
                    continue;
                }
                if ($location === 'all' || $parameter->location->value === $location) {
                    $parameters[] = $parameter;
                }
            }
        }

        if ($location === 'all' || $location === 'body') {
            foreach ($operation->requestBody?->content ?? [] as $mediaType) {
                if (!$mediaType->schema instanceof ObjectSchema) {
                    continue;
                }
                foreach ($mediaType->schema->properties as $name => $schema) {
                    $parameters[] = $this->requestBodyParameter($name, $schema, $mediaType->schema);
                }
                break;
            }
        }

        // Only the combined list is presented as a method signature, so only
        // it needs required-first ordering. A body list is serialised as an
        // object and must keep spec order.
        if ($location === 'all') {
            \usort($parameters, static fn(Parameter $left, Parameter $right): int => (int) $right->required - (int) $left->required);
        }
        return $parameters;
    }

    private function requestBodyParameter(string $name, Schema $schema, ObjectSchema $object): Parameter
    {
        return new Parameter(
            name: $name,
            location: ParameterLocation::QUERY,
            description: $schema->description,
            required: \in_array($name, $object->required, true),
            schema: $schema,
            extensions: $schema->extensions,
        );
    }

    protected function getSchema(Schema|Parameter $value): Schema
    {
        return $value instanceof Parameter ? ($value->schema ?? new AnySchema()) : $value;
    }

    /**
     * A secret: a string, or a list of strings, the spec marks `format: password`.
     * Clients keep these values out of their output unless asked.
     */
    protected function isSecret(Schema $schema): bool
    {
        if ($schema instanceof ArraySchema) {
            $schema = $schema->items;
        }

        return $schema instanceof StringSchema && $schema->format === 'password';
    }

    /**
     * The names of the response model properties that hold a secret, sorted, for
     * clients that redact by field name alone. A name that is an ordinary string
     * on another model (`code` on `MFAChallengeSecret` and on `Country`) is left
     * out: matched by name, it would hide every one of them.
     *
     * @param array<string, Schema> $definitions
     * @return list<string>
     */
    protected function getSecretFields(array $definitions): array
    {
        $secret = [];
        $plain = [];
        foreach ($definitions as $definition) {
            if (!$definition instanceof ObjectSchema) {
                continue;
            }
            foreach ($definition->properties as $name => $property) {
                if ($this->isSecret($property)) {
                    $secret[$name] = true;
                } elseif ($this->isString($property)) {
                    $plain[$name] = true;
                }
            }
        }
        $fields = \array_keys(\array_diff_key($secret, $plain));
        \sort($fields);

        return $fields;
    }

    protected function isString(Schema $schema): bool
    {
        if ($schema instanceof ArraySchema) {
            $schema = $schema->items;
        }

        return $schema instanceof StringSchema;
    }

    protected function getSchemaType(Schema|Parameter $value): string
    {
        $schema = $this->getSchema($value);
        return match (true) {
            $schema instanceof StringSchema && $schema->format === 'binary' => 'file',
            $schema instanceof StringSchema,
            $schema instanceof CompositeSchema && $this->language->isStringEnum($schema) => 'string',
            $schema instanceof IntegerSchema => 'integer',
            $schema instanceof NumberSchema => 'number',
            $schema instanceof BooleanSchema => 'boolean',
            $schema instanceof ArraySchema => 'array',
            default => 'object',
        };
    }

    protected function getSchemaName(Schema $schema): string
    {
        return $this->schemaNames[\spl_object_id($schema)] ?? $schema->title ?? '';
    }

    protected function getSchemaModel(Schema|Parameter $value): string
    {
        $models = $this->getSchemaModels($value);
        return \count($models) === 1 ? $models[0] : '';
    }

    /** @return list<string> */
    protected function getSchemaModels(Schema|Parameter $value): array
    {
        $schema = $this->getSchema($value);
        if ($schema instanceof ReferenceSchema) {
            return [$this->normalizeSchemaReference($schema->reference)];
        }
        if ($schema instanceof ArraySchema) {
            return $this->getSchemaModels($schema->items);
        }
        if ($schema instanceof CompositeSchema) {
            $models = [];
            foreach ($schema->schemas as $member) {
                \array_push($models, ...$this->getSchemaModels($member));
            }
            return \array_values(\array_unique($models));
        }
        return [];
    }

    /** @return list<string> */
    protected function getSchemaDependencyNames(Schema|Parameter $value): array
    {
        return \array_values(\array_filter(\array_unique([
            ...$this->getSchemaModels($value),
            $this->getSchemaModel($value),
        ])));
    }

    /** @return list<string> */
    protected function getSchemaDependencies(Schema $schema): array
    {
        $dependencies = $this->getSchemaDependencyNames($schema);
        if ($schema instanceof ArraySchema) {
            \array_push($dependencies, ...$this->getSchemaDependencies($schema->items));
        } elseif ($schema instanceof ObjectSchema) {
            foreach ($schema->properties as $property) {
                \array_push($dependencies, ...$this->getSchemaDependencies($property));
            }
        } elseif ($schema instanceof CompositeSchema) {
            foreach ($schema->schemas as $member) {
                \array_push($dependencies, ...$this->getSchemaDependencies($member));
            }
        }
        return \array_values(\array_unique($dependencies));
    }

    protected function getEnumName(Schema|Parameter $value): string
    {
        $original = $this->getSchema($value);
        $enumSchema = $this->language->getEnumSchema($value);
        if ($enumSchema->enum === []) {
            return '';
        }
        return (string) (($enumSchema instanceof StringSchema ? $enumSchema->enumName : null)
            ?? $enumSchema->title
            ?? $this->schemaEnumNames[\spl_object_id($enumSchema)]
            ?? $this->schemaEnumNames[\spl_object_id($original)]
            ?? ($value instanceof Parameter ? $value->name : ''));
    }

    protected function normalizeSchemaReference(string $reference): string
    {
        return \str_replace(['#/components/schemas/', '#/definitions/'], '', $reference);
    }

    /**
     * Refuse a spec whose names or values would not stay names and values in
     * the generated source. See SAFE.
     *
     * @throws UnexpectedValueException
     */
    protected function validate(): void
    {
        $this->assertSafe('title', 'title', $this->spec->info->title);
        $this->assertSafe('version', 'version', $this->spec->info->version);
        foreach ($this->spec->servers as $server) {
            $this->assertSafe('url', 'server URL', $server->url);
        }
        foreach ($this->spec->tags as $tag) {
            $this->assertSafe('name', 'tag', $tag->name);
        }
        foreach ($this->spec->securitySchemes as $key => $scheme) {
            $this->assertSafe('name', 'security scheme', (string) $key);
            if ($scheme->name !== null) {
                $this->assertSafe('name', 'security scheme name', $scheme->name);
            }
        }
        foreach ($this->spec->schemas as $name => $schema) {
            $this->assertSafe('name', 'schema', (string) $name);
            $this->validateSchema($schema);
        }
        foreach ($this->spec->paths as $path => $item) {
            $this->assertSafe('path', 'path', (string) $path);
            foreach ($item->parameters as $parameter) {
                $this->validateParameter($parameter);
            }
            foreach ($item->operations as $operation) {
                $this->assertSafe('name', 'operation ID', $operation->id);
                foreach ($operation->tags as $tag) {
                    $this->assertSafe('name', 'tag', $tag);
                }
                foreach ($operation->parameters as $parameter) {
                    $this->validateParameter($parameter);
                }
                $media = [$operation->requestBody?->content ?? []];
                foreach ($operation->responses as $response) {
                    $media[] = $response->content;
                }
                foreach ($media as $content) {
                    foreach ($content as $name => $type) {
                        $this->assertSafe('media', 'media type', (string) $name);
                        if ($type->schema !== null) {
                            $this->validateSchema($type->schema);
                        }
                    }
                }
                $aliases = $operation->extensions[Extension::APPWRITE->value][Appwrite::METHODS->value] ?? [];
                foreach (\is_array($aliases) ? $aliases : [] as $alias) {
                    foreach (['name', 'namespace'] as $key) {
                        if (\is_array($alias) && isset($alias[$key])) {
                            $this->assertSafe('name', 'method ' . $key, (string) $alias[$key]);
                        }
                    }
                }
            }
        }
    }

    protected function validateParameter(Parameter $parameter): void
    {
        $this->assertSafe($parameter->location === ParameterLocation::HEADER ? 'name' : 'field', 'parameter', $parameter->name);
        if ($parameter->schema instanceof Schema) {
            $this->validateSchema($parameter->schema);
        }
    }

    protected function validateSchema(Schema $schema): void
    {
        foreach ($schema->enum as $value) {
            if (\is_string($value) && \preg_match(self::UNSAFE_ENUM_VALUE, $value)) {
                throw new UnexpectedValueException('Spec enum value is not safe to generate: ' . \json_encode($value));
            }
        }
        if ($schema->enum !== []) {
            foreach ([$schema instanceof StringSchema ? $schema->enumName : null, $schema->title] as $enumName) {
                if ($enumName !== null && \preg_match(self::UNSAFE_ENUM_NAME, $enumName)) {
                    throw new UnexpectedValueException('Spec enum name is not safe to generate: ' . \json_encode($enumName));
                }
            }
        }
        if ($schema instanceof ObjectSchema) {
            $identifiers = [];
            $payload = $schema->additionalProperties ? $this->language->getPropertyIdentifier('data') : null;
            if ($payload !== null) {
                $identifiers[$payload] = 'additionalProperties';
            }
            foreach ($schema->properties as $name => $property) {
                $this->assertSafe('field', 'property', (string) $name);
                $identifier = $this->language->getPropertyIdentifier((string) $name);
                if ($identifier !== null && isset($identifiers[$identifier])) {
                    throw new UnexpectedValueException('Spec property is not safe to generate: ' . \json_encode((string) $name) . ' has the same identifier as ' . \json_encode($identifiers[$identifier]));
                }
                if ($identifier !== null) {
                    $identifiers[$identifier] = (string) $name;
                }
                $this->validateSchema($property);
            }
            if ($schema->additionalProperties instanceof Schema) {
                $this->validateSchema($schema->additionalProperties);
            }
        } elseif ($schema instanceof ArraySchema) {
            $this->validateSchema($schema->items);
        } elseif ($schema instanceof CompositeSchema) {
            foreach ($schema->schemas as $branch) {
                $this->validateSchema($branch);
            }
        }
    }

    /** @throws UnexpectedValueException */
    protected function assertSafe(string $role, string $what, string $value): void
    {
        if (!\preg_match(self::SAFE[$role], $value)) {
            throw new UnexpectedValueException('Spec ' . $what . ' is not safe to generate: ' . \json_encode($value));
        }
    }

    protected function indexSchemas(): void
    {
        foreach ($this->spec->schemas as $modelName => $schema) {
            $this->schemaNames[\spl_object_id($schema)] = $modelName;
            if (!$schema instanceof ObjectSchema) {
                continue;
            }
            foreach ($schema->properties as $propertyName => $property) {
                $id = \spl_object_id($property);
                $this->schemaNames[$id] = $propertyName;
                $this->schemaEnumNames[$id] = \ucfirst($modelName) . \ucfirst($propertyName);
                if (\in_array($propertyName, $schema->required, true)) {
                    $this->requiredSchemas[$id] = true;
                }
                if ($property instanceof ArraySchema) {
                    $itemId = \spl_object_id($property->items);
                    $this->schemaNames[$itemId] = $propertyName;
                    $this->schemaEnumNames[$itemId] = \ucfirst($modelName) . \ucfirst($propertyName);
                }

                $enumSchema = $this->language->getEnumSchema($property);
                $enumId = \spl_object_id($enumSchema);
                $this->schemaNames[$enumId] = $propertyName;
                $this->schemaEnumNames[$enumId] = \ucfirst($modelName) . \ucfirst($propertyName);
            }
        }

        $this->indexMultipartSchemas();
    }

    /**
     * A multipart body carries no nullability information — every part is
     * either present or absent on the wire, so a part must never be emitted
     * as an explicit null.
     */
    protected function indexMultipartSchemas(): void
    {
        foreach ($this->spec->operations() as $operation) {
            $content = $operation->requestBody?->content[self::MULTIPART_MEDIA_TYPE] ?? null;
            if (!$content?->schema instanceof ObjectSchema) {
                continue;
            }
            foreach ($content->schema->properties as $property) {
                $this->multipartSchemas[\spl_object_id($property)] = true;
            }
        }
    }

    /** @return array<string, SecurityScheme> */
    protected function getGlobalHeaders(): array
    {
        $headers = [];
        foreach (\array_keys($this->spec->securitySchemes) as $name) {
            $scheme = $this->getSecurityScheme($name);
            if (!$scheme instanceof SecurityScheme) {
                continue;
            }
            if (
                ($scheme->type === SecuritySchemeType::API_KEY && $scheme->location === ParameterLocation::HEADER)
                || ($scheme->type === SecuritySchemeType::HTTP && $scheme->scheme === 'bearer')
            ) {
                $headers[$name] = $scheme->type === SecuritySchemeType::HTTP
                    ? new SecurityScheme(
                        type: $scheme->type,
                        description: $scheme->description,
                        name: 'Authorization',
                        location: $scheme->location,
                        scheme: $scheme->scheme,
                        bearerFormat: $scheme->bearerFormat,
                        flows: $scheme->flows,
                        openIdConnectUrl: $scheme->openIdConnectUrl,
                        extensions: $scheme->extensions,
                    )
                    : $scheme;
            }
        }
        return $headers;
    }

    protected function getEndpointDocs(): string
    {
        foreach ($this->spec->servers as $server) {
            if (\str_contains($server->url, '{region}')) {
                return \preg_replace_callback('/\{([^}]+)\}/', static fn(array $match): string => '<' . \strtoupper($match[1]) . '>', $server->url) ?? '';
            }
        }
        return $this->spec->servers[0]->url ?? '';
    }

    /** @return list<string> */
    protected function getProduces(Operation $operation): array
    {
        $produces = [];
        foreach ($operation->responses as $response) {
            foreach (\array_keys($response->content) as $contentType) {
                if ($contentType !== '' && !\in_array($contentType, $produces, true)) {
                    $produces[] = $contentType;
                }
            }
        }
        if ($produces === []) {
            return ['application/json'];
        }
        return $produces;
    }

    /** @return array<string, string> */
    protected function getMethodHeaders(Operation $operation): array
    {
        $headers = [];

        // Insertion order is the emitted order, and the GraphQL marker comes
        // before the negotiated headers in every published SDK.
        if ($this->language->getMethodType($operation, $this->spec) === 'graphql') {
            $headers['x-sdk-graphql'] = 'true';
        }

        $consumes = \array_keys($operation->requestBody?->content ?? []);
        if ($consumes === [] && !\in_array($operation->method->value, ['get', 'head'], true)) {
            $consumes = ['application/json'];
        }
        if ($consumes !== []) {
            $headers['content-type'] = array_last($consumes);
        }
        $produces = $this->getProduces($operation);
        if ($produces !== []) {
            $headers['accept'] = \implode(', ', $produces);
        }
        return $headers;
    }

    /**
     * The schemes `x-appwrite.auth` configures for an operation. Examples skip
     * the optional ones; a URL builder has no request to carry headers, so
     * every scheme it lists becomes a query parameter and none may be dropped.
     *
     * @return array<string, SecurityScheme>
     */
    protected function getOperationAuthSchemes(Operation $operation, bool $includeOptional = false): array
    {
        $auth = $operation->extensions[Extension::APPWRITE->value][Appwrite::AUTH->value] ?? [];
        if (!\is_array($auth)) {
            return [];
        }
        $auth = $auth[$this->getParam('platform')] ?? $auth;
        $schemes = [];
        $pathSchemes = [];
        $optional = $includeOptional
            ? []
            : \array_diff($operation->acceptedSecuritySchemeNames(), $operation->requiredSecuritySchemeNames());
        foreach (\array_keys($auth) as $name) {
            if (\in_array($name, $optional, true)) {
                continue;
            }
            $scheme = $this->getSecurityScheme((string) $name);
            if (!$scheme instanceof SecurityScheme) {
                continue;
            }
            if (($scheme->extensions[Extension::APPWRITE->value][Appwrite::LOCATION->value] ?? '') === 'path' && $scheme->name !== null) {
                $pathSchemes[\ucfirst($this->helperCamelCase($scheme->name))] = $scheme;
            } else {
                $schemes[$name] = $scheme;
            }
        }
        return [...$schemes, ...$pathSchemes];
    }

    /** @return array<string, SecurityScheme> */
    protected function getOperationSecuritySchemes(Operation $operation, ?ParameterLocation $location = null, bool $includeGlobal = true): array
    {
        $schemes = [];
        foreach ($operation->acceptedSecuritySchemeNames() as $name) {
            $scheme = $this->getSecurityScheme($name);
            if (!$scheme instanceof SecurityScheme) {
                continue;
            }
            if (($scheme->extensions[Extension::APPWRITE->value][Appwrite::LOCATION->value] ?? '') === 'path') {
                if (!$location instanceof ParameterLocation) {
                    $schemes[$name] = $scheme;
                }
                continue;
            }
            if ($location instanceof ParameterLocation && $scheme->location !== $location) {
                continue;
            }
            if (!$includeGlobal && $name !== 'Project') {
                continue;
            }
            $schemes[$name] = $scheme;
        }
        return $schemes;
    }

    /**
     * Standard single-property discriminator cases. Compound selection is
     * represented by constrained unions, not vendor extensions.
     *
     * @return list<array{model: string, conditions: array<string, string>}>
     */
    protected function getDiscriminatorCases(Discriminator $discriminator): array
    {
        $cases = [];

        foreach ($discriminator->mapping as $value => $reference) {
            $name = $this->normalizeSchemaReference($reference);
            if ($name === '') {
                continue;
            }
            $cases[] = ['model' => $name, 'conditions' => [$discriminator->propertyName => (string) $value]];
        }

        return $cases;
    }

    /** @return array<string, array<string, string>> */
    protected function getConditionalCases(CompositeSchema $schema): array
    {
        $cases = [];
        foreach ($schema->conditionalReferences() as $branch) {
            $name = $this->normalizeSchemaReference($branch['reference']);
            if ($name === '' || \array_key_exists($name, $cases)) {
                throw new UnexpectedValueException('Conditional response references must identify distinct models.');
            }
            $conditions = [];
            foreach ($branch['conditions'] as $condition) {
                // Appwrite specs use string conditions. Reject unsupported types
                // rather than silently stringify their selection rules.
                if (!\is_string($condition['value'])) {
                    throw new UnexpectedValueException('Conditional response literals must be strings.');
                }
                $conditions[$condition['propertyName']] = $condition['value'];
            }
            foreach ($cases as $existing) {
                if (\count($existing) !== \count($conditions)) {
                    continue;
                }
                $disjoint = array_any($conditions, fn(string $value, $property): bool => \array_key_exists((string) $property, $existing) && $existing[$property] !== $value);
                if (!$disjoint) {
                    throw new UnexpectedValueException('Conditional response cases overlap at equal specificity.');
                }
            }
            $cases[$name] = $conditions;
        }
        return $cases;
    }

    /** @return list<array{model: string, conditions: array<string, string>}> */
    protected function getResponseCases(Operation $operation): array
    {
        foreach ($operation->responses as $response) {
            foreach ($response->content as $mediaType) {
                $schema = $mediaType->schema;
                if (!$schema instanceof CompositeSchema) {
                    continue;
                }
                $cases = [];
                foreach ($this->getConditionalCases($schema) as $model => $conditions) {
                    $cases[] = ['model' => $model, 'conditions' => $conditions];
                }
                if ($cases === [] && $schema->discriminator instanceof Discriminator) {
                    $cases = $this->getDiscriminatorCases($schema->discriminator);
                }
                if ($cases === []) {
                    continue;
                }

                // Most specific first, so a two-condition case is tested before
                // the one-condition case that would otherwise shadow it.
                \usort($cases, static fn(array $left, array $right): int => \count($right['conditions']) <=> \count($left['conditions']));

                return $cases;
            }
        }
        return [];
    }

    /** @return array<string, array<string, string>> */
    protected function getResponseDiscriminator(Operation $operation): array
    {
        $mapping = [];
        foreach ($this->getResponseCases($operation) as $case) {
            $mapping[$case['model']] = $case['conditions'];
        }

        return $mapping;
    }
}
