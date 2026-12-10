// Args: sigfile. Each line: hexaddr<TAB>C prototype (e.g. "void __thiscall fx_add(longlong *this, longlong *o)";
// for __thiscall the first parameter is the object in ECX).
// Applies the prototype (name, calling convention, parameters) so the decompiler tracks `this` and
// out-parameters through small helpers. Run with -Write to keep the result in the project.
import ghidra.app.script.GhidraScript;
import ghidra.app.cmd.function.ApplyFunctionSignatureCmd;
import ghidra.app.util.cparser.C.CParserUtils;
import ghidra.program.model.data.FunctionDefinitionDataType;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.SourceType;
import java.nio.file.*;

public class ApplySigs extends GhidraScript {
    public void run() throws Exception {
        int ok = 0;
        for (String line : Files.readAllLines(Paths.get(getScriptArgs()[0]))) {
            line = line.trim();
            if (line.isEmpty() || line.startsWith("#")) continue;
            String[] p = line.split("\t", 2);
            Function f = getFunctionAt(toAddr(p[0]));
            if (f == null) { println("no function at " + p[0]); continue; }
            // The C parser has no __thiscall: drop it and the explicit `this` parameter, apply the
            // rest, then set the convention, which makes Ghidra add `this` (in ECX) itself.
            String proto = p[1];
            boolean thiscall = proto.contains("__thiscall ");
            if (thiscall) {
                proto = proto.replace("__thiscall ", "");
                int open = proto.indexOf('('), comma = proto.indexOf(',', open), close = proto.lastIndexOf(')');
                proto = proto.substring(0, open + 1) + (comma < 0 ? "void" : proto.substring(comma + 1, close).trim()) + ")";
            }
            FunctionDefinitionDataType sig = CParserUtils.parseSignature(null, currentProgram, proto, true);
            if (sig == null) { println("cannot parse: " + proto); continue; }
            if (!new ApplyFunctionSignatureCmd(f.getEntryPoint(), sig, SourceType.USER_DEFINED).applyTo(currentProgram)) {
                println("failed at " + p[0]);
                continue;
            }
            if (thiscall) f.setCallingConvention("__thiscall");
            ok++;
        }
        println("applied " + ok + " signatures");
    }
}
