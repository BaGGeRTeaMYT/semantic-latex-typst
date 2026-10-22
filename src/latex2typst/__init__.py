"""latex2typst — семантический транслятор LaTeX в Typst.

Стадии:
    latex2typst.frontend  — LaTeX → IR (лексер, парсер, семантика)
    latex2typst.backend   — IR → Typst (проходы, кодогенерация, форматирование)

Контракт стадий: docs/ir.md.
"""

__version__ = "0.0.0"
