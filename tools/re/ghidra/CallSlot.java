// List every indirect call through a given vtable offset, e.g. CALL [EAX + 0x14c].
// Args: outfile offset1 offset2 ... (hex). Prints address, offset and containing function.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.scalar.Scalar;
import java.io.*;
import java.util.*;

public class CallSlot extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(a[0]), "UTF-8"));
        Set<Long> want = new HashSet<>();
        for (int i = 1; i < a.length; i++) want.add(Long.parseLong(a[i], 16));
        InstructionIterator it = currentProgram.getListing().getInstructions(true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            if (!ins.getMnemonicString().equals("CALL")) continue;
            String op = ins.getDefaultOperandRepresentation(0);
            if (!op.startsWith("dword ptr [")) continue;
            Object[] objs = ins.getOpObjects(0);
            for (Object o : objs) {
                if (o instanceof Scalar && want.contains(((Scalar) o).getUnsignedValue())) {
                    Function f = getFunctionContaining(ins.getAddress());
                    pw.println(ins.getAddress() + "\t" + op + "\t" + (f == null ? "-" : f.getName() + "@" + f.getEntryPoint()));
                }
            }
        }
        pw.close();
    }
}
