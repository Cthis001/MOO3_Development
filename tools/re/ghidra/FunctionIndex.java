// Writes one line per function: entry, size, callers, and strings it references.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.address.*;
import ghidra.program.model.data.StringDataInstance;
import java.io.*;
import java.util.*;

public class FunctionIndex extends GhidraScript {
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(out), "UTF-8"));
        Listing listing = currentProgram.getListing();
        ReferenceManager rm = currentProgram.getReferenceManager();
        for (Function f : listing.getFunctions(true)) {
            if (monitor.isCancelled()) break;
            LinkedHashSet<String> strs = new LinkedHashSet<>();
            LinkedHashSet<String> calls = new LinkedHashSet<>();
            for (Address a : f.getBody().getAddresses(true)) {
                for (Reference r : rm.getReferencesFrom(a)) {
                    Address to = r.getToAddress();
                    if (r.getReferenceType().isCall()) {
                        Function g = getFunctionAt(to);
                        if (g != null) calls.add(g.getName());
                        continue;
                    }
                    Data d = listing.getDataAt(to);
                    if (d != null && d.hasStringValue()) {
                        Object v = d.getValue();
                        if (v != null) strs.add(v.toString().replace("\n","\n").replace("\t","\t"));
                    }
                }
            }
            int nCallers = f.getCallingFunctions(monitor).size();
            pw.printf("%s\t%s\t%d\t%d\t%s\t%s%n", f.getEntryPoint(), f.getName(), f.getBody().getNumAddresses(), nCallers,
                String.join(" | ", strs), String.join(",", calls));
        }
        pw.close();
    }
}
