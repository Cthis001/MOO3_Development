# Reverse-engineering helper scripts

Small Python scripts used to survey `moo3.exe` from the player's own install.
They read the exe and print facts (sections, imports, strings, constants,
call sites). They never copy game content into this repository.

**Rule:** all output (string dumps, disassembly, Ghidra projects, decompiled
code) goes in a workspace **outside** the repo, e.g. `C:\Users\<you>\MOO3_RE\out`.
Only original notes written from that output belong in `docs/`.

Needs `pip install --user pefile capstone`.

| Script | Usage | What it does |
|---|---|---|
| `survey.py` | `python survey.py moo3.exe` | PE header, sections with entropy, imports per DLL. |
| `strs.py` | `python strs.py moo3.exe out/strings.txt` | ASCII strings with file offsets. |
| `consts.py` | `python consts.py moo3.exe` | Finds the Wichmann-Hill RNG constants (as int and float). Edit the list to hunt other magic numbers. |
| `disasm.py` | `python disasm.py moo3.exe 6f6610 100` | Disassembles `<hex len>` bytes at a virtual address. |
| `xref_imports.py` | `python xref_imports.py moo3.exe wsock32.dll` | Lists functions that call a DLL's imports, with the strings they reference. Quick way to find subsystems (network, file IO) before Ghidra. |
