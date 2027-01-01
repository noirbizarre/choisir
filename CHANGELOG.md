# Changelog

All notable changes to this project will be documented in this file.

This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.0](https://github.com/noirbizarre/choisir/compare/0.6.0..0.7.0) - 2027-01-01

### 💫 Features

- **cli** Add the --color and --no-color options and color the help - ([870381a](https://github.com/noirbizarre/choisir/commit/870381a4168ae3593d377200708168f6803337b3))

### 🧹 Chores

- **tpl** Update the rust template - ([433169d](https://github.com/noirbizarre/choisir/commit/433169d97c5b044950e9a3e1046c2903749c8900))

### Tpl

- Render rust at main - ([528cc55](https://github.com/noirbizarre/choisir/commit/528cc55c47ecc419ef05ad5da1003cf492d56ff7))
- Render rust at main - ([ebe88e7](https://github.com/noirbizarre/choisir/commit/ebe88e77383cc542c98f7a41ed78ba646d1da79f))
- Render rust at main - ([4ed62c1](https://github.com/noirbizarre/choisir/commit/4ed62c1bad3096647a1fdc8290f463132be335af))
- Render rust at feat/bin-feature - ([404d188](https://github.com/noirbizarre/choisir/commit/404d188137544742199b91e4dc0afa4e9a9b0567))
- Render rust at feat/bin-feature - ([d611732](https://github.com/noirbizarre/choisir/commit/d611732a82a6aa6e64e795f00850609a6ca9376a))

## [0.6.0](https://github.com/noirbizarre/choisir/compare/0.5.2..0.6.0) - 2026-12-31

### 💫 Features

- **cli** Decide when output is colored with console-colors ([#31](https://github.com/noirbizarre/choisir/issues/31)) - ([18b94ad](https://github.com/noirbizarre/choisir/commit/18b94ad6c7b883365223cb71df83097a5cd99288))

## [0.5.2](https://github.com/noirbizarre/choisir/compare/0.5.1..0.5.2) - 2026-12-30

### 🏗️ Build

- **cli** Render errors with miette-console instead of miette's fancy feature ([#28](https://github.com/noirbizarre/choisir/issues/28)) - ([70284c4](https://github.com/noirbizarre/choisir/commit/70284c496b8d429537c60a959bcc8c0877ad0871))

## [0.5.1](https://github.com/noirbizarre/choisir/compare/0.5.0..0.5.1) - 2026-12-29

### 🐛 Bug Fixes

- **cli** Show key hints only when a prompt has extra keys ([#24](https://github.com/noirbizarre/choisir/issues/24)) - ([e8cb4f5](https://github.com/noirbizarre/choisir/commit/e8cb4f56aee0b68a5efc008de64846c3e22ec1f6))

### 📚 Documentation

- Record the command-line tool demos and hide build paths ([#27](https://github.com/noirbizarre/choisir/issues/27)) - ([b72cecb](https://github.com/noirbizarre/choisir/commit/b72cecb3f091846fa4900293386b2f6885bcaada))

### 🎨 Style

- **cli** Show progress as a green line followed by a blue dashed line ([#25](https://github.com/noirbizarre/choisir/issues/25)) - ([eb64e04](https://github.com/noirbizarre/choisir/commit/eb64e04b11cafd91fefb2994c14db8badc9e063b))
- **theme** Show ••• for an accepted password ([#26](https://github.com/noirbizarre/choisir/issues/26)) - ([6cb9bd5](https://github.com/noirbizarre/choisir/commit/6cb9bd51bfed12d832d1fe002a2d0bad122c5f93))

### 🔧 CI

- **release** Ignore the stage directory so cargo publish can run ([#22](https://github.com/noirbizarre/choisir/issues/22)) - ([1eb9b10](https://github.com/noirbizarre/choisir/commit/1eb9b106ee80f0217571724e2cb4e3e9d6dad4ec))

## [0.5.0](https://github.com/noirbizarre/choisir/compare/0.4.0..0.5.0) - 2026-12-28

### 💫 Features

- **cli** Add an optional command-line tool for scripts ([#20](https://github.com/noirbizarre/choisir/issues/20)) - ([87a8fcc](https://github.com/noirbizarre/choisir/commit/87a8fccaa1675477d47e74d95c47e619e2398353))

### 📚 Documentation

- Add demos to the command-line tool guide ([#21](https://github.com/noirbizarre/choisir/issues/21)) - ([36f95e4](https://github.com/noirbizarre/choisir/commit/36f95e4a0d8d60f9531c8fca01231686077a88f8))

### 🏗️ Build

- **deps** Bump the rust-dependencies group with 3 updates ([#17](https://github.com/noirbizarre/choisir/issues/17)) - ([ee69713](https://github.com/noirbizarre/choisir/commit/ee69713841be7a01b8f83443f66d721b648588df))

## [0.4.0](https://github.com/noirbizarre/choisir/compare/0.3.0..0.4.0) - 2026-12-02

### 💫 Features

- Add grouped multiselect and structured row rendering ([#15](https://github.com/noirbizarre/choisir/issues/15)) - ([b01691e](https://github.com/noirbizarre/choisir/commit/b01691e9f79e62144dcd1e06f4d982713adbc727))

## [0.3.0](https://github.com/noirbizarre/choisir/compare/0.2.0..0.3.0) - 2026-11-29

### 💫 Features

- Add payload-free error classification - ([a412fbc](https://github.com/noirbizarre/choisir/commit/a412fbcecf5895f1bf08cb3aaed72c52468d97e4))
- Add shared prompt lifecycle guards - ([a9560db](https://github.com/noirbizarre/choisir/commit/a9560db4befda6d68e5fe8a9eaf140f1f559c67b))
- Add semantic scripted sessions for widget testing - ([9a68bd8](https://github.com/noirbizarre/choisir/commit/9a68bd8c567288e3fa1c1bfa87b4f88739fcf622))
- Add composable theme decorators and display transformations - ([d61f638](https://github.com/noirbizarre/choisir/commit/d61f638dfbc7eb4ac1c303d7b3657ffe513b75a6))
- Support configurable reporting for selection widgets - ([af39e77](https://github.com/noirbizarre/choisir/commit/af39e77f1720ae33def9a72721411596b9a89d6e))
- Add associated shortcuts and advanced selection navigation - ([78823bd](https://github.com/noirbizarre/choisir/commit/78823bd4dce2b0e5e550edc240be942cf1d24fca))
- Add input constraints with hints and length counters - ([bf0b771](https://github.com/noirbizarre/choisir/commit/bf0b7711f4afecd5234f106b50532e1d2068560e))
- Add below placement and keep confirmation buttons together - ([35e9ca6](https://github.com/noirbizarre/choisir/commit/35e9ca69b165c9ed3e101cd7f9f6078361d6dc7c))

## [0.2.0](https://github.com/noirbizarre/choisir/compare/0.1.0..0.2.0) - 2026-11-28

### 💫 Features

- Add typed Input with ghost defaults and shared layout - ([6698d30](https://github.com/noirbizarre/choisir/commit/6698d306972b2cefcd57665cb07dafb0810abb93))
- Add inline option descriptions to prompt layouts - ([5335b8a](https://github.com/noirbizarre/choisir/commit/5335b8a3cb542517ae5fa1647d227cbc292e3cbc))
- Add configurable prompt help and layout - ([446acf6](https://github.com/noirbizarre/choisir/commit/446acf662375fcaf2b8b4854078d973a0c5223eb))

### 📚 Documentation

- Polish widget recordings and demonstrate fuzzy search - ([d96ca9f](https://github.com/noirbizarre/choisir/commit/d96ca9f395317c44f42b57bf0ceb566d76121a08))

### 🎨 Style

- Use bold-only questions in the default theme - ([9781fbc](https://github.com/noirbizarre/choisir/commit/9781fbc6ca78506c858923bed020afcd70783c43))

## 0.1.0 - 2026-11-28

### 💫 Features

- Add Dialoguer-compatible Confirm with filled buttons - ([5639456](https://github.com/noirbizarre/choisir/commit/56394568208731df8f014d977c8c21e77a4644dd))
- Unify question and answer styling across prompt types - ([21c36f9](https://github.com/noirbizarre/choisir/commit/21c36f9015162bdfce2e20b32d2a4afd1c63f241))
- Add a configurable blue prompt chevron - ([932bc4f](https://github.com/noirbizarre/choisir/commit/932bc4fb1824c3756dc0a135674370068254f378))
- Make configurable minimal styling the default theme - ([98131d4](https://github.com/noirbizarre/choisir/commit/98131d451f8e8490ca361c5b6fd62cd8f8007f50))
- Highlight search matches and add optional counter placement - ([68bd506](https://github.com/noirbizarre/choisir/commit/68bd50649413200ce152f7880bc614712af35990))
- Implement typed selection widgets with optional fuzzy search - ([15bf9c6](https://github.com/noirbizarre/choisir/commit/15bf9c6d43c4a8d29ba0f3a96eeec82e77ab6395))

### 📚 Documentation

- Demonstrate custom themes with partial label styling - ([0808d9f](https://github.com/noirbizarre/choisir/commit/0808d9f0d641275316d216a8619639f8420b8221))

### 🏗️ Build

- **deps** Initial lock - ([89d835e](https://github.com/noirbizarre/choisir/commit/89d835e441973794f8cee006bd136a7ff1a396aa))

### 🔧 CI

- Consolidate feature checks into the main workflow - ([a29aff3](https://github.com/noirbizarre/choisir/commit/a29aff36a00427998e3dfb668f9989dcb590962e))

### 🧹 Chores

- **tpl** Attach the rust template - ([52b8462](https://github.com/noirbizarre/choisir/commit/52b84625a2e0570f08155c68ee526d8dc992245f))

### Tpl

- Render rust at main - ([36635a0](https://github.com/noirbizarre/choisir/commit/36635a0db749136a2e4b8f635f1e435d85d1b84c))

## ❤️ New Contributors

* @noirbizarre made their first contribution
