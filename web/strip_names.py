"""Drops the "name" section (function names, only used by debuggers) from a .wasm file.

The browser version keeps the `target_features` section wasm-bindgen needs, so the profile
strips only debug info and this removes the names afterwards (about a third of the file).
usage: python3 web/strip_names.py file.wasm
"""
import sys


def leb(data, i):
    """Reads an unsigned LEB128 number; returns (value, next index)."""
    value = shift = 0
    while True:
        b = data[i]
        i += 1
        value |= (b & 0x7F) << shift
        shift += 7
        if not b & 0x80:
            return value, i


def strip(data):
    if data[:4] != b"\0asm":
        raise SystemExit("not a .wasm file")
    out = bytearray(data[:8])
    i = 8
    while i < len(data):
        start = i
        kind = data[i]
        size, body = leb(data, i + 1)
        end = body + size
        drop = False
        if kind == 0:  # a custom section starts with its name
            n, at = leb(data, body)
            drop = data[at:at + n] == b"name"
        if not drop:
            out += data[start:end]
        i = end
    return bytes(out)


if __name__ == "__main__":
    path = sys.argv[1]
    with open(path, "rb") as f:
        data = f.read()
    small = strip(data)
    with open(path, "wb") as f:
        f.write(small)
    print(f"{path}: {len(data) / 1e6:.1f} MB → {len(small) / 1e6:.1f} MB")
