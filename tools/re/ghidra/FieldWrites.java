// List every instruction that writes to [reg + offset] for the given
// offsets, with its function. Finds who sets an object field.
// Args: outfile offset1 offset2 ... (hex).
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.scalar.Scalar;
import java.io.*;
import java.util.*;

public class FieldWrites extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(a[0]), "UTF-8"));
        Set<Long> want = new HashSet<>();
        for (int i = 1; i < a.length; i++) want.add(Long.parseLong(a[i], 16));
        InstructionIterator it = currentProgram.getListing().getInstructions(true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            if (!ins.getMnemonicString().equals("MOV") || ins.getNumOperands() < 2) continue;
            String op = ins.getDefaultOperandRepresentation(0);
            if (!op.startsWith("dword ptr [")) continue;
            for (Object o : ins.getOpObjects(0)) {
                if (o instanceof Scalar && want.contains(((Scalar) o).getUnsignedValue())) {
                    Function f = getFunctionContaining(ins.getAddress());
                    pw.println(ins.getAddress() + "\t" + ins + "\t" + (f == null ? "-" : f.getName() + "@" + f.getEntryPoint()));
                }
            }
        }
        pw.close();
    }
}
