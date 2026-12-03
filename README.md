# Семантический транслятор LaTeX → Typst

Двухстадийный транслятор: исходник LaTeX разбирается в типизированное промежуточное
представление (IR), а затем из IR генерируется идиоматичный Typst-код.

```
 .tex ──▶ [Компонент 1]  Lexer → Parser → RawTree → Semantic mapping ──▶ IR (.json)
                                                                         │
                                                                         ▼
 .typ ◀── [Компонент 2]  Emitter ← Pretty-printer ← Passes ← Lowering ◀── IR
```

Ключевая идея: между стадиями лежит **стабильный, версионируемый, машиночитаемый IR**.
Стадии разрабатываются параллельно и стыкуются по контракту, а не по коду.

## Статус

Реализован базовый текстовый frontend: LaTeX и Typst разбираются в общий IR с
параграфами, заголовками и inline-форматированием. Неизвестные команды сохраняются как
`Unsupported` с предупреждениями. Списки, математический разбор и генерация Typst пока
не реализованы.

## Документы

| Документ | Назначение |
| --- | --- |
| [docs/ir.md](docs/ir.md) | Контракт IR: конверт, узлы, диагностики, версионирование |
| [schema/ir-1.schema.json](schema/ir-1.schema.json) | JSON Schema IR v1 (draft; финализируется на M3) |
| [docs/plans/01-lexer-parser-ast.md](docs/plans/01-lexer-parser-ast.md) | План компонента 1: лексер, парсер, AST/IR |
| [docs/plans/02-ast-transform-codegen.md](docs/plans/02-ast-transform-codegen.md) | План компонента 2: преобразования, кодогенерация Typst, форматирование |
| [docs/adr/](docs/adr) | Записи об архитектурных решениях (решения и их цена) |

## Дорожная карта

| Этап | Компонент 1 | Компонент 2 | Стыковка |
| --- | --- | --- | --- |
| Неделя 1 | M0–M1: каркас, лексер | M0: каркас, загрузчик/валидатор IR | заморозка IR v0 (совместно) |
| Недели 2–3 | M2–M3: RawTree, модель IR | M1–M2: текст, инлайн, списки | первый сквозной тест «hello world» |
| Недели 4–5 | M4–M5: текстовая семантика, математика | M3–M4: математика, таблицы, рисунки | golden-корпус `.tex → .typ` |
| Недели 6–7 | M6–M7: таблицы, ссылки, окружения, hardening | M5–M7: шаблон/преамбула, форматтер, compile-gate | сквозные тесты + `typst compile` |
| Неделя 8 | M8: IR v1, передача | M8–M9: интеграция, приёмка | приёмка по чек-листу |

Оценки: ~31 человеко-день на компонент. Это ~6 недель на компонент одним разработчиком;
при двух разработчиках параллельно — около 8 календарных недель на проект целиком.

## Технологический стек

- **Rust 1.85+**, edition 2024, `#![forbid(unsafe_code)]`, MSRV проверяется в CI (ADR-0003).
- Cargo-workspace из четырёх крейтов: `ir`, `frontend`, `backend`, `cli` (ADR-0004).
- Зависимости (осознанно минимальные): `serde` + `serde_json`, `thiserror`, `clap`,
  `unicode-width`, `toml`. Dev: `insta`, `proptest`, `criterion`, `jsonschema`, `similar`,
  `tempfile`; фаззинг — `cargo-fuzz`.
- Тесты: `cargo nextest`, покрытие `cargo llvm-cov`; строгие гейты
  `cargo clippy --all-targets -- -D warnings` и `cargo fmt --check`.
- `typst` CLI — необязателен локально, но обязателен в CI: сгенерированный `.typ`
  должен компилироваться.
- CI: GitHub Actions, матрица Ubuntu + Windows, stable + MSRV.
- Релиз: один статический бинарник `latex2typst` (`cargo install --path crates/cli`).

## Структура репозитория

```
crates/
  ir/          модель IR: enum Node + serde, канонический JSON, версия
  frontend/    Компонент 1: source, lexer, syntax/, math/, semantics/
  backend/     Компонент 2: loader, passes/, typst/, emit/, format/, template/, verify
  cli/         бинарник latex2typst (clap): parse, emit, fmt, check, translate, verify
docs/          контракт IR, планы, ADR, (позже) coverage.md, fidelity.md, config.md
schema/        JSON Schema промежуточного представления
corpus/        общий корпус документов для обеих стадий (без проприетарных текстов)
```

## CLI (целевой интерфейс)

```powershell
latex2typst parse   paper.tex -o paper.ir.json      # Компонент 1
latex2typst parse-typst paper.typ -o paper.ir.json  # Typst -> IR
latex2typst emit    paper.ir.json -o paper.typ      # Компонент 2
latex2typst fmt     paper.typ --check               # форматирование / проверка
latex2typst check   paper.tex                       # сквозная проверка
latex2typst translate paper.tex -o paper.typ        # parse + emit + fmt
latex2typst verify  paper.typ                       # typst compile во временном каталоге
```

## API парсера

Крейт `latex2typst-frontend` предоставляет строковые и файловые функции:

```rust
use latex2typst_frontend::{parse_document_str, parse_typst_document_str, ParseOptions};

let options = ParseOptions::new();
let latex_ir = parse_document_str(r"\section{Введение} Текст \textbf{важно}.", "paper.tex", &options);
let typst_ir = parse_typst_document_str("= Введение\n\nТекст *важно*.", "paper.typ", &options);
let json = latex_ir.to_canonical_json()?;
```

`parse_str` / `parse_typst_str` возвращают дерево и диагностики, а `parse_file` /
`parse_typst_file` читают файлы и возвращают полный конверт IR. В MVP поддержаны
LaTeX `\section`…`\subparagraph` (включая `*` и optional title), `\textbf`, `\textit`,
`\emph`, `\texttt`, `\textsc`, `\underline`, `\sout`,
Typst-заголовки `=`…`======`, `*strong*`, `_emphasis_`, `` `code` ``, а также
`#strong[...]` и `#emph[...]`. LaTeX-экранированные символы и `\\` также распознаются;
`\emph` разрешается с учётом вложенного паритета.

## Соглашения

- IR: `{"ir": "1.0", ...}`; ломающие изменения — только с повышением мажорной версии.
- Смещения в `span` — **байты UTF-8**, `line`/`col` — 1-based. Это позволяет фронтенду
  хранить токены как срезы входа без копирования.
- Диагностики: коды `L2T-1xxx` (frontend), `L2T-2xxx` (backend), см. планы.
- Детерминизм: одинаковый вход и одинаковые опции → байт-идентичный выход.
  Никаких временных меток, абсолютных путей и случайного порядка.
- Потеря контента запрещена: всё неподдержанное попадает в IR как `Raw`/`Unsupported`,
  а в Typst — как `#raw(...)` с комментарием-предупреждением.

## Быстрый старт

```powershell
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# CLI
cargo run -p latex2typst-cli -- --help
cargo run -p latex2typst-cli -- parse paper.tex -o paper.ir.json
cargo run -p latex2typst-cli -- parse-typst paper.typ -o paper.ir.json
```

Для проверки вывода дополнительно нужен [Typst](https://typst.app):
`cargo test -- --ignored` при наличии `typst` в `PATH`.
