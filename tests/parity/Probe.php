<?php

declare(strict_types=1);

namespace Tests\Parity;

use Appwrite\SDK\Language\GraphQL;
use Override;

/**
 * A language that prints what every shared filter returns for every part of the
 * document, so the filters are compared before a language uses them.
 */
final class Probe extends GraphQL
{
    #[Override]
    public function getName(): string
    {
        return 'Probe';
    }

    #[Override]
    public function supportsStreams(): bool
    {
        return true;
    }

    #[Override]
    public function getFiles(): array
    {
        return [
            [
                'scope'         => 'default',
                'destination'   => 'document.txt',
                'template'      => 'parity/document.txt.twig',
            ],
            [
                'scope'         => 'service',
                'destination'   => 'services/{{ service.name }}.txt',
                'template'      => 'parity/service.txt.twig',
            ],
            [
                'scope'         => 'definition',
                'destination'   => 'definitions/{{ definitionName }}.txt',
                'template'      => 'parity/model.txt.twig',
            ],
            [
                'scope'         => 'requestModel',
                'destination'   => 'requests/{{ requestModelName }}.txt',
                'template'      => 'parity/request.txt.twig',
            ],
            [
                'scope'         => 'enum',
                'destination'   => 'enums/{{ enum.title | caseKebab }}.txt',
                'template'      => 'parity/enum.txt.twig',
            ],
        ];
    }
}
