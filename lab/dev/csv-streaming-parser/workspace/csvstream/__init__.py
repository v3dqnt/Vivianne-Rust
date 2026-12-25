"""A small CSV reader and writer that work on streams of text chunks."""
from .reader import parse_rows, parse_stream
from .writer import format_row, format_rows

__all__ = ["format_row", "format_rows", "parse_rows", "parse_stream"]
