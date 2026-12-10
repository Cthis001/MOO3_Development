// Lists every computed jump (switch) with its number of distinct targets.
// Args: outfile [min_targets]. Handy for finding big dispatchers such as
// order (command type) handlers.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.io.*;
import java.util.*;

public class Switches extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        int min = a.length > 1 ? Integer.parseInt(a[1]) : 8;
        PrintWriter pw = new PrintWriter(new FileWriter(a[0]));
        InstructionIterator it = currentProgram.getListing().getInstructions(true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            if (!ins.getFlowType().isComputed() || !ins.getFlowType().isJump()) continue;
            Set<String> targets = new HashSet<>();
            for (Reference r : ins.getReferencesFrom())
                if (r.getReferenceType().isFlow()) targets.add(r.getToAddress().toString());
            if (targets.size() < min) continue;
            Function f = getFunctionContaining(ins.getAddress());
            pw.println(ins.getAddress() + "\t" + targets.size() + "\t" + (f == null ? "-" : f.getName() + "@" + f.getEntryPoint()));
        }
        pw.close();
    }
}
