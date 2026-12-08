// Recover missing renderer vtable functions in RendOGL.dll.
// No arguments previews changes and rolls them back. Pass "apply" to commit;
// save the Ghidra program/project normally afterwards.
// Review preview bodies and conflicts before applying. This inventory covers
// only the first 0x118 bytes of the renderer vtable, not the entire DLL.
// @category Shine
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class RecoverRendOGLVtableFunctions extends GhidraScript {
    private static final String HASH =
        "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493";
    private static final long VTABLE = 0x200950d0L;

    // Slot offset and target absent from the function-entry inventory at
    // preparation time. A containing function is a conflict, not an orphan.
    private static final long[][] ENTRIES = {
        {0x000, 0x20045250L}, {0x004, 0x20045990L},
        {0x008, 0x20045550L}, {0x00c, 0x20045880L},
        {0x010, 0x20058bd0L}, {0x014, 0x20058bf0L},
        {0x018, 0x20058c00L}, {0x01c, 0x20058c20L},
        {0x020, 0x20058c70L}, {0x024, 0x20058ca0L},
        {0x038, 0x20058d90L}, {0x048, 0x2006f5f0L},
        {0x054, 0x20049d80L}, {0x058, 0x20058330L},
        {0x060, 0x2004c220L}, {0x064, 0x200580e0L},
        {0x068, 0x20058140L}, {0x06c, 0x200582e0L},
        {0x070, 0x20058080L}, {0x080, 0x20058050L},
        {0x088, 0x2004bc70L}, {0x094, 0x2004bce0L},
        {0x09c, 0x2004c450L}, {0x0a0, 0x2004b640L},
        {0x0a4, 0x2004bb30L}, {0x0ac, 0x200580b0L},
        {0x0b8, 0x20049e20L}, {0x0bc, 0x200812a0L},
        {0x0c0, 0x2007e3d0L}, {0x0c4, 0x20081270L},
        {0x0c8, 0x200812d0L}, {0x0cc, 0x20081360L},
        {0x0d0, 0x20081520L}, {0x0d4, 0x20081240L},
        {0x0d8, 0x2004c490L}, {0x0dc, 0x20058770L},
        {0x0e0, 0x200588e0L}, {0x0e4, 0x20058930L},
        {0x0e8, 0x20055570L}, {0x0ec, 0x20055580L},
        {0x0f0, 0x20080c10L}, {0x0f4, 0x20049e50L},
        {0x0f8, 0x20049e80L}, {0x0fc, 0x20049ea0L},
        {0x100, 0x2004c4f0L}, {0x104, 0x20049290L},
        {0x108, 0x200492a0L}, {0x10c, 0x20058600L}
    };

    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length > 1 || (args.length == 1 && !"apply".equals(args[0])))
            throw new IllegalArgumentException("Use no arguments for preview, or 'apply'");
        boolean apply = args.length == 1;
        if (!HASH.equalsIgnoreCase(currentProgram.getExecutableSHA256()) ||
            currentProgram.getImageBase().getOffset() != 0x20000000L)
            throw new IllegalStateException("Wrong RendOGL baseline or image base");

        for (long[] candidate : ENTRIES) {
            Address slot = toAddr(VTABLE + candidate[0]);
            if (Integer.toUnsignedLong(currentProgram.getMemory().getInt(slot)) != candidate[1])
                throw new IllegalStateException("Vtable entry mismatch at " + slot);
        }

        int transaction = currentProgram.startTransaction("Recover RendOGL vtable functions");
        boolean commit = false;
        int created = 0;
        int skipped = 0;
        int conflicts = 0;
        try {
            for (long[] candidate : ENTRIES) {
                monitor.checkCancelled();
                Address entry = toAddr(candidate[1]);
                Function existing = getFunctionContaining(entry);
                if (existing != null) {
                    if (existing.getEntryPoint().equals(entry)) {
                        println("SKIP " + entry + " existing " + existing.getName());
                        skipped++;
                    } else {
                        println("CONFLICT " + entry + " inside " + existing.getEntryPoint() +
                            " body=" + existing.getBody());
                        conflicts++;
                    }
                    continue;
                }
                if (!disassemble(entry)) {
                    println("CONFLICT " + entry + " cannot disassemble");
                    conflicts++;
                    continue;
                }
                Function function = createFunction(entry, null);
                if (function == null || !function.getEntryPoint().equals(entry)) {
                    println("CONFLICT " + entry + " cannot create function");
                    conflicts++;
                    continue;
                }
                println((apply ? "CREATED " : "PREVIEW ") + entry +
                    " slot=+" + Long.toHexString(candidate[0]) +
                    " body=" + function.getBody());
                created++;
            }
            println("SUMMARY created=" + created + " existing=" + skipped +
                " conflicts=" + conflicts + " mode=" + (apply ? "apply" : "preview"));
            if (apply && conflicts != 0)
                throw new IllegalStateException("Conflicts detected; all changes rolled back");
            commit = apply;
        } finally {
            currentProgram.endTransaction(transaction, commit);
        }
    }
}
