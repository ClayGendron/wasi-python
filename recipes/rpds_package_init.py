"""rpds as a package: its compiled module, rpds.rpds, is built into the interpreter.

rpds-py's wheels hold this file, written by their build tool, not by the source release; the zip
carries it so that `import rpds` gives the four persistent types and `rpds.rpds` exists, as a
wheel's install does.
"""

from rpds import rpds as _compiled
from rpds.rpds import *  # noqa: F403

__doc__ = _compiled.__doc__
if hasattr(_compiled, "__all__"):
    __all__ = _compiled.__all__
del _compiled
