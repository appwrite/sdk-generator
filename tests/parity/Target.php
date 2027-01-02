<?php

declare(strict_types=1);

namespace Tests\Parity;

use Appwrite\SDK\Language;
use Appwrite\SDK\SDK;
use Utopia\OpenAPI\Parser;
use Utopia\OpenAPI\Specification;

/**
 * One SDK of the matrix, with everything a release passes to the generator.
 */
final readonly class Target
{
    /**
     * @param array<string, string> $headers
     * @param array<string, string> $languageParams
     * @param array<string, string> $sdkParams
     * @param array<string, list<array<string, string>>> $exclude
     */
    public function __construct(
        public string $id,
        private string $language,
        private bool $static,
        private array $headers,
        private array $languageParams,
        private array $sdkParams,
        private array $exclude,
    ) {
    }

    /**
     * Whether an argument names this SDK: by its id, the start or the end of it.
     */
    public function matches(string $name): bool
    {
        return \in_array($name, [$this->id, \explode('-', $this->id, 2)[0], \explode('-', $this->id, 2)[1] ?? ''], true);
    }

    /**
     * @param class-string<SDK> $class
     */
    public function build(Specification $specification, bool $test, string $class = SDK::class): SDK
    {
        /** @var class-string<Language> $name */
        $name = $this->language === 'Probe' ? Probe::class : 'Appwrite\\SDK\\Language\\' . $this->language;
        $language = new $name();
        foreach ($this->languageParams as $key => $value) {
            $language->setParam($key, $value);
        }

        $sdk = new $class($language, $this->static ? $this->strip($specification) : $specification);
        foreach ($this->sdkParams as $key => $value) {
            $sdk->setParam($key, $value);
        }

        return $sdk
            ->setDefaultHeaders($this->headers)
            ->setExclude($this->exclude)
            ->setTest($test ? 'true' : '');
    }

    private function strip(Specification $specification): Specification
    {
        return Parser::parse([
            'openapi' => '3.0.0',
            'info' => [
                'title' => 'Appwrite',
                'description' => 'Appwrite backend as a service',
                'version' => $specification->info->version,
                'license' => [
                    'name' => 'BSD-3-Clause',
                    'url' => 'https://raw.githubusercontent.com/appwrite/appwrite/master/LICENSE',
                ],
            ],
            'paths' => [],
        ]);
    }
}
