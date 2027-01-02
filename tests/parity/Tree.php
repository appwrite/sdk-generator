<?php

declare(strict_types=1);

namespace Tests\Parity;

use FilesystemIterator;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;

/**
 * The files of one generated SDK.
 */
final readonly class Tree
{
    /** @var array<string, string> SHA-256 of every file, by path, and whether it can be executed */
    public array $hashes;

    public function __construct(string $directory)
    {
        $hashes = [];
        $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($directory, FilesystemIterator::SKIP_DOTS));
        foreach ($files as $file) {
            $hashes[\substr((string) $file, \strlen($directory) + 1)] = \hash_file('sha256', (string) $file) . (\is_executable((string) $file) ? ' executable' : '');
        }
        \ksort($hashes, SORT_STRING);
        $this->hashes = $hashes;
    }

    public function digest(): string
    {
        return \hash('sha256', \json_encode($this->hashes, JSON_THROW_ON_ERROR));
    }

    /**
     * @return list<string>
     */
    public function diff(self $other): array
    {
        $paths = \array_keys(\array_diff_assoc($this->hashes, $other->hashes) + \array_diff_assoc($other->hashes, $this->hashes));
        \sort($paths, SORT_STRING);

        return $paths;
    }
}
