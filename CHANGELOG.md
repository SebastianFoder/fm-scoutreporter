# [1.32.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.31.1...v1.32.0) (2026-12-13)


### Bug Fixes

* **desktop:** accept a relative --user-data-dir ([140829a](https://github.com/SebastianFoder/fm-scoutreporter/commit/140829a761dfb274adc5e554bd353f92bac74824))
* **desktop:** keep a scrolled page's pick list labels under the header (software renderer) ([b413a68](https://github.com/SebastianFoder/fm-scoutreporter/commit/b413a68dc200defdceb2a91c61d460c623a9ef0d))
* **desktop:** key caps in empty states as their own widgets ([c874537](https://github.com/SebastianFoder/fm-scoutreporter/commit/c87453779db1eefb793324da88b89f800a04002d))
* **desktop:** no scan buttons on the Scans page (the header has them) ([02df169](https://github.com/SebastianFoder/fm-scoutreporter/commit/02df169330b9b4eb893a34938f856a03d388151c))
* **desktop:** no synthetic italic for Arabic or CJK text (it drew as empty boxes) ([1fcd862](https://github.com/SebastianFoder/fm-scoutreporter/commit/1fcd86220f25cef45c917c2f491ac307c74e7759))
* **desktop:** room under the last row, Growth in the page, shared icons on Players ([3b26e3e](https://github.com/SebastianFoder/fm-scoutreporter/commit/3b26e3e7a8ff9e2101b2c52065b1a0f1da323d19))
* **desktop:** staff in the page, shared icons, scan group dividers ([546b6be](https://github.com/SebastianFoder/fm-scoutreporter/commit/546b6be5b932d2e34714defd689be0042a4f2b7e))
* **desktop:** staff, backroom, growth and scans polish ([1555501](https://github.com/SebastianFoder/fm-scoutreporter/commit/1555501730c752b00a9ad936f1cb3b42ac135614))
* **desktop:** standard Cyrillic letters and side panel shadow in the software renderer ([b2e53cf](https://github.com/SebastianFoder/fm-scoutreporter/commit/b2e53cff4f9cff66c04fa02ca79f396a1276fca4))
* **parity:** find the Rust build in CARGO_TARGET_DIR when it is set ([757bdda](https://github.com/SebastianFoder/fm-scoutreporter/commit/757bdda47af1c066b736b2239c3be920c3b9f002))
* **reader:** ages on FM's own date, not the last match date ([eca5dc4](https://github.com/SebastianFoder/fm-scoutreporter/commit/eca5dc43709c3f5609a1e075cae54c2f7ca8ab64))
* **reader:** read FM 27.2's Player Search (entries hold the UID, not the person) ([f57e1ca](https://github.com/SebastianFoder/fm-scoutreporter/commit/f57e1ca8f652d904c09073a8de8cf6a9b841d187))
* **scan-db:** iterate the slots instead of indexing them (clippy 1.100) ([8ac5175](https://github.com/SebastianFoder/fm-scoutreporter/commit/8ac51758f1a3af53fef7263b36e8de6854228528))


### Features

* **desktop:** architecture brief, test automation, software renderer by default ([4dfe5a1](https://github.com/SebastianFoder/fm-scoutreporter/commit/4dfe5a1eb4276066ffc6eea14876832c47270d32))
* **desktop:** Best XI and Squad analysis screens ([64dd3fc](https://github.com/SebastianFoder/fm-scoutreporter/commit/64dd3fc1faa39425fc90b64b4a55aa1d93944590))
* **desktop:** Best XI and Squad open players in the side panel; shared icons and headers ([4c0ab63](https://github.com/SebastianFoder/fm-scoutreporter/commit/4c0ab633232e977fe21fe3f74120abf1d7af1a81))
* **desktop:** Best XI and Squad polish: titles, grouped formation list, responsive pitch ([237896a](https://github.com/SebastianFoder/fm-scoutreporter/commit/237896a73769dcb71c6bfff36d39795900d17217))
* **desktop:** closing the window quits the app by default ([f3820bb](https://github.com/SebastianFoder/fm-scoutreporter/commit/f3820bb03862dc4a07ca0cf09eb809f90d999d46))
* **desktop:** header that fits every width, keyboard focus, one-line table headers, tables in the page ([a6bd5df](https://github.com/SebastianFoder/fm-scoutreporter/commit/a6bd5df96af7df91fa8d54afb75ff7455cf62b56))
* **desktop:** import the Electron app's settings on the first start ([7ac0739](https://github.com/SebastianFoder/fm-scoutreporter/commit/7ac073928b6ab2779556f2a62fc8f0381850b095))
* **desktop:** native iced app shell, desktop screens and shared widgets ([3b56f3b](https://github.com/SebastianFoder/fm-scoutreporter/commit/3b56f3b0a8e215b432f41987c812cd3d180b7995))
* **desktop:** native installer, its tests and the release workflow (Phase 4) ([a972110](https://github.com/SebastianFoder/fm-scoutreporter/commit/a9721107905663802fc38c3a4e4945698595a902))
* **desktop:** one shared tooltip helper ([c37b377](https://github.com/SebastianFoder/fm-scoutreporter/commit/c37b377daadd87fe858caa5bd67c8d8ff034b062))
* **desktop:** Players list, profile, compare and the weights, columns and colour settings ([09f2b81](https://github.com/SebastianFoder/fm-scoutreporter/commit/09f2b8125f8dfa4915c7abb43a9dada4be0d1852))
* **desktop:** Players side-by-side tooling, attribute column widths, list bench ([1693015](https://github.com/SebastianFoder/fm-scoutreporter/commit/16930156d96eca0b7488d9c8391feabe3de713be))
* **desktop:** polish Players and Settings ([f8fe9c7](https://github.com/SebastianFoder/fm-scoutreporter/commit/f8fe9c7553586b2671c370979ac2e03e88ae4657))
* **desktop:** select and copy any text in the player and staff views ([4060307](https://github.com/SebastianFoder/fm-scoutreporter/commit/40603077f311f459c4dd75eb3923e1c49a8bb728))
* **desktop:** ship the Rust reader in the Electron app ([6aee100](https://github.com/SebastianFoder/fm-scoutreporter/commit/6aee10049ff3ea52609e3d7f61612e8394a8f514))
* **desktop:** Staff and Best backroom screens, compact staff data ([3df2959](https://github.com/SebastianFoder/fm-scoutreporter/commit/3df295966e835b0b9c3487dec508da537c992ff7))
* **desktop:** the player's name in the profile can be selected and copied ([764f6b2](https://github.com/SebastianFoder/fm-scoutreporter/commit/764f6b2f6224b5a26c1518a0a823396d2f6d1c8b))
* **reader:** verify FM 27.2 and show the verified versions in About ([cd69e1c](https://github.com/SebastianFoder/fm-scoutreporter/commit/cd69e1c79849d8aa67c0c33f6a586f153efab708))


### Performance Improvements

* **desktop:** smooth scrolling in the software renderer; headless test runs ([23c724d](https://github.com/SebastianFoder/fm-scoutreporter/commit/23c724dba0491db7ee16150394b95465022ea54c))

## [1.31.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.31.0...v1.31.1) (2026-12-04)


### Performance Improvements

* faster full scans, instant desktop reopen, prerendered website ([#28](https://github.com/SebastianFoder/fm-scoutreporter/issues/28)) ([35dc293](https://github.com/SebastianFoder/fm-scoutreporter/commit/35dc293f865ab4091db6a754102e42e0303e5409))

# [1.31.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.30.1...v1.31.0) (2026-12-03)


### Features

* **i18n:** 20 languages, Arabic right-to-left layout and a compact language picker ([#27](https://github.com/SebastianFoder/fm-scoutreporter/issues/27)) ([5be095a](https://github.com/SebastianFoder/fm-scoutreporter/commit/5be095a8c64a79ffdda4bab48bc31aa6d642e068))

## [1.30.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.30.0...v1.30.1) (2026-12-01)


### Bug Fixes

* **desktop:** keep the Players toolbar on one row with long role names ([#25](https://github.com/SebastianFoder/fm-scoutreporter/issues/25)) ([74330c5](https://github.com/SebastianFoder/fm-scoutreporter/commit/74330c5a57bf8d808b1639fbbf4388f7e6c247a7))

# [1.30.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.29.2...v1.30.0) (2026-11-30)


### Features

* add a squad-to-signing scouting workflow ([#24](https://github.com/SebastianFoder/fm-scoutreporter/issues/24)) ([d55a1c0](https://github.com/SebastianFoder/fm-scoutreporter/commit/d55a1c0e72defb84f9f04ca6ad3c1d76e75a65c3))

## [1.29.2](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.29.1...v1.29.2) (2026-11-27)


### Bug Fixes

* **desktop:** keep the taskbar pin when installing an in-app update ([#23](https://github.com/SebastianFoder/fm-scoutreporter/issues/23)) ([c55f53e](https://github.com/SebastianFoder/fm-scoutreporter/commit/c55f53e1dfa67148d3289beaa4aeaebf3c115b2c))

## [1.29.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.29.0...v1.29.1) (2026-11-27)


### Bug Fixes

* hide players your club has out on loan when "Show my club" is off ([#22](https://github.com/SebastianFoder/fm-scoutreporter/issues/22)) ([4a4b664](https://github.com/SebastianFoder/fm-scoutreporter/commit/4a4b66427464b6485d288e9a12433e1eb5c3bfeb))

# [1.29.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.28.3...v1.29.0) (2026-11-27)


### Features

* match player and staff detail scores to the table's ranking ([#21](https://github.com/SebastianFoder/fm-scoutreporter/issues/21)) ([1d09672](https://github.com/SebastianFoder/fm-scoutreporter/commit/1d096720392c11c12b6f0ab3379e40409de9e0d1))

## [1.28.3](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.28.2...v1.28.3) (2026-11-27)


### Bug Fixes

* weight mismatches from the research log (Strength reason, weight caveats, HoYD) ([#20](https://github.com/SebastianFoder/fm-scoutreporter/issues/20)) ([68eeb99](https://github.com/SebastianFoder/fm-scoutreporter/commit/68eeb995f04c5b277168e87cd0c68d127b4b9424)), closes [#64](https://github.com/SebastianFoder/fm-scoutreporter/issues/64)

## [1.28.2](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.28.1...v1.28.2) (2026-11-26)


### Bug Fixes

* **web:** serve /favicon.ico (16, 32 and 48 px from the logo) ([b4acd77](https://github.com/SebastianFoder/fm-scoutreporter/commit/b4acd77d5fab18fda7f88559bd820a20a16b56d7))

## [1.28.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.28.0...v1.28.1) (2026-11-26)


### Bug Fixes

* **web:** address SEO and answer-engine audit findings ([#19](https://github.com/SebastianFoder/fm-scoutreporter/issues/19)) ([3e0a283](https://github.com/SebastianFoder/fm-scoutreporter/commit/3e0a283f1709784be513cb61e26e2de42696c8e8))

# [1.28.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.27.0...v1.28.0) (2026-11-26)


### Features

* language URLs, AI search pages, llms.txt and SoftwareApplication data ([#18](https://github.com/SebastianFoder/fm-scoutreporter/issues/18)) ([1d5c248](https://github.com/SebastianFoder/fm-scoutreporter/commit/1d5c248dbabbf85c008fe8e1581e552ac0291101))

# [1.27.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.26.3...v1.27.0) (2026-11-26)


### Features

* translate the website and desktop app into 8 languages ([#17](https://github.com/SebastianFoder/fm-scoutreporter/issues/17)) ([bc6b44e](https://github.com/SebastianFoder/fm-scoutreporter/commit/bc6b44e4ef2e31b85fba36dbdc8f80f4cacd55aa))

## [1.26.3](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.26.2...v1.26.3) (2026-11-26)


### Bug Fixes

* count every player page as /players/[id] in Umami ([6a61ccf](https://github.com/SebastianFoder/fm-scoutreporter/commit/6a61ccf0ba3bf7c21c83e9558a65a6bc6a7fee0b))

## [1.26.2](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.26.1...v1.26.2) (2026-11-25)


### Bug Fixes

* load the Umami tracker from stats.sebastianfoder.com/app.js ([740be40](https://github.com/SebastianFoder/fm-scoutreporter/commit/740be4058d841178758bc147f292f029e8d1a4e1))

## [1.26.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.26.0...v1.26.1) (2026-11-25)


### Bug Fixes

* **desktop:** allow the project hub footer badge in the app's CSP ([db88142](https://github.com/SebastianFoder/fm-scoutreporter/commit/db8814273ab2cc09b9430599615a5301c85bce2f))

# [1.26.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.25.0...v1.26.0) (2026-11-25)


### Features

* self-hosted Umami analytics on the website and desktop app ([12ca4d9](https://github.com/SebastianFoder/fm-scoutreporter/commit/12ca4d92477d33cbe8c9b009d02a7923c107d429))

# [1.25.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.24.2...v1.25.0) (2026-11-25)


### Features

* **web:** link footer to Sebastian Foder's project hub ([24a91c5](https://github.com/SebastianFoder/fm-scoutreporter/commit/24a91c54c35977de9ec7da8f0a06b2266a2be31d))

## [1.24.2](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.24.1...v1.24.2) (2026-11-18)


### Bug Fixes

* **reader:** treat FM27 27.1 as a verified version ([7a1bb47](https://github.com/SebastianFoder/fm-scoutreporter/commit/7a1bb478837602551a7e13968208ab725c4e80d6))

## [1.24.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.24.0...v1.24.1) (2026-11-16)


### Bug Fixes

* score attribute ranges at their midpoint instead of 0 in CSV import ([b91831c](https://github.com/SebastianFoder/fm-scoutreporter/commit/b91831cc95bf72cf3ef605b4d737f760ab5c3aab))

# [1.24.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.23.0...v1.24.0) (2026-11-14)


### Features

* FM27 role weights from FM Match Lab's position study, WB/6 split into WB and DM ([5c50b77](https://github.com/SebastianFoder/fm-scoutreporter/commit/5c50b7744d3775c06a24d7542b8c5d172f8ff0ac))

# [1.23.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.22.0...v1.23.0) (2026-11-14)


### Features

* show or hide your own players and staff, starred scans first ([0403732](https://github.com/SebastianFoder/fm-scoutreporter/commit/040373227c2de5273181c4fdc4a6a9b06541f9cf))

# [1.22.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.21.0...v1.22.0) (2026-11-14)


### Features

* **desktop:** rename and star stored scans ([de7ece9](https://github.com/SebastianFoder/fm-scoutreporter/commit/de7ece9429b52362a6bf4a85474800ce9f5c258d))
* one Settings panel for weights, columns, look and the desktop app ([d25b542](https://github.com/SebastianFoder/fm-scoutreporter/commit/d25b5421ea2437e91dd20c2a54c819794ed526f4))

# [1.21.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.20.0...v1.21.0) (2026-11-14)


### Bug Fixes

* **desktop:** load the bundled fonts, so text is not blurry ([44feacf](https://github.com/SebastianFoder/fm-scoutreporter/commit/44feacf95f3a3d965d6d50cf02babb8c1c2b3601))


### Features

* **desktop:** load whole-save scans automatically, no limit settings ([181ad15](https://github.com/SebastianFoder/fm-scoutreporter/commit/181ad15abcdfb03d05d494b6e25da24fa41425b1))

# [1.20.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.19.0...v1.20.0) (2026-11-14)


### Features

* **desktop:** no CSV import panel in the desktop app ([497eb3c](https://github.com/SebastianFoder/fm-scoutreporter/commit/497eb3c234a440e1bad1f8eecdc1c7db8d34d149))
* **desktop:** Scan search and Scan save buttons, simpler scan settings ([416362b](https://github.com/SebastianFoder/fm-scoutreporter/commit/416362b5551d41c7ead654dce7eede2774a7a3dc))
* one Players section with a Wonderkids view and Best XI tab ([4021928](https://github.com/SebastianFoder/fm-scoutreporter/commit/4021928e2e547eb2e513878b5926d159afc94248))
* Players is one page with a Best XI button ([cc687e9](https://github.com/SebastianFoder/fm-scoutreporter/commit/cc687e97a7f571e42866ebd7c7495f2070ce3729))

# [1.19.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.18.0...v1.19.0) (2026-11-14)


### Features

* screenshots of the app on the home page, download page and README ([0cfbcb6](https://github.com/SebastianFoder/fm-scoutreporter/commit/0cfbcb68697368405c40c6059a5c577d1779815b))

# [1.18.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.17.2...v1.18.0) (2026-11-13)


### Bug Fixes

* **desktop:** keep weights, highlights and formations between launches ([3ee1db5](https://github.com/SebastianFoder/fm-scoutreporter/commit/3ee1db534ad11accd35efe7db2f25643c69cb305))


### Features

* **desktop:** tell you about new versions and update in one click ([8b71fbe](https://github.com/SebastianFoder/fm-scoutreporter/commit/8b71fbe1f85082ab6a0ed0a568077bda9d3ba508))

## [1.17.2](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.17.1...v1.17.2) (2026-11-13)


### Bug Fixes

* **download:** link to the desktop releases and show a new one within 10 minutes ([79c08a1](https://github.com/SebastianFoder/fm-scoutreporter/commit/79c08a1387ee96899d30a3b5263d8e10ed288da6))

## [1.17.1](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.17.0...v1.17.1) (2026-11-13)


### Performance Improvements

* **reader:** open FM's memory faster ([4172a6e](https://github.com/SebastianFoder/fm-scoutreporter/commit/4172a6e706e6bd9ad3e4d49f6a4a91223eeaadc5))
* **reader:** read clubs' squads in parallel ([a1fe6e6](https://github.com/SebastianFoder/fm-scoutreporter/commit/a1fe6e660c65b1f7a3b116d50ef2560df87b2655))
* **reader:** read memory a page at a time when reading people ([7ebde00](https://github.com/SebastianFoder/fm-scoutreporter/commit/7ebde0060bd00d5ebb1e3194ffd1472c1859b9dc))
* **reader:** read only the people a search scan keeps ([d1c6a2c](https://github.com/SebastianFoder/fm-scoutreporter/commit/d1c6a2cd51d557158345c7f314a659dc054dd5d8))
* **reader:** share the scan pass's memory pieces between workers ([83c9478](https://github.com/SebastianFoder/fm-scoutreporter/commit/83c9478e35c4e79ed229b9ad9286e95939692eb2))
* **reader:** time each scan step and split finding people from reading them ([e14a256](https://github.com/SebastianFoder/fm-scoutreporter/commit/e14a256ba60ba12443a3ded5ce1c60d805d96adc))

# [1.17.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.16.0...v1.17.0) (2026-11-13)


### Features

* publish the desktop app as GitHub Releases and add a download page ([ad7c1da](https://github.com/SebastianFoder/fm-scoutreporter/commit/ad7c1da1d3426ed569de936fc4d9c154440b32ba))

# [1.16.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.15.0...v1.16.0) (2026-11-13)


### Features

* open players in a side panel and show their value in the player list ([c08f6a7](https://github.com/SebastianFoder/fm-scoutreporter/commit/c08f6a704c83c352fd121dd36aa835c144310aa4))

# [1.15.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.14.0...v1.15.0) (2026-11-13)


### Features

* **desktop:** use the Scout Reporter icon instead of Electron's ([f2038ad](https://github.com/SebastianFoder/fm-scoutreporter/commit/f2038adb881b741726dd8d763269091ee23a9ddd))

# [1.14.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.13.0...v1.14.0) (2026-11-13)


### Bug Fixes

* **desktop:** honour Hide CA/PA when a scan is used before settings load ([0836614](https://github.com/SebastianFoder/fm-scoutreporter/commit/083661402da86a9cdf1d369d81d89e6f5b452578))


### Features

* **desktop:** add the Electron desktop app for Windows ([0aba791](https://github.com/SebastianFoder/fm-scoutreporter/commit/0aba7918f9f1b53ea39d6e9059b8b5e71f7f5aec))
* **desktop:** make a scan an export of your FM search, with a hidden attributes switch ([2c5b921](https://github.com/SebastianFoder/fm-scoutreporter/commit/2c5b92170fda2ff14cce0609a8e2974c91cbb5e8))
* **desktop:** read FM's own search result, to load only players who would join ([62bd2eb](https://github.com/SebastianFoder/fm-scoutreporter/commit/62bd2eb7742b3da831dd35eb5645e9b1ac157091))
* **desktop:** store scans in SQLite and load only what the screens need ([fb0cee6](https://github.com/SebastianFoder/fm-scoutreporter/commit/fb0cee60d1a2cd39203a02c0cb64482cad6f83ab))
* keep imports in IndexedDB so full-database imports fit ([4c2233d](https://github.com/SebastianFoder/fm-scoutreporter/commit/4c2233d83f2ea5301051c86972a1f53c6e83971c))
* **reader:** add the Windows memory reader, adapted from FMSuperScout ([55ea9a4](https://github.com/SebastianFoder/fm-scoutreporter/commit/55ea9a4413e67822f10bdc56958aa20bce393ed5))

# [1.13.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.12.0...v1.13.0) (2026-11-11)


### Features

* **staff:** lock in and remove backroom picks ([32f062c](https://github.com/SebastianFoder/fm-scoutreporter/commit/32f062c77a1da26d74659d263dce53e8673cd95c))

# [1.12.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.11.0...v1.12.0) (2026-11-11)


### Features

* **squad:** add squad analysis and fm-style formation editor ([0f097c9](https://github.com/SebastianFoder/fm-scoutreporter/commit/0f097c9e294405707589b82ce3536d7e8f1e202f))

# [1.11.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.10.0...v1.11.0) (2026-11-11)


### Features

* **staff:** add staff mode and best backroom ([ad3d21e](https://github.com/SebastianFoder/fm-scoutreporter/commit/ad3d21e930d4694d0dec720bed38b9cb5cf9187d))

# [1.10.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.9.0...v1.10.0) (2026-11-11)


### Features

* **seo:** add site metadata, sitemap, share card and faq page ([940fd76](https://github.com/SebastianFoder/fm-scoutreporter/commit/940fd7673b0d8a68fc185c5b575adbe3eea98467))

# [1.9.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.8.0...v1.9.0) (2026-11-11)


### Features

* **grades:** give grade stamps gloss, inner glow and a moving fill ([3dc6beb](https://github.com/SebastianFoder/fm-scoutreporter/commit/3dc6beb847152d163a5c11d45c6327f5a17bc44a))

# [1.8.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.7.0...v1.8.0) (2026-11-11)


### Features

* **grades:** add s++ to f grade stamps on players ([4e9e76c](https://github.com/SebastianFoder/fm-scoutreporter/commit/4e9e76cf592c33c55e319db279245985da76aaf9))
* **potential:** ground growth in fm27 training data and add development plan ([aa6ceef](https://github.com/SebastianFoder/fm-scoutreporter/commit/aa6ceef2f25964b81f97979b0d26127f6ebc2b56))

# [1.7.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.6.0...v1.7.0) (2026-11-10)


### Features

* **views:** rename v1/v2 views to Standard and Hidden Attributes ([fbddba0](https://github.com/SebastianFoder/fm-scoutreporter/commit/fbddba098cb39f562dc88213108fcd7f8eff00b0))

# [1.6.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.5.0...v1.6.0) (2026-11-10)


### Features

* **best-xi:** add best eleven picker with formation and budget limits ([c5a6164](https://github.com/SebastianFoder/fm-scoutreporter/commit/c5a6164a2d4850b8176645865cc59f1217de067f))

# [1.5.0](https://github.com/SebastianFoder/fm-scoutreporter/compare/v1.4.2...v1.5.0) (2026-11-10)


### Features

* add FM27 benchmark profiles and wonderkid mode ([04b1f04](https://github.com/SebastianFoder/fm-scoutreporter/commit/04b1f040d7089d66c7fbc435eaa910aa3493bf90))
* **ui:** redesign the interface as a data-first scouting tool ([3f3c17c](https://github.com/SebastianFoder/fm-scoutreporter/commit/3f3c17c2af361a42d2f79bb7a43d3f357b9a5419))

## [1.4.2](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.4.1...v1.4.2) (2026-11-10)


### Bug Fixes

* **parser:** support comma-delimited FM27 exports ([192402a](https://github.com/SebastianFoder/fm26-scoutreporter/commit/192402af50d2d455ee5f00c0838aef17be263c25))

## [1.4.1](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.4.0...v1.4.1) (2026-04-10)


### Bug Fixes

* **mustermann:** filter defend/support/create/score by card percentiles ([c614baf](https://github.com/SebastianFoder/fm26-scoutreporter/commit/c614baffe0506694cd17d0e4e0a6b782ef7feb0f))

# [1.4.0](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.3.1...v1.4.0) (2026-04-10)


### Features

* **app:** add mustermann mode and expand stat import support ([e7713d0](https://github.com/SebastianFoder/fm26-scoutreporter/commit/e7713d05932de2127ba0aaa3e2038f3a360fcb92))

## [1.3.1](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.3.0...v1.3.1) (2026-04-09)


### Bug Fixes

* **moneyball:** handle null stored weights in migrateWeightsProfile ([4686f79](https://github.com/SebastianFoder/fm26-scoutreporter/commit/4686f79813c15b97ae675dacfbe15ac532855dfa))

# [1.3.0](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.2.1...v1.3.0) (2026-04-09)


### Features

* **app:** add moneyball and attribute modes ([3f3ab7b](https://github.com/SebastianFoder/fm26-scoutreporter/commit/3f3ab7b963f248eeb1161dc1a3c2ce55f5b4713f))

## [1.2.1](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.2.0...v1.2.1) (2026-04-05)


### Bug Fixes

* **players:** preserve scroll and clamp page on list URL updates ([faafb89](https://github.com/SebastianFoder/fm26-scoutreporter/commit/faafb890ab0d52266957a5f9017c282e74baee6f))

# [1.2.0](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.1.0...v1.2.0) (2026-04-05)


### Features

* **players:** add debounced name search with shareable q param ([407ed1d](https://github.com/SebastianFoder/fm26-scoutreporter/commit/407ed1da1978bb97a4f0f7e72ab0345a0ff55267))

# [1.1.0](https://github.com/SebastianFoder/fm26-scoutreporter/compare/v1.0.0...v1.1.0) (2026-04-05)


### Features

* **ui:** align app with neo-brutalist design system ([542cac7](https://github.com/SebastianFoder/fm26-scoutreporter/commit/542cac70098636a3d36d3bae1036c9bbbf7959a9))

# 1.0.0 (2026-04-05)


### Features

* improve players and compare flows; add semantic release ([8cc87f4](https://github.com/SebastianFoder/fm26-scoutreporter/commit/8cc87f409197cbced7e0413dbaac9445ad190729))
