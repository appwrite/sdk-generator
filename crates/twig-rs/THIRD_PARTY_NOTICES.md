# Third-party notices

## Twig (BSD-3-Clause)

twig-rs is an independent re-implementation of the Twig template language. It is **not** a
derivative of Twig's PHP code at run time, but it is built against it and reproduces parts of it:

- the behaviour, error messages, deprecation texts, tables and test cases ported from
  [Twig 3.32.1](https://github.com/twigphp/Twig) (the integration fixtures under
  `tests/Fixtures`, the PHPUnit tests, and the lookup tables in the escaper, date and
  `format` code);
- golden files in `conformance/golden/`, generated against the PHP reference implementation over
  templates and data derived from those fixtures;
- the `vendor/twig` git submodule, which carries Twig's own `LICENSE` and is only used to run the
  conformance suite (it is not part of any build artefact).

Twig is distributed under the following licence:

```
Copyright (c) 2009-present by the Twig Team.

All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

    * Redistributions of source code must retain the above copyright notice,
      this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above copyright notice,
      this list of conditions and the following disclaimer in the documentation
      and/or other materials provided with the distribution.
    * Neither the name of Twig nor the names of its contributors
      may be used to endorse or promote products derived from this software
      without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

"Twig" is a trademark of its owners; twig-rs is not affiliated with or endorsed by the Twig
team or SensioLabs.

## Rust dependencies

The core crate (`twig-rs`) in its default build (as well as with `derive`/`embed`), its
proc-macro crate (`twig-embed`), and `twig-intl` have **zero external third-party dependencies**.

Optional features and workspace crates use the following third-party crates (transitive
dependencies carry their own notices; `cargo tree` and `cargo metadata` list them):

| Crate | Workspace member | Licence | Used for |
| --- | --- | --- | --- |
| `serde` | `twig-rs` (opt-in feature `serde`) | MIT OR Apache-2.0 | `Value::from_serialize`, `Array::from_serialize`, `render_serialize` |
| `encoding_rs` | `twig-encoding` (optional extension) | (Apache-2.0 OR MIT) AND BSD-3-Clause | WHATWG charset decoding/encoding and `convert_encoding` |
| `pulldown-cmark` | `twig-markdown` (optional extension) | MIT | `MarkdownExtension` (`markdown_to_html`) |
| `jiff-tzdb` | `twig-wasm` (feature `tzdb`), `twig-tzpack` | Unlicense OR MIT | Bundled IANA TZif data for WASM builds without `/usr/share/zoneinfo` |
| `serde_json` | `twig-conformance` (internal) | MIT OR Apache-2.0 | Conformance fixture harness |
| `regex` | `twig-conformance` (internal) | MIT OR Apache-2.0 | Conformance fixture harness |

## Unicode data (Unicode License V3)

Two crates embed tables generated from Unicode data. They remain free of third-party code
dependencies; the data is covered by the Unicode licence below.

| Data | Where | Used for |
| --- | --- | --- |
| Unicode Character Database 17.0 (grapheme cluster properties) | `crates/twig/src/ext/string/grapheme_data.rs` | `UnicodeString` length, `slice`, `truncate`, `wordwrap` |
| Unicode Character Database 16.0 (decompositions, combining classes, general categories, scripts) and Unicode Character Database 15.0 (two general categories) and ICU 78.1 transliteration rules for Cyrillic, Greek, Georgian, Armenian, Hebrew and Arabic (from CLDR; © Unicode, Inc.) | `crates/twig/src/ext/string/translit/data.bin`, rule sources in `crates/twig/gen/slug/icu/` | the built-in slugger of `StringExtension` |
| Unicode CLDR 48 (locale data: number and date patterns, month, weekday, region, language, currency and zone names) | `crates/twig-intl/src/locales/` | `twig-intl` formatting and display names |

```
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

## Symfony String (MIT)

The built-in slugger of `StringExtension` follows the steps of `AsciiSlugger` and
`UnicodeString::ascii()` and embeds the Latin transliteration table
`AbstractUnicodeString::TRANSLIT` of symfony/string 8.2.1 (`crates/twig/gen/slug/symfony.json`,
compiled into `crates/twig/src/ext/string/translit/data.bin`).

```
Copyright (c) 2019-present Fabien Potencier

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished
to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

The same table holds 275 measured answers of glibc's `iconv` (`crates/twig/gen/slug/iconv.tsv`):
which ASCII text it gives for a character. No glibc code or data file is included.

## Code derived from third-party hash functions

`crates/twig/src/hash/` contains two in-house implementations that follow published designs. No source file
of the projects below is copied; the structure and constants are reimplemented, and the notices are kept
because the designs and test vectors are theirs.

### foldhash (Zlib) -- `hash/fold.rs`

The hasher behind `Array` is structurally derived from [`foldhash`](https://github.com/orlp/foldhash) by
Orson Peters (128-bit sponge for integer writes, folded multiply as mixing step, length-dependent short
path, two-lane long path, and the cfg split between a 128-bit product and a 32-bit approximation). It is
not byte-compatible with it. foldhash is distributed under the Zlib licence:

```
Copyright (c) 2024 Orson Peters

This software is provided 'as-is', without any express or implied warranty. In
no event will the authors be held liable for any damages arising from the use of
this software.

Permission is granted to anyone to use this software for any purpose, including
commercial applications, and to alter it and redistribute it freely, subject to
the following restrictions:

1. The origin of this software must not be misrepresented; you must not claim
   that you wrote the original software. If you use this software in a product,
   an acknowledgment in the product documentation would be appreciated but is
   not required.

2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.

3. This notice may not be removed or altered from any source distribution.
```

### xxHash (BSD-2-Clause) and xxhash-rust (BSL-1.0) -- `hash/xxh3/`

The scalar XXH3 port (64 and 128 bit, default secret) follows the algorithm, constants and default secret of
[xxHash](https://github.com/Cyan4973/xxHash) by Yann Collet (BSD-2-Clause), and was checked against, and its
test vectors generated with, [`xxhash-rust`](https://github.com/DoumanAsh/xxhash-rust) by Douman (BSL-1.0).
The xxHash licence:

```
xxHash Library
Copyright (c) 2012-2021 Yann Collet
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

`xxhash-rust` is Boost Software License 1.0 (https://www.boost.org/LICENSE_1_0.txt); it is not a dependency
of any build and no code of it is included.
