// Reads class\tKIND\taddr\tidx lines; labels vtables, creates functions for virtual methods and names them Class::vN
// (only if the function still has a default FUN_ name; a method shared by several classes keeps the first name).
import ghidra.app.script.GhidraScript;
import ghidra.app.cmd.disassemble.DisassembleCommand;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.address.*;
import java.io.*;
import java.nio.file.*;

public class LabelVtables extends GhidraScript {
    public void run() throws Exception {
        int made = 0, named = 0;
        for (String line : Files.readAllLines(Paths.get(getScriptArgs()[0]))) {
            String[] p = line.split("\t");
            Address a = toAddr(p[2]);
            if (p[1].equals("VT")) { createLabel(a, "vtbl_" + p[0], true, SourceType.USER_DEFINED); continue; }
            Function f = getFunctionAt(a);
            if (f == null) {
                if (getInstructionAt(a) == null) new DisassembleCommand(a, null, true).applyTo(currentProgram, monitor);
                f = createFunction(a, null);
                if (f != null) made++;
            }
            if (f != null && f.getName().startsWith("FUN_")) {
                try { f.setName(p[0] + "_v" + p[3], SourceType.USER_DEFINED); named++; } catch (Exception e) {}
            }
        }
        println("created " + made + " functions, named " + named);
    }
}
