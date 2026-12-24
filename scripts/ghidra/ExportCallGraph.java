// Export call sites, direct targets and unresolved calls. Argument: output JSON.
// @category Shine
public class ExportCallGraph extends ExportAnalysis {
    @Override protected String scope() { return "calls"; }
}
