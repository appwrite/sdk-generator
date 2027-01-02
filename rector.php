<?php

declare(strict_types=1);

use Rector\CodeQuality\Rector\Catch_\ThrowWithPreviousExceptionRector;
use Rector\Config\RectorConfig;
use Rector\Php85\Rector\Property\AddOverrideAttributeToOverriddenPropertiesRector;
use Rector\PHPUnit\Set\PHPUnitSetList;

return RectorConfig::configure()
    ->withImportNames()
    ->withPaths([
        'rector.php',
        __DIR__ . '/bin/parity',
        __DIR__ . '/example.php',
        __DIR__ . '/src',
        __DIR__ . '/tests',
    ])
    ->withSkipPath(__DIR__ . '/vendor')
    ->withSkipPath(__DIR__ . '/tests/resources')
    ->withSkipPath(__DIR__ . '/tests/e2e/sdks/*')
    ->withSkipPath(__DIR__ . '/tests/generation/sdks/*')
    ->withSkipPath(__DIR__ . '/tests/parity/build/*')
    ->withPhpSets(php85: true)
    ->withPreparedSets(
        deadCode: true,
        codeQuality: true,
        typeDeclarations: true
    )
    ->withSets([
        PHPUnitSetList::PHPUNIT_CODE_QUALITY,
    ])
    ->withSkip([
        ThrowWithPreviousExceptionRector::class,
        AddOverrideAttributeToOverriddenPropertiesRector::class,
    ]);
