# Changelog

Формат: [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/), версионирование —
[SemVer](https://semver.org/lang/ru/).

## [Unreleased]

### Added

- Cargo-workspace (Rust 1.85+, edition 2024): крейты `ir`, `frontend`, `backend`, `cli`;
  `rust-toolchain.toml`; `Cargo.lock` зафиксирован.
- CLI-заглушка на `clap`: `parse`, `emit`, `fmt`, `check`, `translate`, `verify`.
- Модель IR (`enum Node` + serde), канонический JSON, проверка версии контракта.
- Контракт IR 1.0 (draft): `docs/ir.md`, черновая JSON Schema `schema/ir-1.schema.json`.
- Планы разработки компонентов:
  - [Lexer/Parser/AST](docs/plans/01-lexer-parser-ast.md);
  - [Преобразование AST → Typst, кодогенерация и форматирование](docs/plans/02-ast-transform-codegen.md).
- ADR-0001…0004: две стадии, IR как JSON, Rust, границы крейтов и владение.
- CI: `fmt` + `clippy -D warnings` + `test` (Ubuntu/Windows), MSRV 1.80, заготовка
  Typst compile-gate.
- Описание правил корпуса документов.

### Changed

- Стек реализации переведён с Python на Rust; планы, структура репозитория и
  контракт IR (байтовые смещения, snake_case в `span`) обновлены соответственно.
