// Args: outfile start end ; prints each 4-byte word from start (inclusive) to end (exclusive),
// and the C string it points at when it points into the program. Reads pointer tables in data.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.mem.Memory;
import java.io.*;
public class Words extends GhidraScript {
    public void run() throws Exception {
        String[] a = getScriptArgs();
        PrintWriter pw = new PrintWriter(new FileWriter(a[0]));
        Memory m = currentProgram.getMemory();
        Address end = toAddr(a[2]);
        for (Address at = toAddr(a[1]); at.compareTo(end) < 0; at = at.add(4)) {
            int w = m.getInt(at);
            String text = "";
            Address p = toAddr(Integer.toUnsignedLong(w));
            if (m.contains(p)) {
                StringBuilder sb = new StringBuilder();
                for (int i = 0; i < 64; i++) {
                    byte b = m.getByte(p.add(i));
                    if (b == 0) break;
                    if (b < 32 || b > 126) { sb.setLength(0); break; }
                    sb.append((char) b);
                }
                text = sb.toString();
            }
            pw.println(at + "\t" + String.format("%08x", w) + "\t" + text);
        }
        pw.close();
    }
}
