# Third-party notices

Scout Reporter is MIT licensed (see `LICENSE`). It includes or adapts work from the projects below,
which are also MIT licensed. Their licence texts follow.

| Project | What Scout Reporter uses |
| --- | --- |
| [FMSuperScout](https://github.com/mavarobli/FMSuperScout) by mavarobli | The memory reader in `crates/reader/` (and the earlier C# one in `reader/`) is adapted from it (see `crates/reader/UPSTREAM.md`). |
| [fm-scoring](https://github.com/jamiebolden/fm-scoring) by Jamie Bolden | Age benchmarks, CA costs, staff weights, training research and the role weights up to v1.23 (`packages/core/fm27/`, `packages/core/staff/`). |
| [FM Match Lab](https://github.com/caiograco289/Fm-Match-Lab) by caiograco289 | The FM27 role weights are based on its studies (Study 13b, attribute value by position). |

## FMSuperScout

Also in `crates/reader/LICENSE-FMSuperScout`, shipped next to the reader in the desktop app.

```text
MIT License

Copyright (c) 2026 mavarobli

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## fm-scoring

```text
MIT License

Copyright (c) 2026 Jamie Bolden

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## FM Match Lab

```text
MIT License

Copyright (c) 2026 FM27 Tactics contributors (lqf0624/fm-tactics-lab)
Copyright (c) 2026 FM27 Match Engine Laboratory for macOS contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Native desktop app (crates/desktop)

The native desktop app bundles or adapts these; their licences are not MIT, or are MIT with their
own notice. The installer puts the full licence texts in the install folder's `licenses` folder
(`crates/desktop/assets/fonts/OFL.txt`, `crates/desktop/assets/LICENSE-Lucide.txt`).

| Project | Licence | What the app uses |
| --- | --- | --- |
| [Sofia Sans](https://fonts.google.com/specimen/Sofia+Sans) by Lettersoup | SIL Open Font License 1.1 | Static TTF instances in `crates/desktop/assets/fonts` (made by `crates/desktop/scripts/make-fonts.py`), the same faces as the website. |
| [Lucide](https://lucide.dev) | ISC | Icon paths in `crates/desktop/src/icons.rs`, as on the website. |
| [iced](https://github.com/iced-rs/iced) | MIT | `crates/desktop/vendor/iced_graphics` is iced_graphics 0.14.0 with a one-line fix. |
