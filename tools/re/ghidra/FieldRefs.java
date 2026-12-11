// All instructions whose operand text contains "+ 0x<off>]" in [lo,hi).
// Args: outfile lo hi off (hex).
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import java.io.*;
public class FieldRefs extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(a[0]), "UTF-8"));
        long lo = Long.parseLong(a[1], 16), hi = Long.parseLong(a[2], 16);
        String pat = "+ 0x" + a[3] + "]";
        InstructionIterator it = currentProgram.getListing().getInstructions(toAddr(lo), true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            if (ins.getAddress().getOffset() >= hi) break;
            if (ins.toString().contains(pat)) {
                Function f = getFunctionContaining(ins.getAddress());
                pw.println(ins.getAddress() + "\t" + ins + "\t" + (f == null ? "-" : f.getName()));
            }
        }
        pw.close();
    }
}
