// Args: outfile start end ; prints the disassembly from start (inclusive) to end (exclusive)
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import java.io.*;
public class Disasm extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new FileWriter(a[0]));
        Instruction ins = getInstructionAt(toAddr(a[1]));
        if (ins == null) ins = getInstructionAfter(toAddr(a[1]));
        while (ins != null && ins.getAddress().compareTo(toAddr(a[2])) < 0) {
            pw.println(ins.getAddress() + "\t" + ins);
            ins = ins.getNext();
        }
        pw.close();
    }
}
