#!/bin/bash
# Launcher for the game object editor. Can be run from anywhere in the project.

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
TOOLS_DIR="$SCRIPT_DIR/tools"

# True if this Python has Tk 8.6 or newer. Apple's /usr/bin/python3 ships Tk 8.5, which
# opens a blank window on recent macOS, and Homebrew's python has no Tk unless python-tk is installed.
has_good_tk() {
    "$1" -c 'import tkinter, sys; sys.exit(0 if tkinter.TkVersion >= 8.6 else 1)' 2>/dev/null
}

# Pick the first Python 3 with a working Tk
PYTHON3=""
for path in \
    "/Library/Frameworks/Python.framework/Versions/Current/bin/python3" \
    "/usr/local/bin/python3" \
    "/opt/homebrew/bin/python3" \
    "$(command -v python3 2>/dev/null)" \
    "/usr/bin/python3"; do
    if [ -n "$path" ] && [ -x "$path" ] && has_good_tk "$path"; then
        PYTHON3="$path"
        break
    fi
done

if [ -z "$PYTHON3" ]; then
    echo "Error: no Python 3 with Tk 8.6 or newer found."
    echo "Install Python from https://www.python.org/downloads/ (it includes Tk),"
    echo "or with Homebrew: brew install python-tk"
    exit 1
fi

VENV_DIR="$TOOLS_DIR/venv"
VENV_PYTHON="$VENV_DIR/bin/python3"

# Rebuild the virtual environment if it is missing or was made from a Python with an old Tk
if [ ! -x "$VENV_PYTHON" ] || ! has_good_tk "$VENV_PYTHON"; then
    echo "Creating virtual environment with $PYTHON3..."
    rm -rf "$VENV_DIR"
    "$PYTHON3" -m venv "$VENV_DIR" || exit 1
fi

# Install dependencies if needed
if ! "$VENV_PYTHON" -c "import toml, PIL" 2>/dev/null; then
    echo "Installing dependencies..."
    "$VENV_PYTHON" -m pip install --upgrade pip --quiet
    "$VENV_PYTHON" -m pip install -r "$TOOLS_DIR/requirements.txt" || exit 1
fi

cd "$TOOLS_DIR" || exit 1
"$VENV_PYTHON" game_object_editor.py
