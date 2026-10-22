# Контракт IR (промежуточное представление)

Версия контракта: **1.0 (draft)** · Статус: согласуется на M0 · Владельцы: обе команды
(изменения — только через PR с ревью обеих сторон)

IR — единственная точка стыковки компонентов. Компонент 1 обязуется его производить,
компонент 2 — потреблять. Всё, что не описано здесь, считается деталью реализации.

## 1. Общие принципы

1. **Семантика, а не синтаксис.** В IR нет `\textbf`, `\begin{itemize}`, `$...$` — есть
   `Strong`, `ListBlock`, `Math`. Команды LaTeX, не имеющие семантики, попадают в `Raw`/`Unsupported`.
2. **Контент не теряется.** Для каждого неподдержанного фрагмента сохраняется исходный
   текст (`raw`) и причина (`reason`).
3. **Позиции есть у всего.** Узлы несут `span`, чтобы бэкенд мог указать место в `.tex`
   при ошибке генерации.
4. **Детерминизм.** Один вход + одни опции → байт-идентичный JSON. Ключи сортируются,
   порядок узлов — документный, никаких временных меток.
5. **Расширяемость.** Новый тип узла — минорная версия. Изменение смысла существующего
   поля или удаление — мажорная.
6. **Реализация — Rust.** В коде контракт представлен `enum Node` с serde-тегом `type`
   (`crates/ir`): новый вариант узла ломает `match` в бэкенде на этапе компиляции, а не
   в рантайме. Неизвестный `type` при чтении превращается в `Unsupported`, а не в ошибку
   десериализации.

## 2. Конверт документа

```json
{
  "ir": "1.0",
  "meta": {
    "generator": "latex2typst/0.1.0",
    "source": "paper.tex",
    "sources": ["paper.tex", "sections/intro.tex"],
    "document_class": "article",
    "packages": ["amsmath", "booktabs", "graphicx"],
    "options": { "numbered_sections": true, "language": "ru" }
  },
  "document": {
    "type": "Document",
    "meta": {
      "title": [{ "type": "Text", "value": "О семантическом переводе" }],
      "authors": [{ "name": "И. И. Иванов", "affiliation": "НИУ ВШЭ", "email": null }],
      "date": "2026-10-22",
      "abstract": [{ "type": "Paragraph", "children": [] }],
      "keywords": ["LaTeX", "Typst"]
    },
    "children": []
  },
  "diagnostics": [],
  "stats": { "bytes": 15234, "nodes": 812, "ms": 41 }
}
```

| Поле | Тип | Обязательно | Смысл |
| --- | --- | --- | --- |
| `ir` | string `M.m` | да | Версия контракта |
| `meta.generator` | string | да | `latex2typst/<version>` |
| `meta.sources` | string[] | да | Все реально прочитанные файлы, в порядке включения |
| `meta.packages` | string[] | да | Пакеты из преамбулы (подсказки бэкенду) |
| `document.meta.date` | string \| null | нет | ISO-8601 или `null` (если даты нет/она недетерминирована) |
| `diagnostics` | Diagnostic[] | да | Может быть пустым |
| `stats` | object | нет | Диагностика производительности, на семантику не влияет |

## 3. Span и диагностика

```json
{ "file": "paper.tex", "start": 120, "end": 145, "line": 7, "col": 3, "end_line": 7, "end_col": 28 }
```

`start`/`end` — смещения в **байтах UTF-8** нормализованного текста (BOM снят, CRLF → LF),
`line`/`col` — 1-based, `col` в Unicode-символах. `end` — исключающая граница. Байтовые
смещения выбраны ради zero-copy: фронтенд держит токены как срезы исходника.

```json
{
  "severity": "error",
  "code": "L2T-1007",
  "message": "Не закрыто окружение 'figure'",
  "span": { "file": "paper.tex", "start": 902, "end": 948, "line": 41, "col": 1, "end_line": 41, "end_col": 47 },
  "hint": "Добавьте \\end{figure} или проверьте вложенность окружений"
}
```

