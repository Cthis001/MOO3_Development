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
| `coverage.py` | `python tools/re/coverage.py --functions out/functions_<date>.tsv --vtables out/vtables.json --mob <Spreadsheets.mob> --tsv out/function_coverage.tsv --md docs/parity/function-coverage.md` (run from the repo root) | Coverage map of the game-rule functions against the port: finds rule code by the sheets it reads, its class and the write-ups that cite it, then checks which Rust files cite each address. Writes the Markdown map and a full TSV (keep that in the workspace). |
| `recover_functions.py` | `python tools/re/recover_functions.py moo3.exe out/functions_<date>.tsv out/functions_full.tsv out/vtables.json out/vtables_full.json` | Adds the functions the Ghidra index leaves out, from the exe's own list of functions (the exception table at `0x8d0000`), and the class methods `vtables.json` stops short of. Give both outputs to `coverage.py`. |
| `structure_chart.py` | `python tools/re/structure_chart.py --functions out/functions_full.tsv --coverage out/function_coverage.tsv --out out/structure_chart` (from the repo root, after `coverage.py`) | Data and page of the structure chart: flowchart, areas, every function with its callers, callees, notes and port code, and the open plan rows. The flowchart's steps are in `structure_chart/flow.json`. Serve the folder over HTTP to open it. |
| `cut_sheet.py` | `python tools/re/cut_sheet.py out/function_coverage.tsv docs/parity/function-cut-sheet.md` | Groups the coverage map's gaps into the plan's due-out rows 8.1 to 8.12 (QA or Direct) as a checklist to verify, with the port files most likely to hold each. |
| `link_functions.py` | `python tools/re/link_functions.py --tsv out/function_coverage.tsv --asm all.asm --exe moo3.exe --out out/function_links.tsv` | For each function `coverage.py` could not class: the classed code it is reached from (calls, function pointers, tables), or its neighbours when nothing reaches it, and which game state it touches. `all.asm` is the whole listing, one `address<TAB>instruction` a line. |
| `colreport.py` | `python colreport.py Spreadsheets.mob out/col_strings.tsv out/tag_usage.tsv` | Per-sheet summary (markdown) of which tables code names. |
| `decomp_tags.py` | `python decomp_tags.py out/decomp_x.c > out/x_annot.c` | Shows 4-character ASCII immediates in decompiler output as text, so 8-character tag lookups are readable. |
| `ptrscan.py` | `python ptrscan.py moo3.exe 91f654` | Finds every place a 32-bit pointer value appears in the image. |
| `lan_capture.py` | `python lan_capture.py capture.pcap [slot,turn]` | Reads a tcpdump capture of the original's LAN game (port 25711): discovery packets, each stream's events, and every command buffer decrypted and parsed into orders. Keep the capture in the workspace. |
| `moo3-wine-setup.sh` | `bash moo3-wine-setup.sh [folder-with-installer]` | On a Linux PC: installs the GOG original under Wine (its own 32-bit prefix `~/.wine-moo3`), writes the registry key the game reads, a launcher `~/moo3.sh`, and opens port 25711 for LAN play. Safe to run again. |
| `qa_copy.sh` | `qa_copy.sh start orig`, `click orig x,y`, `shot orig out.png`, ... | On the Linux QA PC: runs extra copies of the original and the port on invisible screens, beside the first copy. See [`qa-copies.md`](qa-copies.md). |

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
| `Words.java` | Prints the 4-byte words between two addresses, with the C string each points to. Dumps pointer tables (picture names, string tables). Args: outfile, start, end. |
| `Switches.java` | Lists every switch (computed jump) with its number of targets. Args: outfile, minimum targets. Found the order dispatchers. |
| `ApplySigs.java` | Reads a TSV of `address<TAB>C prototype` and applies each signature (handles `__thiscall`), so decompiler output shows real types. Run with `-Write`. |

## The Linux PC for LAN tests (2.12, 4.11)

Used for the original's LAN capture (2.12) and the port's two-PC test (4.11).
A second one, bot3, was set up the same way on 2026-12-28: see its
[handoff](../../docs/handoffs/bot3-setup/handoff.md).

* **The original under Wine:** `moo3-wine-setup.sh` above. The installer
  needs the matching `setup_*-1.bin` beside the `.exe`, and Linux paths are
  case sensitive. For a centred window with all its graphics, copy
  cnc-ddraw by hand into the game folder (`ddraw.dll`, `ddraw.ini` with
  `windowed=true`, `Shaders`) and set `DllOverrides` `ddraw=native,builtin`;
  winetricks has no cnc-ddraw verb.
* **The port under Wine:** a separate 64-bit prefix `~/.wine-moo3-port64`
  that reads the game data from `~/.wine-moo3`; run scripts and logs in
  `~/moo3-port-test/`. Clicks were driven with `xdotool`.
* **Commands used in 4.11:** Windows hosts with
  `moo3-client.exe --host 25711 --players 2 --galaxy A --seed 1 --name Windows --no-movies`;
  Linux joins with `--join <windows-ip>:25711 --name Linux`, or from the
  menu. A 17-turn game this way ended with byte-identical saves and every
  state hash matching.
* **Moving files:** the Windows PC's `moo3_development` share mounts on
  Linux read-only (log in as the Windows profile, domain `NOBODY`); saves
  went through its `Saves` folder.
* **Captures:** `sudo tcpdump -i any -w ~/moo3-lan.pcap port 25711`; the
  2.12 results are in `~/moo3-lan-results/`.
* **Not tried yet:** 3 or more players, the port against the original, a
  capture of the port's own traffic, movies under Wine (they need no other
  program since 9.54).
