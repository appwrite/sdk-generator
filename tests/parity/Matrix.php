<?php

declare(strict_types=1);

namespace Tests\Parity;

use RuntimeException;

/**
 * The SDKs and the pinned specs to generate them from.
 */
final readonly class Matrix
{
    public const string FIXTURE = 'fixture';

    private const string SPECS = 'https://raw.githubusercontent.com/appwrite/specs';

    /**
     * @param list<string> $versions
     * @param list<Target> $targets
     */
    private function __construct(
        private string $commit,
        public array $versions,
        public array $targets,
    ) {
    }

    public static function load(string $path): self
    {
        $matrix = \json_decode(self::read($path), true, flags: JSON_THROW_ON_ERROR);

        return new self(
            $matrix['specs']['commit'],
            [...$matrix['specs']['versions'], self::FIXTURE],
            \array_map(fn (array $target): Target => new Target(
                $target['id'],
                $target['language'],
                $target['static'] ?? false,
                $matrix['headers'],
                $target['languageParams'] ?? [],
                [...$matrix['sdkParams'], ...$target['sdkParams']],
                $target['exclude'] ?? [],
            ), $matrix['targets']),
        );
    }

    /**
     * Read a spec version, downloading it once per pinned commit.
     */
    public function spec(string $version, string $cache): string
    {
        if ($version === self::FIXTURE) {
            return self::read(__DIR__ . '/../resources/spec-openapi3.json');
        }

        $path = "{$cache}/{$this->commit}/{$version}.json";
        if (\is_file($path)) {
            return self::read($path);
        }

        $content = self::read(self::SPECS . "/{$this->commit}/specs/{$version}/open-api3-{$version}.json");
        if (!\is_dir(\dirname($path))) {
            \mkdir(\dirname($path), 0777, true);
        }
        \file_put_contents($path, $content);

        return $content;
    }

    public static function read(string $path): string
    {
        $content = @\file_get_contents($path);
        if ($content === false) {
            throw new RuntimeException("Could not read {$path}");
        }

        return $content;
    }
}
