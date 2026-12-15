"""Where a data version's game tables are found, the same way the Rust crates look for them.

``tables`` may be a folder, a data version (``"17.456.261210"``, read from ``~/.crsim/tables/<version>/``) or
None: then the ``CRSIM_TABLES`` folder if that is set, else :data:`DEFAULT_DATA_VERSION`'s folder.
crsim ships no game data; ``crsim-fetch tables <version>`` builds a version's folder.
"""

from __future__ import annotations

import os
import re
from pathlib import Path

DEFAULT_DATA_VERSION = "17.456.261210"
TABLES_ENV = "CRSIM_TABLES"

_VERSION = re.compile(r"^\d+\.\d+\.\d+$")


def tables_home() -> Path:
    return Path.home() / ".crsim" / "tables"


def tables_dir(tables: str | os.PathLike[str] | None = None) -> Path:
    """The game tables folder ``tables`` names (see the module doc).

    :raises FileNotFoundError: no such folder, naming the command that makes it
    """
    if tables is None:
        tables = os.environ.get(TABLES_ENV) or DEFAULT_DATA_VERSION
    text = os.fspath(tables)
    version = text if _VERSION.match(text) else None
    folder = tables_home() / text if version else Path(text).expanduser()
    if folder.is_dir():
        return folder.resolve()
    fetch = f"crsim-fetch tables {version}" if version else "crsim-fetch tables <data version>"
    raise FileNotFoundError(
        f"no game tables folder at {folder}: run `{fetch}`, or point {TABLES_ENV} (or tables=) at a tables folder"
    )
