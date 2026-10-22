"""CLI-заглушка. Реализация команд — этапы M0–M1 планов компонентов.

Целевой интерфейс:
    latex2typst parse     paper.tex -o paper.ir.json
    latex2typst emit      paper.ir.json -o paper.typ
    latex2typst fmt       paper.typ --check
    latex2typst check     paper.tex
    latex2typst translate paper.tex -o paper.typ
    latex2typst verify    paper.typ
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence

from latex2typst import __version__

def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="latex2typst",
        description="Семантический транслятор LaTeX в Typst (через промежуточное представление).",
    )
    parser.add_argument("--version", action="version", version=f"latex2typst {__version__}")
    sub = parser.add_subparsers(dest="command", metavar="COMMAND")

    parse = sub.add_parser("parse", help="LaTeX -> IR (JSON)")
    parse.add_argument("source")
    parse.add_argument("-o", "--output")

    emit = sub.add_parser("emit", help="IR (JSON) -> Typst")
    emit.add_argument("source")
    emit.add_argument("-o", "--output")

    fmt = sub.add_parser("fmt", help="Форматирование сгенерированного Typst")
    fmt.add_argument("source")
    fmt.add_argument("--check", action="store_true")

    check = sub.add_parser("check", help="Сквозная проверка без записи результата")
    check.add_argument("source")

    translate = sub.add_parser("translate", help="LaTeX -> Typst за один вызов")
    translate.add_argument("source")
    translate.add_argument("-o", "--output")

    verify = sub.add_parser("verify", help="Компиляция Typst во временном каталоге")
    verify.add_argument("source")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if not args.command:
        parser.print_help()
        return 0
    print(
        f"latex2typst: команда {args.command!r} ещё не реализована "
        f"(см. docs/plans/).",
        file=sys.stderr,
    )
    return 3


if __name__ == "__main__":
    raise SystemExit(main())