`severity`: `error` (фрагмент не удалось интерпретировать), `warning` (интерпретирован
приблизительно), `info`. Коды: `L2T-1xxx` — frontend, `L2T-2xxx` — backend.

## 4. Блочные узлы

| `type` | Ключевые поля | Комментарий |
| --- | --- | --- |
| `Document` | `meta`, `children` | Корень |
| `Section` | `level` (1–6), `children` (инлайны заголовка), `label`, `numbered` | `\section`…`\subparagraph`; `*` → `numbered: false` |
| `TitleBlock` | `title`, `authors`, `date` | Результат `\maketitle`; инлайны/структуры |
| `Paragraph` | `children` (инлайны) | Абзац; пустых параграфов не бывает |
| `ListBlock` | `ordered`, `start`, `tight`, `items` (`blocks[][]`) | `itemize`/`enumerate`/`description` (у `description` у item есть `term`) |
| `QuoteBlock` | `children`, `kind`: `quote` \| `quotation` \| `verse` | |
| `Table` | `colspec`, `header`, `rows`, `caption`, `label`, `rules`, `layout` | `tabular`, `tabularx`, `longtable`, `booktabs` |
| `Figure` | `kind`: `figure` \| `table`, `placement`, `children`, `caption`, `label`, `numbered` | Плавающие объекты |
| `CodeBlock` | `lang`, `text` | `verbatim`, `lstlisting`, `minted`; текст — без интерпретации |
| `DisplayMath` | `children` (math), `numbered`, `tag`, `label` | `equation`, `align`, `\[...\]` |
| `Theorem` | `kind`, `name`, `numbered`, `children` | `theorem`, `lemma`, `definition`, `proof`, `example` и т. п. |
| `Bibliography` | `entries` (`BibEntry[]`) | `thebibliography` |
| `BibEntry` | `key`, `children`, `label` | `\bibitem` |
| `RawBlock` | `raw`, `reason`, `command` | Сохранённый LaTeX-фрагмент (например, TikZ) |
| `Unsupported` | `raw`, `reason`, `command`, `children?` | Разобранный, но не отображённый конструкт |
| `PageBreak` | — | `\newpage`, `\clearpage` |
| `ThematicBreak` | — | `\hrule`, `\rule{\linewidth}{...}` |

`Table.colspec`: массив выравниваний `left|center|right` по столбцам, ширина — в `layout`.
`rules`: `{ "top": bool, "header": bool, "bottom": bool }` (booktabs-семантика).
`TableCell`: `{ "type": "TableCell", "colspan": 1, "rowspan": 1, "align": "left", "children": [] }`.

## 5. Инлайновые узлы

| `type` | Поля | LaTeX-источник (пример) |
| --- | --- | --- |
| `Text` | `value` | обычный текст; пробелы нормализованы (серии → один) |
| `Space` | — | значимый пробел, если он не внутри `Text` |
| `LineBreak` | — | `\\`, `\newline`, `\linebreak` |
| `Emph` / `Strong` | `children` | `\emph{}` / `\textbf{}` |
| `Mono` | `children` | `\texttt{}` |
| `SmallCaps` | `children` | `\textsc{}` |
| `Underline` / `Strikeout` | `children` | `\underline{}` / `\sout{}` |
| `Sup` / `Sub` | `children` | `\textsuperscript{}` / `\textsubscript{}` |
| `Link` | `url`, `children` | `\href{}{}`; `\url{}` → `children = [Text(url)]` |
| `Footnote` | `children` (блоки) | `\footnote{}` |
| `Cite` | `keys`, `mode`: `paren`\|`text`\|`footnote`, `prefix`, `suffix` | `\cite`, `\citep`, `\citet` |
| `Ref` | `target`, `kind`: `ref`\|`eqref`\|`autoref`\|`pageref`, `supplement` | `\ref`, `\eqref` |
| `Label` | `name` | `\label{}` (внутри заголовка/формулы/рисунка — привязывается к родителю) |
| `Math` | `children` (math) | `$...$`, `\(...\)` |
| `RawInline` | `raw`, `command` | `\LaTeX`, `\ldots` (нет семантики — сохраняем как есть) |
| `Unsupported` | `raw`, `reason`, `command` | неизвестная команда с аргументами |

