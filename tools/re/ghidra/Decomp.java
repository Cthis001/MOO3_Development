// Decompile functions to a C file. Args: outfile addr1 addr2 ... (hex)
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import java.io.*;

public class Decomp extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(a[0]), "UTF-8"));
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        java.util.List<Function> fs = new java.util.ArrayList<>();
        for (int i = 1; i < a.length; i++) {
            if (a[i].startsWith("name:")) {
                for (Function g : currentProgram.getListing().getFunctions(true))
                    if (g.getName().startsWith(a[i].substring(5))) fs.add(g);
            } else {
                Function g = getFunctionContaining(toAddr(a[i]));
                // Code reached only through tables may have no function yet:
                // make one for this run (kept only when run with -Write).
                if (g == null) { disassemble(toAddr(a[i])); g = createFunction(toAddr(a[i]), null); }
                if (g != null) fs.add(g); else pw.println("// no function at " + a[i]);
            }
        }
        for (Function f : fs) {
            DecompileResults r = di.decompileFunction(f, 120, monitor);
            pw.println("// ===== " + f.getName() + " @ " + f.getEntryPoint());
            pw.println(r.decompileCompleted() ? r.getDecompiledFunction().getC() : "// failed: " + r.getErrorMessage());
        }
        pw.close();
    }
}
