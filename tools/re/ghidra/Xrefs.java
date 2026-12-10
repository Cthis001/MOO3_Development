// Args: outfile addr... ; prints every reference to each address with type and containing function
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.io.*;
public class Xrefs extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new FileWriter(a[0]));
        for (int i = 1; i < a.length; i++)
            for (Reference r : currentProgram.getReferenceManager().getReferencesTo(toAddr(a[i]))) {
                Function f = getFunctionContaining(r.getFromAddress());
                pw.println(a[i] + "\t" + r.getFromAddress() + "\t" + r.getReferenceType() + "\t" + (f == null ? "-" : f.getName() + "@" + f.getEntryPoint()));
            }
        pw.close();
    }
}