## 6. Математические узлы

```json
{ "type": "MathFrac", "num": [ ... ], "den": [ ... ] }
{ "type": "MathScript", "base": [ ... ], "sub": [ ... ] | null, "sup": [ ... ] | null }
{ "type": "MathDelimited", "open": "(", "close": ")", "children": [ ... ] }
{ "type": "MathIdent", "name": "x" }
{ "type": "MathNumber", "value": "3.14" }
{ "type": "MathSymbol", "value": "\\alpha", "unicode": "α" }
{ "type": "MathOp", "name": "sum", "limits": true }
```

| `type` | Поля |
| --- | --- |
| `MathRow` | `children` — последовательность в math-режиме |
| `MathFrac` | `num`, `den` |
| `MathSqrt` | `index` \| null, `children` |
| `MathScript` | `base`, `sub`, `sup` |
| `MathDelimited` | `open`, `close`, `children`, `middle` (для `\middle|`) |
| `MathText` | `value` — `\text{...}` внутри формулы |
| `MathFunc` | `name`, `args` (`children[][]`) — `\sin`, `\max`, `\operatorname` |
| `MathStyle` | `style`: `bb`\|`cal`\|`frak`\|`bf`\|`it`\|`rm`, `children` |
| `MathAlign` | `columns` (число колонок), `rows` (`MathRow[][]`, `&` — границы), `numbered` |
| `MathMatrix` | `delim`, `rows` (`MathRow[][]`), `alignment` |
| `MathSpace` | `width`: `thin`\|`med`\|`thick`\|`quad`\|`qquad` |

Инвариант: `MathFrac`/`MathScript` не вкладываются друг в друга напрямую без `MathRow`
между ними — это упрощает генератор.

## 7. Правила нормализации

- Пробельные серии внутри абзаца → один `Space` или пробел внутри `Text`.
- Пустая строка → граница `Paragraph`, в текст не попадает.
- `%`-комментарий вырезается лексером; перевод строки после него не создаёт пробел.
- `~` (неразрывный пробел) → `Text{value: "\u00A0"}`.
- Тире `--`/`---`, кавычки ``` `` ```/`''` — не преобразуются в типографику: это дело
  шаблона Typst (бэкенд), IR хранит исходные символы.
- Дефис и переносы не расставляются.

## 8. Версионирование и совместимость

- `1.0` — базовая линия после M8 компонента 1; до этого — `0.x` и свободные изменения.
- Бэкенд **обязан** принимать `1.x` и **обязан** падать с внятной ошибкой на `2.x`.
- Неизвестный тип узла: бэкенд генерирует `#raw("...")` + диагностику `L2T-2001`,
  но не падает (forward compatibility).
- Неизвестные поля игнорируются.
- Каждое изменение схемы — PR, обновляющий одновременно `docs/ir.md`,
  `schema/ir-1.schema.json`, `CHANGELOG` и golden-тесты.
- Схема проверяется в тестах крейтом `jsonschema` (dev-зависимость), а типы Rust —
  компилятором: расхождение модели и схемы ловится на M3.

## 9. Минимальный валидный документ

```json
{
  "ir": "1.0",
  "meta": { "generator": "latex2typst/0.1.0", "source": "a.tex", "sources": ["a.tex"], "packages": [] },
  "document": {
    "type": "Document",
    "meta": { "title": null, "authors": [], "date": null },
    "children": [
      { "type": "Paragraph", "children": [{ "type": "Text", "value": "Привет, мир!" }] }
    ]
  },
  "diagnostics": []
}
```
