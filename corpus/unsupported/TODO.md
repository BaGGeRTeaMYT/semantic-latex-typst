# Frontend: TODO по неподдерживаемому синтаксису

Сценарии разбиты по семействам. Файлы рядом — входные примеры; чекбокс закрывается,
когда поддержка появилась **и** добавлен основной интеграционный тест с ожидаемым IR.
Само наличие примера в этом каталоге не является тестом успешного разбора.

## LaTeX

| Статус | Сценарий / пример | Сейчас | Готовность означает |
| --- | --- | --- | --- |
| [ ] | Структурные окружения: `itemize`, `enumerate`, `description`, вложенные списки — [`latex-lists.tex`](latex-lists.tex) | `\begin` / `\item` становятся `Unsupported`; `ListBlock` не строится. | Верные `ListBlock`, ordered/start, вложенные items и `description.term`. |
| [ ] | Math mode: `$...$`, `\(...\)`, `\[...\]`, `equation`, `align`, скрипты, дроби и матрицы — [`latex-math.tex`](latex-math.tex) | Формулы в основном остаются текстом; math-узлы не создаются. | `Math` / `DisplayMath` с узлами Math IR и нумерацией/метками где применимо. |
| [ ] | Таблицы: `tabular`, выравнивание столбцов, `\hline`, `\multicolumn`, `\multirow` — [`latex-tables.tex`](latex-tables.tex) | Содержимое не становится `Table`; команды могут деградировать в `Unsupported`. | `Table` с colspec, rows, colspan/rowspan и правилами. |
| [ ] | Плавающие рисунки/таблицы: `figure`, `table`, `\includegraphics`, caption, placement — [`latex-figures.tex`](latex-figures.tex) | Окружения и команды не отображаются в `Figure`. | `Figure` с kind, caption, label, placement и содержимым. |
| [ ] | Метки, ссылки и цитирование: `\label`, `\ref`, `\eqref`, `\cite` — [`latex-references-citations.tex`](latex-references-citations.tex) | Команды не связываются в сквозные ссылки; аргументы могут сохраниться не полностью. | IR-узлы ссылок/цитат, связывание label-target и диагностика дубликатов. |
| [ ] | Ссылки и сноски: `\href`, `\url`, `\footnote` — [`latex-links-footnotes.tex`](latex-links-footnotes.tex) | Не формируются `Link` / `Footnote`; у многоаргументных команд возможна частичная деградация. | Полное сохранение target, текста ссылки и содержимого сноски в IR. |
| [ ] | Код, цитаты, теоремы: `verbatim`, `quote`, `theorem`, `proof` — [`latex-code-theorems.tex`](latex-code-theorems.tex) | Нет корректных block-узлов; в raw-окружениях содержимое может ошибочно интерпретироваться как LaTeX. | `CodeBlock`, `QuoteBlock`, `Theorem` с телом, языком/именем и нумерацией. |
| [ ] | Макросы и включения: `\newcommand`, `\renewcommand`, `\input`, `\include` — [`latex-macros-includes.tex`](latex-macros-includes.tex) | Не раскрываются; команды становятся `Unsupported` или остаются текстом. | Безопасное ограниченное раскрытие, защита от циклов, учёт источников и raw fallback. |
| [ ] | Преамбула и метаданные: `\documentclass`, `\usepackage`, `\title`, `\author`, `\maketitle`, abstract — [`latex-metadata-layout.tex`](latex-metadata-layout.tex) | Преамбула отбрасывается, метаданные не переносятся в IR. | Заполненные Meta/DocumentMeta, список пакетов и узел TitleBlock. |
| [ ] | Стиль и разметка страницы: `geometry`, поля, шрифты, `\newpage`, интервалы — [`latex-metadata-layout.tex`](latex-metadata-layout.tex) | StyleSheet и PageBreak не формируются. | Перенос базовых настроек в style layer; неподдержанные параметры явно диагностируются. |

## Typst

| Статус | Сценарий / пример | Сейчас | Готовность означает |
| --- | --- | --- | --- |
| [ ] | Списки, вложенность и цитаты — [`typst-lists-quotes.typ`](typst-lists-quotes.typ) | `-` / `+` остаются текстом; `ListBlock` / `QuoteBlock` нет. | Списки с типом, вложенными блоками и корректным разделением параграфов. |
| [ ] | Math mode: inline/display math, scripts, fractions — [`typst-math.typ`](typst-math.typ) | `$...$` сохраняется как обычный текст, math-узлы не строятся. | Общие узлы Math IR, совместимые с LaTeX-математикой. |
| [ ] | Код и raw-вставки: fenced code, `raw`, language — [`typst-code-raw.typ`](typst-code-raw.typ) | Fenced-блоки остаются текстом; `#raw(...)` с аргументами в скобках не распознаётся. | Содержимое кода сохраняется дословно и получает lang/block metadata. |
| [ ] | Ссылки, labels и footnotes — [`typst-references-links.typ`](typst-references-links.typ) | `@label`, `#link`, `#footnote` не дают IR-ссылок/сносок. | Сопоставление с общими `Ref`, `Label`, `Link`, `Footnote`. |
| [ ] | Таблицы и figures — [`typst-tables-figures.typ`](typst-tables-figures.typ) | `#table` / `#figure` не отображаются в `Table` / `Figure`. | Перенос ячеек, подписей, labels и содержимого в общие узлы. |
| [ ] | Set/show rules, page setup, fonts — [`typst-style-rules.typ`](typst-style-rules.typ) | `#set` / `#show` не отображаются в StyleSheet. | Перенос поддерживаемых настроек стиля; предупреждения для неэквивалентных правил. |

## Общие критерии

- [ ] Не терять исходное содержимое: семантический IR либо `Unsupported`/raw fallback.
- [ ] Не создавать ложные семантические узлы из похожего на markup обычного текста.
- [ ] Для каждой строки таблиц выше добавить supported fixture + ожидаемый IR и диагностики.
- [ ] После парсинга эквивалентные LaTeX и Typst входы должны иметь одинаковое семантическое дерево.
