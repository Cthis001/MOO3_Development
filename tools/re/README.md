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
| `vtables.py` | `python vtables.py moo3.exe out/vtables.json` | Maps each class-name string to its CodeWarrior type info, vtable and virtual methods (523 classes). |
| `cmdsites.py` | `python cmdsites.py moo3.exe` | Finds where each order (`tAICommand*`) is built and which command type it gets. Needs `out/vtables.json` and `out/functions.tsv`. |
| `tagscan.py` | `python tagscan.py moo3.exe Spreadsheets.mob out/functions.tsv out/tag_usage.tsv` | Finds 8-character tags built from immediates in code and matches them to sheet rows and columns. |
| `colstrings.py` | `python colstrings.py Spreadsheets.mob out/functions.tsv out/col_strings.tsv` | Matches sheet, table and column names to the strings each function references. |
| `colreport.py` | `python colreport.py Spreadsheets.mob out/col_strings.tsv out/tag_usage.tsv` | Per-sheet summary (markdown) of which tables code names. |
| `decomp_tags.py` | `python decomp_tags.py out/decomp_x.c > out/x_annot.c` | Shows 4-character ASCII immediates in decompiler output as text, so 8-character tag lookups are readable. |
| `ptrscan.py` | `python ptrscan.py moo3.exe 91f654` | Finds every place a 32-bit pointer value appears in the image. |
| `lan_capture.py` | `python lan_capture.py capture.pcap [slot,turn]` | Reads a tcpdump capture of the original's LAN game (port 25711): discovery packets, each stream's events, and every command buffer decrypted and parsed into orders. Keep the capture in the workspace. |

## Ghidra (headless)

Setup used on cthis's PC (no admin rights needed): Ghidra 12.2 unzipped to
`C:\Tools\ghidra_12.2_PUBLIC` and Temurin **Java 25** to `C:\Tools\jdk-25...`
(Ghidra 12 refuses Java 21). In the Claude desktop app, AppData is
virtualised, which breaks Ghidra's OSGi cache; `run_script.ps1` points
Ghidra's settings at `C:\Tools\ghidra_home` to avoid that.

One-time import and analysis (about 7 minutes), into the workspace:

```powershell
$env:XDG_CONFIG_HOME='C:\Tools\ghidra_home\config'; $env:XDG_CACHE_HOME='C:\Tools\ghidra_home\cache'
$env:JAVA_HOME='C:\Tools\jdk-25.0.5.1+2'
& C:\Tools\ghidra_12.2_PUBLIC\support\analyzeHeadless.bat $env:USERPROFILE\MOO3_RE\ghidra moo3 -import "C:\GOG Games\Master of Orion 3\moo3.exe"
```

Then, from `tools/re/ghidra`:

| Script | What it does |
|---|---|
| `LabelVtables.java` | Reads a TSV made from `vtables.json` and creates/names every virtual method `Class_vN` (adds ~4,700 functions Ghidra misses because they are only reached through vtables). Run with `-Write`. |
| `FunctionIndex.java` | One line per function: address, name, size, caller count, referenced strings, callees. Grep it to find code by its strings. |
| `Decomp.java` | Decompiles functions by address or `name:<prefix>` into a C file (output stays in the workspace). |
| `Xrefs.java` | Lists every reference to given addresses, with the containing function. |
| `FieldRefs.java` | Lists every instruction in an address range whose operand text contains `+ 0x<off>]`: reads, writes and `LEA`s of a field. Args: outfile, low and high address, offset (hex). |
| `FieldWrites.java` | Lists every `MOV dword ptr [reg + off], ...` for given offsets with its function. Finds who sets an object field. Args: outfile, offsets in hex. |
| `CallSlot.java` | Lists every indirect call through given vtable offsets (`CALL [reg + off]`) with its function. Finds who calls a virtual method. Args: outfile, offsets in hex. |
| `Disasm.java` | Prints the disassembly between two addresses. Args: outfile, start, end. Settles what the decompiler gets wrong (argument order, unreachable blocks). |
| `Switches.java` | Lists every switch (computed jump) with its number of targets. Args: outfile, minimum targets. Found the order dispatchers. |
| `ApplySigs.java` | Reads a TSV of `address<TAB>C prototype` and applies each signature (handles `__thiscall`), so decompiler output shows real types. Run with `-Write`. |
