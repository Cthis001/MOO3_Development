// Decompile functions and everything they call directly, breadth first.
// Args: outfile maxdepth maxcount [-xADDR ...] addr1 addr2 ...
// -xADDR leaves a function out (and what only it calls): the byte swap,
// allocator and other helpers every reader calls.
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import ghidra.program.model.symbol.*;
import java.io.*;
import java.util.*;

public class DecompTree extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(a[0]), "UTF-8"));
        int maxDepth = Integer.parseInt(a[1]);
        int maxCount = Integer.parseInt(a[2]);
        Set<Address> skip = new HashSet<>();
        Deque<Object[]> queue = new ArrayDeque<>();
        Set<Address> seen = new HashSet<>();
        for (int i = 3; i < a.length; i++) {
            if (a[i].startsWith("-x")) {
                skip.add(toAddr(a[i].substring(2)));
                continue;
            }
            Function g = getFunctionContaining(toAddr(a[i]));
            if (g == null) { disassemble(toAddr(a[i])); g = createFunction(toAddr(a[i]), null); }
            if (g != null && seen.add(g.getEntryPoint())) queue.add(new Object[] { g, 0 });
        }
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        int count = 0;
        while (!queue.isEmpty() && count < maxCount) {
            Object[] item = queue.poll();
            Function f = (Function) item[0];
            int depth = (Integer) item[1];
            count++;
            DecompileResults r = di.decompileFunction(f, 120, monitor);
            pw.println("// ===== " + f.getName() + " @ " + f.getEntryPoint() + " depth " + depth
                + " size " + f.getBody().getNumAddresses());
            pw.println(r.decompileCompleted() ? r.getDecompiledFunction().getC() : "// failed: " + r.getErrorMessage());
            if (depth >= maxDepth) continue;
            for (Function c : f.getCalledFunctions(monitor)) {
                Address e = c.getEntryPoint();
                if (skip.contains(e) || c.isThunk() || c.isExternal()) continue;
                if (seen.add(e)) queue.add(new Object[] { c, depth + 1 });
            }
        }
        pw.println("// " + count + " functions; " + queue.size() + " left in the queue");
        pw.close();
    }
}
